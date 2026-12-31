//! 在真机上验证 Windows 提供者：输出必须通过契约检查，读到的值必须合理。
//!
//! 契约检查本身是否有效，由 `hal-core` 的契约测试保证；这里只跑同一个 [`check_snapshot`]。
//! 虚拟机（例如 CI runner）没有硬件显卡，显卡模块会整体降级，相关检查按预期跳过。

use hal_core::contract::{check_snapshot, snapshot_counts};
use hal_core::field::FieldError;
use hal_core::model::{FirmwareType, GpuAdapter, MemorySlotState};
use hal_core::provider::{HardwareProvider, ModuleData, ModuleId};
use hal_windows::WindowsProvider;

fn scan(module: ModuleId) -> ModuleData {
    WindowsProvider
        .scan(module)
        .expect("在本机上扫描不应出现提供者级失败")
        .data
}

/// 显卡列表；虚拟机（如 CI runner）的 DXGI 只有软件渲染器，没有硬件显卡时返回 `None`。
fn gpu_adapters_or_skip() -> Option<Vec<GpuAdapter>> {
    match WindowsProvider.scan(ModuleId::Gpu) {
        Ok(snapshot) => match snapshot.data {
            ModuleData::Gpu(adapters) => Some(adapters),
            _ => unreachable!("gpu 模块应返回显卡列表"),
        },
        Err(error) => {
            println!("跳过：本机没有硬件显卡（{error}）");
            None
        }
    }
}

#[test]
fn real_provider_conforms_to_contract() {
    for module in ModuleId::ALL {
        let snapshot = match WindowsProvider.scan(*module) {
            Ok(snapshot) => snapshot,
            // 无硬件显卡的虚拟机上，显卡模块整体降级是预期行为，没有可检查的数据。
            Err(_) if *module == ModuleId::Gpu => {
                println!("跳过：{module} 整体降级（本机没有硬件显卡）");
                continue;
            }
            Err(error) => panic!("{module}: 提供者级失败：{error}"),
        };
        let violations = check_snapshot(&snapshot);
        assert!(violations.is_empty(), "{module}: {violations:?}");
    }
}

#[test]
fn coverage_report() {
    // 把本机的字段覆盖率打印出来，用 `cargo test -p hal-windows -- --nocapture` 查看。
    for module in ModuleId::ALL {
        let snapshot = match WindowsProvider.scan(*module) {
            Ok(snapshot) => snapshot,
            // 只是打印覆盖率，扫描整体失败的模块跳过即可。
            Err(error) => {
                println!("{module}: 整体降级，跳过（{error}）");
                continue;
            }
        };
        let counts = snapshot_counts(&snapshot);
        println!(
            "{module}: {counts:?} 覆盖率 {:.0}%",
            counts.coverage() * 100.0
        );
    }
}

#[test]
fn os_values_are_plausible() {
    let ModuleData::Os(os) = scan(ModuleId::Os) else {
        unreachable!()
    };
    println!("os: {os:?}");
    let build = os.build.value.as_deref().expect("本机应能读到内部版本号");
    assert!(
        build.split('.').all(|part| part.parse::<u32>().is_ok()),
        "内部版本号应由数字组成：{build}"
    );
    assert!(
        !os.arch.value.as_deref().unwrap_or_default().is_empty(),
        "本机应能读到系统架构"
    );
    assert_eq!(os.device_name.error, None, "本机应能读到设备名");
    assert_eq!(os.user_name.error, None, "本机应能读到用户名");
}

#[test]
fn cpu_values_are_plausible() {
    let ModuleData::Cpu(cpu) = scan(ModuleId::Cpu) else {
        unreachable!()
    };
    println!("cpu: {cpu:?}");
    let logical = cpu
        .logical_processors
        .value
        .expect("本机应能读到逻辑处理器数");
    let physical = cpu.physical_cores.value.expect("本机应能读到物理核心数");
    assert!(logical >= 1);
    assert!(
        (1..=logical).contains(&physical),
        "物理核心数 {physical} 应不超过逻辑处理器数 {logical}"
    );
    assert!(
        !cpu.model.value.as_deref().unwrap_or_default().is_empty(),
        "本机应能读到处理器型号"
    );
}

#[test]
fn memory_values_are_plausible() {
    let ModuleData::Memory(memory) = scan(ModuleId::Memory) else {
        unreachable!()
    };
    let total = memory
        .total_physical
        .value
        .expect("本机应能读到物理内存总量");
    let available = memory
        .available_physical
        .value
        .expect("本机应能读到可用内存");
    assert!(total > 0);
    assert!(available <= total);

    // 序列号是敏感信息，不打印；其余字段打印出来方便人工核对。
    println!("memory: 共 {total} 字节，可用 {available} 字节");
    println!(
        "memory: memory_type={:?} speed={:?} channel_mode={:?} slot_count={:?}",
        memory.memory_type, memory.speed, memory.channel_mode, memory.slot_count
    );
    let slots = memory.slots.value.as_deref().unwrap_or(&[]);
    let modules = memory.modules.value.as_deref().unwrap_or(&[]);
    for slot in slots {
        println!("memory 插槽: {slot:?}");
    }
    for module in modules {
        println!(
            "memory 内存条: locator={:?} bank={:?} capacity={:?} speed={:?} memory_type={:?} \
             voltage={:?} manufacturer={:?} part_number={:?} serial_number={}",
            module.locator.value,
            module.bank.value,
            module.capacity,
            module.speed,
            module.memory_type,
            module.voltage,
            module.manufacturer.value,
            module.part_number.value,
            if module.serial_number.value.is_some() {
                "<已读到>"
            } else {
                "<没有值>"
            }
        );
    }

    // 标准用户就能读固件表，所以表里的字段不应出现「不可用」。
    for (name, error) in [
        ("memory_type", memory.memory_type.error),
        ("speed", memory.speed.error),
        ("channel_mode", memory.channel_mode.error),
        ("slot_count", memory.slot_count.error),
        ("slots", memory.slots.error),
        ("modules", memory.modules.error),
    ] {
        assert_ne!(
            error,
            Some(FieldError::Unavailable),
            "{name}: 标准用户应能读到固件表"
        );
    }

    // 插了内存条的插槽和内存条一一对应：空插槽不进内存条列表。
    let populated = slots
        .iter()
        .filter(|slot| slot.state.value == Some(MemorySlotState::Populated))
        .count();
    assert_eq!(populated, modules.len());

    // 容量的单位是字节，读到了就不会小到不像一根内存条。
    for module in modules
        .iter()
        .filter(|module| module.capacity.value.is_some())
    {
        assert!(
            module.capacity.value.unwrap_or_default() >= 16 * 1024 * 1024,
            "内存条容量不应小于 16 MiB"
        );
    }
}

#[test]
fn gpu_values_are_plausible() {
    let Some(adapters) = gpu_adapters_or_skip() else {
        return;
    };
    println!("gpu: {adapters:?}");
    assert!(!adapters.is_empty(), "本机应至少有一块显卡");
    for adapter in &adapters {
        let model = adapter.model.value.as_deref().unwrap_or_default();
        assert!(!model.is_empty(), "应能读到显卡型号");
        assert!(
            !model.contains("Basic Render"),
            "不应列出软件渲染器：{model}"
        );
        let id = adapter
            .device_id
            .value
            .as_deref()
            .expect("应能读到 PCI 设备标识");
        assert!(
            id.len() == 9 && id.as_bytes()[4] == b':',
            "PCI 标识应为 VID:PID 的形式：{id}"
        );
    }
}

#[test]
fn motherboard_values_are_plausible() {
    let ModuleData::Motherboard(board) = scan(ModuleId::Motherboard) else {
        unreachable!()
    };
    // 序列号是敏感信息，不打印；其余字段打印出来方便人工核对。
    for (name, field) in [
        ("manufacturer", &board.manufacturer),
        ("model", &board.model),
        ("version", &board.version),
        ("bios_vendor", &board.bios_vendor),
        ("bios_version", &board.bios_version),
        ("bios_date", &board.bios_date),
    ] {
        println!(
            "motherboard {name}: value={:?} error={:?}",
            field.value, field.error
        );
    }
    println!(
        "motherboard firmware_type: {:?} error={:?}",
        board.firmware_type.value, board.firmware_type.error
    );
    println!(
        "motherboard serial_number: {}, error={:?}",
        if board.serial_number.value.is_some() {
            "<已读到>"
        } else {
            "<没有值>"
        },
        board.serial_number.error
    );
    println!("motherboard secure_boot: {:?}", board.secure_boot);

    // 标准用户就能读固件表，所以表里的字段不应出现「不可用」。
    for (name, error) in [
        ("manufacturer", board.manufacturer.error),
        ("model", board.model.error),
        ("version", board.version.error),
        ("serial_number", board.serial_number.error),
        ("bios_vendor", board.bios_vendor.error),
        ("bios_version", board.bios_version.error),
        ("bios_date", board.bios_date.error),
    ] {
        assert_ne!(
            error,
            Some(FieldError::Unavailable),
            "{name}: 标准用户应能读到固件表"
        );
    }
    assert!(
        !board
            .manufacturer
            .value
            .as_deref()
            .unwrap_or_default()
            .is_empty()
            || board.manufacturer.error == Some(FieldError::Unknown),
        "厂商要么读到值，要么是固件没填"
    );
    assert!(board.firmware_type.value.is_some(), "本机应能读到固件类型");
    if board.firmware_type.value == Some(FirmwareType::Uefi) {
        assert_eq!(
            board.secure_boot.error, None,
            "UEFI 机器应能读到安全启动状态"
        );
    } else {
        assert_eq!(board.secure_boot.error, Some(FieldError::NotSupported));
    }
}

#[test]
fn fields_that_need_a_driver_are_reported_as_not_implemented() {
    let ModuleData::Cpu(cpu) = scan(ModuleId::Cpu) else {
        unreachable!()
    };
    let ModuleData::Memory(memory) = scan(ModuleId::Memory) else {
        unreachable!()
    };
    assert_eq!(cpu.package_power.error, Some(FieldError::NotImplemented));
    assert_eq!(memory.timing.error, Some(FieldError::NotImplemented));
}
