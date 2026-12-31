//! BIOS 信息（类型 0）与主板（类型 2）。

use std::fmt;

use crate::field::{Confidence, FieldError, FieldSpec, FieldValue, Source};
use crate::model::FirmwareType;
use crate::model::MotherboardInfo;
use crate::model::motherboard::motherboard_specs;

use super::table::{Field, FieldText, Structure, TYPE_BASEBOARD, TYPE_BIOS, Tables, text};

/// BIOS 信息（类型 0）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bios {
    pub vendor: FieldText,
    pub version: FieldText,
    /// 发布日期，通常是 `YYYY-MM-DD`；固件填了别的格式时原样保留。
    pub release_date: FieldText,
}

/// 主板信息（类型 2）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Baseboard {
    pub manufacturer: FieldText,
    pub model: FieldText,
    pub version: FieldText,
    pub serial_number: FieldText,
}

/// 取出 BIOS 信息。表里没有类型 0 的结构时，全部字段都是 `NotSupported`。
///
/// 类型 0：04h 厂商、05h 版本、06h–07h 起始段地址、08h 发布日期，都是字符串表的编号。
pub fn bios(tables: &Tables<'_>) -> Bios {
    match tables.first(TYPE_BIOS) {
        None => Bios {
            vendor: Field::NotSupported,
            version: Field::NotSupported,
            release_date: Field::NotSupported,
        },
        Some(structure) => Bios {
            vendor: text(structure, 0x04),
            version: text(structure, 0x05),
            release_date: release_date(structure),
        },
    }
}

/// 取出主板信息。表里没有类型 2 的结构时，全部字段都是 `NotSupported`。
///
/// 类型 2：04h 厂商、05h 型号、06h 版本、07h 序列号，都是字符串表的编号。
pub fn baseboard(tables: &Tables<'_>) -> Baseboard {
    match tables.first(TYPE_BASEBOARD) {
        None => Baseboard {
            manufacturer: Field::NotSupported,
            model: Field::NotSupported,
            version: Field::NotSupported,
            serial_number: Field::NotSupported,
        },
        Some(structure) => Baseboard {
            manufacturer: text(structure, 0x04),
            model: text(structure, 0x05),
            version: text(structure, 0x06),
            serial_number: text(structure, 0x07),
        },
    }
}

/// BIOS 的发布日期（08h）。固件里最常见的是 `MM/DD/YYYY`，整理成 `YYYY-MM-DD`；
/// 认不出的格式不猜，原样保留。
fn release_date(structure: &Structure<'_>) -> FieldText {
    match text(structure, 0x08) {
        Field::Value(value) => {
            Field::Value(normalize_date(&value).map_or(value, |date| date.to_string()))
        }
        other => other,
    }
}

/// 日期，展示成 `YYYY-MM-DD`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Date {
    year: u16,
    month: u8,
    day: u8,
}

impl Date {
    /// 年月日都在合理范围内才算日期。
    fn new(year: u16, month: u8, day: u8) -> Option<Self> {
        let valid =
            (1980..=2200).contains(&year) && (1..=12).contains(&month) && (1..=31).contains(&day);
        valid.then_some(Self { year, month, day })
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// 把 `MM/DD/YYYY` 或 `YYYY-MM-DD` 整理成日期；其他形式返回 `None`。
/// 日期后面跟着的时间等其余内容不影响判断。
fn normalize_date(text: &str) -> Option<Date> {
    let first = text.split_whitespace().next()?;
    let (year, month, day) = match first.split('/').collect::<Vec<_>>()[..] {
        [month, day, year] => (year, month, day),
        _ => match first.split('-').collect::<Vec<_>>()[..] {
            [year, month, day] => (year, month, day),
            _ => return None,
        },
    };
    Date::new(year.parse().ok()?, month.parse().ok()?, day.parse().ok()?)
}

/// 固件表里能读到的 BIOS 与主板字段，已经装配成字段信封。
#[derive(Debug, Clone, PartialEq)]
pub struct BoardTable {
    pub manufacturer: FieldValue<String>,
    pub model: FieldValue<String>,
    pub version: FieldValue<String>,
    pub serial_number: FieldValue<String>,
    pub bios_vendor: FieldValue<String>,
    pub bios_version: FieldValue<String>,
    pub bios_date: FieldValue<String>,
}

impl BoardTable {
    fn degraded<T>(spec: &FieldSpec, error: FieldError) -> FieldValue<T> {
        spec.error(error, Source::SmBios, Confidence::Exact)
    }

    /// 固件表读不到或不成形时：七个字段都是同一个降级状态。
    pub fn failed(error: FieldError) -> Self {
        Self {
            manufacturer: Self::degraded(&motherboard_specs::manufacturer, error),
            model: Self::degraded(&motherboard_specs::model, error),
            version: Self::degraded(&motherboard_specs::version, error),
            serial_number: Self::degraded(&motherboard_specs::serial_number, error),
            bios_vendor: Self::degraded(&motherboard_specs::bios_vendor, error),
            bios_version: Self::degraded(&motherboard_specs::bios_version, error),
            bios_date: Self::degraded(&motherboard_specs::bios_date, error),
        }
    }

    /// 从固件表里读出这些字段。
    pub fn read(tables: &Tables<'_>) -> Self {
        let source = Source::SmBios;
        let board = baseboard(tables);
        let bios = bios(tables);
        Self {
            manufacturer: board
                .manufacturer
                .into_field(&motherboard_specs::manufacturer, source),
            model: board.model.into_field(&motherboard_specs::model, source),
            version: board
                .version
                .into_field(&motherboard_specs::version, source),
            serial_number: board
                .serial_number
                .into_field(&motherboard_specs::serial_number, source),
            bios_vendor: bios
                .vendor
                .into_field(&motherboard_specs::bios_vendor, source),
            bios_version: bios
                .version
                .into_field(&motherboard_specs::bios_version, source),
            bios_date: bios
                .release_date
                .into_field(&motherboard_specs::bios_date, source),
        }
    }

    /// 加上不在固件表里的两项，组成主板模块的 DTO。
    pub fn into_info(
        self,
        firmware_type: FieldValue<FirmwareType>,
        secure_boot: FieldValue<bool>,
    ) -> MotherboardInfo {
        MotherboardInfo {
            manufacturer: self.manufacturer,
            model: self.model,
            version: self.version,
            serial_number: self.serial_number,
            bios_vendor: self.bios_vendor,
            bios_version: self.bios_version,
            bios_date: self.bios_date,
            firmware_type,
            secure_boot,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::table::testing::{structure, table};
    use super::*;

    #[test]
    fn dates_are_normalized() {
        assert_eq!(
            normalize_date("09/15/2026"),
            Some(Date::new(2026, 9, 15).unwrap())
        );
        assert_eq!(
            normalize_date("9/5/2026"),
            Some(Date::new(2026, 9, 5).unwrap()),
            "不补零也认"
        );
        assert_eq!(
            normalize_date("2026-09-15"),
            Some(Date::new(2026, 9, 15).unwrap())
        );
        assert_eq!(
            normalize_date(" 09/15/2026 08:00:00"),
            Some(Date::new(2026, 9, 15).unwrap()),
            "后面跟着时间也认"
        );
        assert_eq!(normalize_date("13/40/2026"), None, "月日超出范围");
        assert_eq!(normalize_date("15.09.2026"), None, "不认识的分隔符");
        assert_eq!(normalize_date("2026"), None);
    }

    #[test]
    fn bios_strings_are_read_from_their_offsets() {
        // 04h 厂商=1，05h 版本=2，06h–07h 起始段地址 0xF000，08h 日期=3。
        let raw = table(&[structure(
            TYPE_BIOS,
            &[1, 2, 0x00, 0xF0, 3],
            &["AMI", "1804", "09/15/2026"],
        )]);
        let tables = Tables::parse(&raw).unwrap();
        let info = bios(&tables);
        assert_eq!(info.vendor, Field::Value("AMI".to_owned()));
        assert_eq!(info.version, Field::Value("1804".to_owned()));
        assert_eq!(info.release_date, Field::Value("2026-09-15".to_owned()));
    }

    #[test]
    fn unreadable_bios_strings_degrade() {
        // 日期认不出格式：原样保留。版本是占位串：未识别。
        let raw = table(&[structure(
            TYPE_BIOS,
            &[1, 0, 0x00, 0xF0, 3],
            &["AMI", "Rev 1.xx", "15.09.2026"],
        )]);
        let tables = Tables::parse(&raw).unwrap();
        let info = bios(&tables);
        assert_eq!(info.version, Field::Unknown);
        assert_eq!(info.release_date, Field::Value("15.09.2026".to_owned()));

        // 老固件的 BIOS 结构只到 07h：没有日期这个字段。
        let raw = table(&[structure(TYPE_BIOS, &[1, 2, 0x00, 0xF0], &["AMI", "1.0"])]);
        let tables = Tables::parse(&raw).unwrap();
        let info = bios(&tables);
        assert_eq!(info.release_date, Field::NotSupported);
    }

    #[test]
    fn unset_strings_are_unknown_and_missing_structures_are_not_supported() {
        // 04h 厂商=1，05h 型号=0（没设置），06h 版本指向不存在的编号，07h 序列号=2。
        let raw = table(&[structure(TYPE_BASEBOARD, &[1, 0, 9, 2], &["ASUS", "   "])]);
        let tables = Tables::parse(&raw).unwrap();
        let board = baseboard(&tables);
        assert_eq!(board.manufacturer, Field::Value("ASUS".to_owned()));
        assert_eq!(board.model, Field::Unknown);
        assert_eq!(board.version, Field::Unknown);
        assert_eq!(board.serial_number, Field::Unknown);
        assert_eq!(bios(&tables).vendor, Field::NotSupported);
    }

    #[test]
    fn fields_beyond_the_end_of_a_short_structure_are_not_supported() {
        // 老固件的主板结构只到 04h：后面的字段都读不到。
        let raw = table(&[structure(TYPE_BASEBOARD, &[1], &["ASUS"])]);
        let tables = Tables::parse(&raw).unwrap();
        let board = baseboard(&tables);
        assert_eq!(board.manufacturer, Field::Value("ASUS".to_owned()));
        assert_eq!(board.model, Field::NotSupported);
        assert_eq!(board.version, Field::NotSupported);
        assert_eq!(board.serial_number, Field::NotSupported);
    }

    #[test]
    fn board_table_is_assembled_or_degraded_as_a_whole() {
        let raw = table(&[structure(
            TYPE_BASEBOARD,
            &[1, 2, 0, 3],
            &["ACME", "Board 1", "SERIAL"],
        )]);
        let tables = Tables::parse(&raw).unwrap();
        let board = BoardTable::read(&tables);
        assert_eq!(
            board.manufacturer,
            motherboard_specs::manufacturer.exact("ACME".to_owned(), Source::SmBios)
        );
        assert_eq!(
            board.version,
            motherboard_specs::version.error(
                FieldError::Unknown,
                Source::SmBios,
                Confidence::Exact
            )
        );
        assert_eq!(board.bios_date.error, Some(FieldError::NotSupported));

        let degraded = BoardTable::failed(FieldError::Unknown);
        for error in [
            degraded.manufacturer.error,
            degraded.model.error,
            degraded.version.error,
            degraded.serial_number.error,
            degraded.bios_vendor.error,
            degraded.bios_version.error,
            degraded.bios_date.error,
        ] {
            assert_eq!(error, Some(FieldError::Unknown));
        }

        let info = board.into_info(
            motherboard_specs::firmware_type.exact(FirmwareType::Uefi, Source::WindowsApi),
            motherboard_specs::secure_boot.exact(true, Source::Registry),
        );
        assert_eq!(info.model.value.as_deref(), Some("Board 1"));
        assert_eq!(info.firmware_type.value, Some(FirmwareType::Uefi));
        assert_eq!(info.secure_boot.value, Some(true));
    }
}
