//! 用真机上录下来的 SMBIOS 表（已脱敏）验证解析器。样本的来源见 `fixtures/smbios/README.md`。

use hal_core::parse::smbios::{self, FieldText};

const RECORDED: &[u8] = include_bytes!("../../../fixtures/smbios/amd-desktop-uefi.bin");

/// 读到的值；读不到时让测试失败，并说明是哪种状态。
fn value(text: FieldText) -> String {
    match text {
        FieldText::Value(value) => value,
        FieldText::Unknown => panic!("期望读到值，实际是未识别"),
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

/// 样本必须一直是脱敏后的形态，防止有人拿原始表把它覆盖掉。
#[test]
fn recorded_table_stays_scrubbed() {
    assert_eq!(smbios::scrub(RECORDED).unwrap(), RECORDED);
}
