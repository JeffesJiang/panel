//! Windows 提供者：把各处采集结果按契约装配成 DTO。

use hal_core::field::{Confidence, FieldError, FieldSpec, FieldValue, Source};
use hal_core::model::cpu::cpu_specs;
use hal_core::model::gpu::gpu_specs;
use hal_core::model::memory::memory_specs;
use hal_core::model::motherboard::motherboard_specs;
use hal_core::model::os::os_specs;
use hal_core::model::{CpuInfo, GpuAdapter, MemoryInfo, MotherboardInfo, OsInfo};
use hal_core::parse;
use hal_core::provider::{
    HardwareProvider, ModuleData, ModuleId, ModuleSnapshot, Platform, ProviderError,
};
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::System::SystemInformation::FirmwareTypeBios;

use super::cpu as cpu_source;
use super::error::CollectError;
use super::gpu as gpu_source;
use super::registry;
use super::smbios;
use super::sys;

const WINDOWS_NT_KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
const SYSTEM_ENVIRONMENT_KEY: &str =
    r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment";
const SECURE_BOOT_STATE_KEY: &str = r"SYSTEM\CurrentControlSet\Control\SecureBoot\State";

/// 从本机读取硬件信息的提供者。
#[derive(Debug, Clone, Copy, Default)]
pub struct WindowsProvider;

impl HardwareProvider for WindowsProvider {
    fn name(&self) -> &'static str {
        "windows"
    }

    fn platform(&self) -> Option<Platform> {
        Platform::current()
    }

    fn scan(&self, module: ModuleId) -> Result<ModuleSnapshot, ProviderError> {
        let data = match module {
            ModuleId::Os => ModuleData::Os(os_info()),
            ModuleId::Cpu => ModuleData::Cpu(cpu_info()),
            ModuleId::Memory => ModuleData::Memory(memory_info()),
            // 枚举不到任何显卡时整个模块失败：没有可以降级显示的字段。
            ModuleId::Gpu => ModuleData::Gpu(
                gpu_adapters().map_err(|message| ProviderError { module, message })?,
            ),
            ModuleId::Motherboard => ModuleData::Motherboard(motherboard_info()),
        };
        Ok(ModuleSnapshot::now(data))
    }
}

/// 枚举显卡并装配成 DTO。DXGI 不可用、或者一块硬件显卡都没有时返回失败原因。
fn gpu_adapters() -> Result<Vec<GpuAdapter>, String> {
    let raw = gpu_source::adapters().map_err(|error| format!("DXGI 枚举显卡失败：{error}"))?;
    if raw.is_empty() {
        return Err("没有找到硬件显卡适配器".to_owned());
    }

    Ok(raw
        .into_iter()
        .map(|adapter| GpuAdapter {
            model: gpu_specs::model.exact(adapter.description, Source::Dxgi),
            vendor: match parse::gpu::vendor_name(adapter.vendor_id) {
                Some(name) => gpu_specs::vendor.derived(name.to_owned(), Source::StaticDb),
                // 厂商表里没有：只显示标识，标记为未识别（NFR-17）。
                None => {
                    gpu_specs::vendor.raw(parse::gpu::vendor_label(adapter.vendor_id), Source::Dxgi)
                }
            },
            device_id: gpu_specs::device_id.exact(
                parse::gpu::pci_id(adapter.vendor_id, adapter.device_id),
                Source::Dxgi,
            ),
            dedicated_memory: gpu_specs::dedicated_memory
                .exact(adapter.dedicated_memory, Source::Dxgi),
            shared_memory: gpu_specs::shared_memory.exact(adapter.shared_memory, Source::Dxgi),
        })
        .collect())
}

/// 把一次采集的结果装配成字段：成功时是正常值，失败时是对应的降级状态。
fn field<T, E>(spec: &FieldSpec, source: Source, result: Result<T, E>) -> FieldValue<T>
where
    E: Into<CollectError>,
{
    match result {
        Ok(value) => spec.exact(value, source),
        Err(error) => failed(spec, source, &error.into()),
    }
}

fn failed<T>(spec: &FieldSpec, source: Source, error: &CollectError) -> FieldValue<T> {
    spec.error(error.field_error(), source, Confidence::Exact)
}

/// 主板与 BIOS。固件表读不到或不成形时，表里的字段统一按原因降级。
fn motherboard_info() -> MotherboardInfo {
    let raw = smbios::raw_table();
    let tables = raw
        .as_deref()
        .map_err(|error| CollectError::Windows(error.clone()))
        .and_then(|raw| parse::smbios::Tables::parse(raw).map_err(|_| CollectError::Malformed));
    // 表读到了就从里面取出各组信息；没读到时记下原因，留给每个字段。
    let (board, bios) = match &tables {
        Ok(tables) => (
            Some(parse::smbios::baseboard(tables)),
            Some(parse::smbios::bios(tables)),
        ),
        Err(_) => (None, None),
    };
    let table_error = tables.as_ref().err();
    let from_table = |spec: &FieldSpec, text: Option<&parse::smbios::FieldText>| {
        match (text, table_error) {
            (Some(text), _) => text.clone().into_field(spec, Source::SmBios),
            // 没有文本只可能是表没读到。
            (None, Some(error)) => failed(spec, Source::SmBios, error),
            (None, None) => unreachable!("表读到了，却没有取出文本"),
        }
    };

    let firmware = sys::firmware_type().map_err(CollectError::from);
    let firmware_type = match &firmware {
        Ok(raw) => match parse::firmware::type_label(raw.0) {
            Some(label) => {
                motherboard_specs::firmware_type.exact(label.to_owned(), Source::WindowsApi)
            }
            None => motherboard_specs::firmware_type.error(
                FieldError::Unknown,
                Source::WindowsApi,
                Confidence::Exact,
            ),
        },
        Err(error) => failed(&motherboard_specs::firmware_type, Source::WindowsApi, error),
    };

    // 传统 BIOS 没有安全启动这回事，不必去读注册表。
    let secure_boot = if matches!(&firmware, Ok(raw) if *raw == FirmwareTypeBios) {
        motherboard_specs::secure_boot.error(
            FieldError::NotSupported,
            Source::Registry,
            Confidence::Exact,
        )
    } else {
        field(
            &motherboard_specs::secure_boot,
            Source::Registry,
            registry::read_u32(
                HKEY_LOCAL_MACHINE,
                SECURE_BOOT_STATE_KEY,
                "UEFISecureBootEnabled",
            )
            .map(|value| value != 0),
        )
    };

    MotherboardInfo {
        manufacturer: from_table(
            &motherboard_specs::manufacturer,
            board.as_ref().map(|board| &board.manufacturer),
        ),
        model: from_table(
            &motherboard_specs::model,
            board.as_ref().map(|board| &board.model),
        ),
        version: from_table(
            &motherboard_specs::version,
            board.as_ref().map(|board| &board.version),
        ),
        serial_number: from_table(
            &motherboard_specs::serial_number,
            board.as_ref().map(|board| &board.serial_number),
        ),
        bios_vendor: from_table(
            &motherboard_specs::bios_vendor,
            bios.as_ref().map(|bios| &bios.vendor),
        ),
        bios_version: from_table(
            &motherboard_specs::bios_version,
            bios.as_ref().map(|bios| &bios.version),
        ),
        bios_date: from_table(
            &motherboard_specs::bios_date,
            bios.as_ref().map(|bios| &bios.release_date),
        ),
        firmware_type,
        secure_boot,
    }
}

fn os_info() -> OsInfo {
    let build_number =
        registry::read_string(HKEY_LOCAL_MACHINE, WINDOWS_NT_KEY, "CurrentBuildNumber");
    let revision = registry::read_u32(HKEY_LOCAL_MACHINE, WINDOWS_NT_KEY, "UBR");

    let build = match (&build_number, &revision) {
        (Ok(number), Ok(revision)) => {
            os_specs::build.exact(parse::os::build_label(number, *revision), Source::Registry)
        }
        // 修订号读不到时只显示主版本号。
        (Ok(number), Err(_)) => os_specs::build.exact(number.clone(), Source::Registry),
        (Err(error), _) => failed(&os_specs::build, Source::Registry, error),
    };

    // 版本号读不到或不是数字时按 0 处理：此时无法判断是不是 Windows 11，产品名就原样保留。
    let parsed_build_number = match &build_number {
        Ok(number) => number.trim().parse().unwrap_or(0),
        Err(_) => 0,
    };
    let name = match registry::read_string(HKEY_LOCAL_MACHINE, WINDOWS_NT_KEY, "ProductName") {
        Ok(raw) => match parse::os::product_name(&raw, parsed_build_number) {
            Some(name) => os_specs::name.exact(name, Source::Registry),
            None => os_specs::name.error(FieldError::Unknown, Source::Registry, Confidence::Exact),
        },
        Err(error) => failed(&os_specs::name, Source::Registry, &error),
    };

    // 较早的版本没有 `DisplayVersion`，只有 `ReleaseId`。
    let display_version =
        registry::read_string(HKEY_LOCAL_MACHINE, WINDOWS_NT_KEY, "DisplayVersion")
            .or_else(|_| registry::read_string(HKEY_LOCAL_MACHINE, WINDOWS_NT_KEY, "ReleaseId"));

    let arch = match registry::read_string(
        HKEY_LOCAL_MACHINE,
        SYSTEM_ENVIRONMENT_KEY,
        "PROCESSOR_ARCHITECTURE",
    ) {
        Ok(raw) => match parse::os::arch_label(&raw) {
            Some(arch) => os_specs::arch.exact(arch.to_owned(), Source::Registry),
            // 不认识的架构名原样展示。
            None => os_specs::arch.raw(raw, Source::Registry),
        },
        Err(error) => failed(&os_specs::arch, Source::Registry, &error),
    };

    OsInfo {
        name,
        display_version: field(
            &os_specs::display_version,
            Source::Registry,
            display_version,
        ),
        build,
        arch,
        device_name: field(
            &os_specs::device_name,
            Source::WindowsApi,
            sys::computer_name(),
        ),
        user_name: field(&os_specs::user_name, Source::WindowsApi, sys::user_name()),
    }
}

fn cpu_info() -> CpuInfo {
    // CPUID 最可靠：注册表里的名称是系统启动时根据它填的，而固件表可能没跟上新处理器。
    let model = match cpu_source::brand_string() {
        Some(name) => cpu_specs::model.exact(name, Source::Cpuid),
        None => field(
            &cpu_specs::model,
            Source::Registry,
            cpu_source::registry_name(),
        ),
    };

    CpuInfo {
        model,
        physical_cores: field(
            &cpu_specs::physical_cores,
            Source::WindowsApi,
            cpu_source::physical_cores(),
        ),
        logical_processors: field(
            &cpu_specs::logical_processors,
            Source::WindowsApi,
            cpu_source::logical_processors(),
        ),
        // ②类字段：需要内核驱动，v0.2 评估（需求文档 Q8-A）。
        package_power: cpu_specs::package_power.error(
            FieldError::NotImplemented,
            Source::Ring0,
            Confidence::Exact,
        ),
    }
}

fn memory_info() -> MemoryInfo {
    let status = sys::memory_status().map_err(CollectError::from);
    let (total_physical, available_physical) = match status {
        Ok((total, available)) => (
            memory_specs::total_physical.exact(total, Source::WindowsApi),
            memory_specs::available_physical.exact(available, Source::WindowsApi),
        ),
        Err(error) => (
            failed(&memory_specs::total_physical, Source::WindowsApi, &error),
            failed(
                &memory_specs::available_physical,
                Source::WindowsApi,
                &error,
            ),
        ),
    };

    MemoryInfo {
        total_physical,
        available_physical,
        // ②类字段：需要内核驱动，v0.2 评估（需求文档 Q8-A）。
        timing: memory_specs::timing.error(
            FieldError::NotImplemented,
            Source::Ring0,
            Confidence::Derived,
        ),
    }
}
