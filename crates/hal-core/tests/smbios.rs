//! 用真机上录下来的 SMBIOS 表（已脱敏）验证解析器。样本的来源见 `fixtures/smbios/README.md`。
//!
//! 这里的期望值取自同一台机器上 WMI 的 `Win32_PhysicalMemory` / `Win32_PhysicalMemoryArray`。

use hal_core::field::{Confidence, Unit};
use hal_core::model::{ChannelMode, MemorySlotState, MemoryType};
use hal_core::parse::smbios::{self, FieldText};

const RECORDED: &[u8] = include_bytes!("../../../fixtures/smbios/amd-desktop-uefi.bin");

/// 读到的值；读不到时让测试失败，并说明是哪种状态。
fn value(text: FieldText) -> String {
    match text {
        FieldText::Value(value) => value,
        FieldText::Inferred(_) | FieldText::Unknown => panic!("期望读到值，实际是未识别"),
        FieldText::NotSupported => panic!("期望读到值，实际是不支持"),
    }
}

#[test]
fn recorded_table_is_parsed_all_the_way_through() {
    let tables = smbios::Tables::parse(RECORDED).expect("录制的表应当能解析");
    // 样本里是 74 个结构加一个结束标记；数量对得上说明中途没有走偏。
    assert_eq!(tables.len(), 74);

    let bios = smbios::bios(&tables);
    assert_eq!(value(bios.vendor), "American Megatrends Inc.");
    assert_eq!(value(bios.version), "1804");
    // 固件填的是 `09/15/2026`，整理成了标准形式。
    assert_eq!(value(bios.release_date), "2026-09-15");

    let board = smbios::baseboard(&tables);
    assert_eq!(value(board.manufacturer), "ASUSTeK COMPUTER INC.");
    assert_eq!(value(board.model), "TUF GAMING B850M-PLUS WIFI7");
    // 这块板的版本只填了占位串 `Rev 1.xx`。
    assert_eq!(board.version, FieldText::Unknown);
    assert_eq!(value(board.serial_number), "SCRUBBED-4");
}

#[test]
fn recorded_memory_devices_match_what_wmi_reports() {
    let tables = smbios::Tables::parse(RECORDED).expect("录制的表应当能解析");
    let memory = smbios::memory_layout(&tables);

    // WMI：MemoryDevices = 4。固件为每个插槽报告一条记录。
    assert_eq!(memory.slot_count.value, Some(4));
    let slots = memory.slots.value.expect("应能读到插槽列表");
    assert_eq!(slots.len(), 4);
    // 这块固件给两个通道里的插槽起的名字相同（`DIMM 0`、`DIMM 1`），要靠通道名区分。
    let described: Vec<(&str, &str)> = slots
        .iter()
        .filter_map(|slot| Some((slot.locator.value.as_deref()?, slot.bank.value.as_deref()?)))
        .collect();
    assert_eq!(
        described,
        [
            ("DIMM 0", "P0 CHANNEL A"),
            ("DIMM 1", "P0 CHANNEL A"),
            ("DIMM 0", "P0 CHANNEL B"),
            ("DIMM 1", "P0 CHANNEL B"),
        ]
    );
    let states: Vec<MemorySlotState> = slots.iter().filter_map(|slot| slot.state.value).collect();
    assert_eq!(
        states,
        [
            MemorySlotState::Empty,
            MemorySlotState::Populated,
            MemorySlotState::Empty,
            MemorySlotState::Populated,
        ]
    );

    // WMI：两根 17179869184 字节，ConfiguredClockSpeed 6000，SMBIOSMemoryType 34（DDR5），
    // ConfiguredVoltage 1100，Manufacturer `Jazer`，PartNumber `JAE6000U2816`。
    let modules = memory.modules.value.expect("应能读到内存条列表");
    assert_eq!(modules.len(), 2, "空插槽不进内存条列表");
    for module in &modules {
        assert_eq!(module.capacity.value, Some(16u64 << 30));
        assert_eq!(module.capacity.unit, Unit::Byte);
        assert_eq!(module.speed.value, Some(6_000_000_000));
        assert_eq!(module.speed.unit, Unit::TransferPerSecond);
        assert_eq!(module.memory_type.value, Some(MemoryType::Ddr5));
        assert_eq!(module.voltage.value, Some(1100));
        assert_eq!(module.voltage.unit, Unit::Millivolt);
        assert_eq!(module.manufacturer.value.as_deref(), Some("Jazer"));
        // 固件在型号后面补了一串空格，读取时去掉了。
        assert_eq!(module.part_number.value.as_deref(), Some("JAE6000U2816"));
        // 序列号在脱敏时换成了假值。
        assert_eq!(module.serial_number.value.as_deref(), Some("SCRUBBED-4"));
        assert!(module.serial_number.sensitive);
    }

    assert_eq!(memory.memory_type.value, Some(MemoryType::Ddr5));
    assert_eq!(memory.speed.value, Some(6_000_000_000));
    assert_eq!(memory.speed.confidence, Confidence::Exact);
    // 一根在通道 A，一根在通道 B：双通道。这是推断，所以是估算。
    assert_eq!(memory.channel_mode.value, Some(ChannelMode::Dual));
    assert_eq!(memory.channel_mode.confidence, Confidence::Estimated);
}

/// 样本必须一直是脱敏后的形态，防止有人拿原始表把它覆盖掉。
#[test]
fn recorded_table_stays_scrubbed() {
    assert_eq!(smbios::scrub(RECORDED).unwrap(), RECORDED);
}
