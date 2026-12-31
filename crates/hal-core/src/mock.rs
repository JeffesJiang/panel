//! Mock 提供者：返回一份固定的、符合契约的样例数据。
//!
//! 用途有三个：在浏览器里开发界面（没有 Tauri）、给前端测试当契约样例、跑本 crate 的契约测试。

use crate::field::{Confidence, FieldError, FieldSpec, FieldValue, Source};
use crate::model::cpu::cpu_specs as cpu;
use crate::model::gpu::gpu_specs as gpu;
use crate::model::memory::{
    memory_module_specs as module, memory_slot_specs as slot, memory_specs as memory,
};
use crate::model::motherboard::motherboard_specs as board;
use crate::model::os::os_specs as os;
use crate::model::{
    ChannelMode, CpuInfo, FirmwareType, GpuAdapter, MemoryInfo, MemoryModule, MemorySlot,
    MemorySlotState, MemoryType, MotherboardInfo, OsInfo,
};
use crate::provider::{
    HardwareProvider, ModuleData, ModuleId, ModuleSnapshot, Platform, ProviderError,
};

/// 样例数据的两种形态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sample {
    /// 一切正常的机器。
    Healthy,
    /// 各字段分别处于不同的降级状态，用来检查界面在每种状态下长什么样。
    Degraded,
}

/// 返回固定样例数据的提供者。
#[derive(Debug, Clone, Copy)]
pub struct MockProvider {
    sample: Sample,
}

impl MockProvider {
    pub fn healthy() -> Self {
        Self {
            sample: Sample::Healthy,
        }
    }

    /// 各字段分别处于不同降级状态的样例。
    pub fn degraded() -> Self {
        Self {
            sample: Sample::Degraded,
        }
    }

    pub fn sample(&self) -> Sample {
        self.sample
    }
}

impl HardwareProvider for MockProvider {
    fn name(&self) -> &'static str {
        "mock"
    }

    fn platform(&self) -> Option<Platform> {
        Some(Platform::WindowsX64)
    }

    fn scan(&self, module: ModuleId) -> Result<ModuleSnapshot, ProviderError> {
        Ok(ModuleSnapshot::now(sample(module, self.sample)))
    }
}

/// 一个模块的样例数据。
pub fn sample(module: ModuleId, sample: Sample) -> ModuleData {
    match module {
        ModuleId::Os => ModuleData::Os(os_info(sample)),
        ModuleId::Cpu => ModuleData::Cpu(cpu_info(sample)),
        ModuleId::Memory => ModuleData::Memory(memory_info(sample)),
        ModuleId::Gpu => ModuleData::Gpu(gpu_adapters(sample)),
        ModuleId::Motherboard => ModuleData::Motherboard(motherboard_info(sample)),
    }
}

/// 字符串字段的样例值。
fn text(spec: &FieldSpec, value: &str, source: Source) -> FieldValue<String> {
    spec.exact(value.to_owned(), source)
}

/// 固件表读得到，但这个位置固件没有填（或者填的值认不出）：未识别。
fn unfilled<T>(spec: &FieldSpec) -> FieldValue<T> {
    spec.error(FieldError::Unknown, Source::SmBios, Confidence::Exact)
}

fn motherboard_info(sample: Sample) -> MotherboardInfo {
    match sample {
        Sample::Healthy => MotherboardInfo {
            manufacturer: text(
                &board::manufacturer,
                "ASUSTeK COMPUTER INC.",
                Source::SmBios,
            ),
            model: text(&board::model, "TUF GAMING B850M-PLUS WIFI7", Source::SmBios),
            version: text(&board::version, "Rev 1.02", Source::SmBios),
            serial_number: text(&board::serial_number, "MB0123456789", Source::SmBios),
            bios_vendor: text(
                &board::bios_vendor,
                "American Megatrends Inc.",
                Source::SmBios,
            ),
            bios_version: text(&board::bios_version, "1804", Source::SmBios),
            bios_date: text(&board::bios_date, "2026-09-15", Source::SmBios),
            firmware_type: board::firmware_type.exact(FirmwareType::Uefi, Source::WindowsApi),
            secure_boot: board::secure_boot.exact(true, Source::Registry),
        },
        // 较早的主板：固件只认真填了厂商和 BIOS 版本，其余是占位串；还在用传统 BIOS 启动。
        Sample::Degraded => MotherboardInfo {
            manufacturer: text(
                &board::manufacturer,
                "ASUSTeK COMPUTER INC.",
                Source::SmBios,
            ),
            model: unfilled(&board::model),
            version: unfilled(&board::version),
            serial_number: unfilled(&board::serial_number),
            bios_vendor: text(
                &board::bios_vendor,
                "American Megatrends Inc.",
                Source::SmBios,
            ),
            bios_version: text(&board::bios_version, "1408", Source::SmBios),
            bios_date: unfilled(&board::bios_date),
            firmware_type: board::firmware_type.exact(FirmwareType::Legacy, Source::WindowsApi),
            secure_boot: board::secure_boot.error(
                FieldError::NotSupported,
                Source::Registry,
                Confidence::Exact,
            ),
        },
    }
}

fn gpu_adapters(sample: Sample) -> Vec<GpuAdapter> {
    match sample {
        Sample::Healthy => vec![GpuAdapter {
            model: text(&gpu::model, "NVIDIA GeForce RTX 4070", Source::Dxgi),
            vendor: gpu::vendor.derived("NVIDIA".to_owned(), Source::StaticDb),
            device_id: text(&gpu::device_id, "10DE:2786", Source::Dxgi),
            dedicated_memory: gpu::dedicated_memory.exact(12_884_901_888, Source::Dxgi),
            shared_memory: gpu::shared_memory.exact(17_017_936_896, Source::Dxgi),
        }],
        // 厂商表里没有的显卡：厂商只显示标识并标为未识别；显存容量读不到。
        Sample::Degraded => vec![GpuAdapter {
            model: text(&gpu::model, "ACME Graphics Accelerator 3000", Source::Dxgi),
            vendor: gpu::vendor.raw("1A2B".to_owned(), Source::Dxgi),
            device_id: text(&gpu::device_id, "1A2B:0042", Source::Dxgi),
            dedicated_memory: gpu::dedicated_memory.error(
                FieldError::Unavailable,
                Source::Dxgi,
                Confidence::Exact,
            ),
            shared_memory: gpu::shared_memory.exact(4_294_967_296, Source::Dxgi),
        }],
    }
}

fn os_info(sample: Sample) -> OsInfo {
    match sample {
        Sample::Healthy => OsInfo {
            name: text(&os::name, "Windows 11 Pro", Source::Registry),
            display_version: text(&os::display_version, "24H2", Source::Registry),
            build: text(&os::build, "26100.4061", Source::Registry),
            arch: text(&os::arch, "x64", Source::Registry),
            device_name: text(&os::device_name, "DESKTOP-SAMPLE", Source::WindowsApi),
            user_name: text(&os::user_name, "sample-user", Source::WindowsApi),
        },
        Sample::Degraded => OsInfo {
            name: os::name.error(FieldError::Unavailable, Source::Registry, Confidence::Exact),
            display_version: os::display_version.error(
                FieldError::NotSupported,
                Source::Registry,
                Confidence::Exact,
            ),
            build: text(&os::build, "22631", Source::Registry),
            // 不认识的架构名：原样展示，标记为未识别。
            arch: os::arch.raw("RISCV64".to_owned(), Source::Registry),
            device_name: os::device_name.error(
                FieldError::Unavailable,
                Source::WindowsApi,
                Confidence::Exact,
            ),
            user_name: text(&os::user_name, "sample-user", Source::WindowsApi),
        },
    }
}

fn cpu_info(sample: Sample) -> CpuInfo {
    match sample {
        Sample::Healthy => CpuInfo {
            model: text(
                &cpu::model,
                "AMD Ryzen 7 9800X3D 8-Core Processor",
                Source::Cpuid,
            ),
            physical_cores: cpu::physical_cores.exact(8, Source::WindowsApi),
            logical_processors: cpu::logical_processors.exact(16, Source::WindowsApi),
            package_power: cpu::package_power.error(
                FieldError::NotImplemented,
                Source::Ring0,
                Confidence::Exact,
            ),
        },
        Sample::Degraded => CpuInfo {
            model: cpu::model.raw(
                "AuthenticAMD Family 25 Model 97 Stepping 2".to_owned(),
                Source::Cpuid,
            ),
            physical_cores: cpu::physical_cores.error(
                FieldError::Unavailable,
                Source::WindowsApi,
                Confidence::Exact,
            ),
            logical_processors: cpu::logical_processors.exact(16, Source::WindowsApi),
            package_power: cpu::package_power.error(
                FieldError::NotImplemented,
                Source::Ring0,
                Confidence::Exact,
            ),
        },
    }
}

fn memory_info(sample: Sample) -> MemoryInfo {
    let unavailable = |spec: &FieldSpec| {
        spec.error(
            FieldError::Unavailable,
            Source::WindowsApi,
            Confidence::Exact,
        )
    };
    match sample {
        Sample::Healthy => MemoryInfo {
            total_physical: memory::total_physical.exact(34_359_738_368, Source::WindowsApi),
            available_physical: memory::available_physical
                .exact(18_874_368_000, Source::WindowsApi),
            memory_type: memory::memory_type.exact(MemoryType::Ddr5, Source::SmBios),
            speed: memory::speed.exact(5_600_000_000, Source::SmBios),
            channel_mode: memory::channel_mode.estimated(ChannelMode::Dual, Source::SmBios),
            slot_count: memory::slot_count.exact(4, Source::SmBios),
            slots: memory::slots.exact(
                vec![
                    slot("DIMM_A1", "BANK 0", MemorySlotState::Populated),
                    slot("DIMM_A2", "BANK 0", MemorySlotState::Empty),
                    slot("DIMM_B1", "BANK 1", MemorySlotState::Empty),
                    slot("DIMM_B2", "BANK 1", MemorySlotState::Populated),
                ],
                Source::SmBios,
            ),
            modules: memory::modules.exact(
                vec![
                    module("DIMM_A1", "BANK 0", "A19E7D2C"),
                    module("DIMM_B2", "BANK 1", "A19E7D2D"),
                ],
                Source::SmBios,
            ),
            timing: memory::timing.error(
                FieldError::NotImplemented,
                Source::Ring0,
                Confidence::Derived,
            ),
        },
        // 较老的机器：只插了一根内存条，固件没给通道名、类型、速率和电压；内存占用也读不到。
        Sample::Degraded => {
            let slot_without_bank = |locator: &str, state| MemorySlot {
                locator: text(&slot::locator, locator, Source::SmBios),
                bank: unfilled(&slot::bank),
                state: slot::state.exact(state, Source::SmBios),
            };
            MemoryInfo {
                total_physical: unavailable(&memory::total_physical),
                available_physical: unavailable(&memory::available_physical),
                // 固件给的类型码不在收录范围内。
                memory_type: memory::memory_type.error(
                    FieldError::Unknown,
                    Source::SmBios,
                    Confidence::Exact,
                ),
                speed: memory::speed.error(
                    FieldError::NotSupported,
                    Source::SmBios,
                    Confidence::Exact,
                ),
                channel_mode: memory::channel_mode.estimated(ChannelMode::Single, Source::SmBios),
                slot_count: memory::slot_count.exact(2, Source::SmBios),
                slots: memory::slots.exact(
                    vec![
                        slot_without_bank("DIMM_A1", MemorySlotState::Populated),
                        slot_without_bank("DIMM_B1", MemorySlotState::Empty),
                    ],
                    Source::SmBios,
                ),
                modules: memory::modules.exact(
                    vec![MemoryModule {
                        locator: text(&module::locator, "DIMM_A1", Source::SmBios),
                        bank: unfilled(&module::bank),
                        capacity: module::capacity.exact(8_589_934_592, Source::SmBios),
                        speed: module::speed.error(
                            FieldError::NotSupported,
                            Source::SmBios,
                            Confidence::Exact,
                        ),
                        memory_type: unfilled(&module::memory_type),
                        voltage: module::voltage.error(
                            FieldError::NotSupported,
                            Source::SmBios,
                            Confidence::Exact,
                        ),
                        manufacturer: unfilled(&module::manufacturer),
                        part_number: text(
                            &module::part_number,
                            "9909578-091.A00LF",
                            Source::SmBios,
                        ),
                        serial_number: unfilled(&module::serial_number),
                    }],
                    Source::SmBios,
                ),
                timing: memory::timing.error(
                    FieldError::NotImplemented,
                    Source::Ring0,
                    Confidence::Derived,
                ),
            }
        }
    }
}

fn slot(locator: &str, bank: &str, state: MemorySlotState) -> MemorySlot {
    MemorySlot {
        locator: text(&slot::locator, locator, Source::SmBios),
        bank: text(&slot::bank, bank, Source::SmBios),
        state: slot::state.exact(state, Source::SmBios),
    }
}

/// 一切正常的样例里的一根内存条：16 GiB 的 DDR5-5600。
fn module(locator: &str, bank: &str, serial_number: &str) -> MemoryModule {
    MemoryModule {
        locator: text(&module::locator, locator, Source::SmBios),
        bank: text(&module::bank, bank, Source::SmBios),
        capacity: module::capacity.exact(17_179_869_184, Source::SmBios),
        speed: module::speed.exact(5_600_000_000, Source::SmBios),
        memory_type: module::memory_type.exact(MemoryType::Ddr5, Source::SmBios),
        voltage: module::voltage.exact(1100, Source::SmBios),
        manufacturer: text(&module::manufacturer, "Kingston", Source::SmBios),
        part_number: text(&module::part_number, "KF560C36BE-16", Source::SmBios),
        serial_number: text(&module::serial_number, serial_number, Source::SmBios),
    }
}
