//! SMBIOS（主板固件表）的解析与整理。
//!
//! 这一层不调用任何系统 API：输入是 `GetSystemFirmwareTable` 返回的原始字节，或者它的录制样本，
//! 所以可以用真机上录下来的表完整测试（NFR-24：采集层与解析层分离）。
//!
//! 布局（在本机实测核对过，也见 SMBIOS 规范 DSP0134）：
//!
//! ```text
//! 表头 8 字节：调用方式、主版本、次版本、修订、表数据长度（u32）
//! 之后逐个结构：类型（1）、长度（1，含这 4 字节头）、句柄（2）、格式区（长度 − 4）、字符串表
//! 字符串表：若干以 0 结尾的字符串，最后一条字符串结尾的 0 再跟一个 0 表示表结束
//! 收尾：类型 0x7F、长度 4 的结束标记，后面跟两个 0
//! ```
//!
//! 下文提到的偏移都按规范的写法，从结构开头算起。

use std::fmt;

use crate::field::{Confidence, FieldError, FieldSpec, FieldValue, Source};

/// 原始表开头的表头长度。
const HEADER_LEN: usize = 8;
/// 每个结构开头的头（类型、长度、句柄）的长度。
const STRUCTURE_HEADER_LEN: usize = 4;
/// 结束标记的结构类型。
const END_OF_TABLE: u8 = 0x7F;

/// 结构类型：BIOS 信息。
const TYPE_BIOS: u8 = 0;
/// 结构类型：整机信息。
const TYPE_SYSTEM: u8 = 1;
/// 结构类型：主板。
const TYPE_BASEBOARD: u8 = 2;

/// 整机结构（类型 1）里 UUID 的偏移与长度。
const UUID_OFFSET: usize = 0x08;
const UUID_LEN: usize = 16;

/// 解析失败的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseError {
    /// 数据连表头都放不下。
    TooShort,
    /// 表头声明的长度为 0，或超过了实际数据的长度。
    BadHeader,
    /// 某个结构的长度越界，或者找不到字符串表的结束标记。`offset` 是它在表数据里的起始位置。
    Malformed { offset: usize },
}

/// 一个 SMBIOS 结构：格式区与字符串表。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Structure<'a> {
    kind: u8,
    /// 去掉 4 字节头之后的格式区。
    formatted: &'a [u8],
    /// 字符串表，下标就是 SMBIOS 的字符串编号减一。
    strings: Vec<String>,
}

impl Structure<'_> {
    /// 结构里偏移 `offset` 处的一个字节；结构比这个偏移还短时返回 `None`。
    fn byte(&self, offset: usize) -> Option<u8> {
        self.formatted
            .get(offset.checked_sub(STRUCTURE_HEADER_LEN)?)
            .copied()
    }

    /// 字符串表里编号为 `index` 的字符串。SMBIOS 规定 0 表示「没有设置」；越界也按没有设置处理。
    fn string(&self, index: u8) -> Option<&str> {
        if index == 0 {
            return None;
        }
        self.strings
            .get(usize::from(index) - 1)
            .map(|value| value.as_str())
    }
}

/// 整张表里解析出来的全部结构。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tables<'a> {
    structures: Vec<Structure<'a>>,
}

impl<'a> Tables<'a> {
    /// 解析一张原始表（含开头的表头）。结构的数量与顺序和固件给出的一致。
    pub fn parse(raw: &'a [u8]) -> Result<Self, ParseError> {
        let data = table_data(raw)?;
        let mut structures = Vec::new();
        let mut offset = 0;
        loop {
            let (structure, next) = read_structure(data, offset)?;
            let Some(structure) = structure else {
                // 结束标记。
                break;
            };
            structures.push(structure);
            offset = next;
        }
        Ok(Self { structures })
    }

    /// 表里某种类型的第一个结构。同一种类型一般只有一个。
    fn first(&self, kind: u8) -> Option<&Structure<'a>> {
        self.structures
            .iter()
            .find(|structure| structure.kind == kind)
    }

    /// 结构的数量，不含结束标记。
    pub fn len(&self) -> usize {
        self.structures.len()
    }

    pub fn is_empty(&self) -> bool {
        self.structures.is_empty()
    }
}

/// 表头声明的表数据。声明为 0 或超过实际长度都算坏表头。
fn table_data(raw: &[u8]) -> Result<&[u8], ParseError> {
    let header = raw.get(..HEADER_LEN).ok_or(ParseError::TooShort)?;
    let declared = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
    raw.get(HEADER_LEN..HEADER_LEN + declared)
        .filter(|data| !data.is_empty())
        .ok_or(ParseError::BadHeader)
}

/// 从 `offset` 开始读一个结构，返回它和下一个结构的起始位置。
/// 读到结束标记时返回 `None`；数据越界或找不到字符串表结束时返回 `Err`。
fn read_structure<'a>(
    data: &'a [u8],
    offset: usize,
) -> Result<(Option<Structure<'a>>, usize), ParseError> {
    let head = data
        .get(offset..offset + STRUCTURE_HEADER_LEN)
        .ok_or(ParseError::Malformed { offset })?;
    let kind = head[0];
    let length = usize::from(head[1]);
    if length < STRUCTURE_HEADER_LEN {
        return Err(ParseError::Malformed { offset });
    }
    let end = offset + length;
    let formatted = data
        .get(offset + STRUCTURE_HEADER_LEN..end)
        .ok_or(ParseError::Malformed { offset })?;

    // 结束标记只有 4 字节的头，后面不再有结构。
    if kind == END_OF_TABLE && formatted.is_empty() {
        return Ok((None, data.len()));
    }

    // 字符串表以两个连续的 0 结束。最后一条字符串结尾的 0 就是其中的第一个。
    let terminator = data[end..]
        .windows(2)
        .position(|pair| pair == [0, 0])
        .ok_or(ParseError::Malformed { offset })?;
    let strings_end = end + terminator;

    Ok((
        Some(Structure {
            kind,
            formatted,
            strings: split_strings(&data[end..strings_end]),
        }),
        strings_end + 2,
    ))
}

/// 把字符串表的原始字节拆成一条条字符串。SMBIOS 只保证是 ASCII，其余字节按 UTF-8 宽松解码。
/// 最后一条字符串结尾的 0 先去掉，免得多出一条空串。
fn split_strings(area: &[u8]) -> Vec<String> {
    if area.is_empty() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(area);
    let text = text.strip_suffix('\0').unwrap_or(&text);
    text.split('\0').map(str::to_owned).collect()
}

/// 固件里常见的占位串。它们不是真实值，统一按 `FieldError::Unknown` 处理（§8.2.1）。
const PLACEHOLDERS: &[&str] = &[
    "to be filled by o.e.m.",
    "to be filled by o.e.m. by more string",
    "default string",
    "not specified",
    "not applicable",
    "not available",
    "no asset tag",
    "no enclosure",
    "none",
    "unknown",
    "empty",
    "n/a",
    "na",
    "sku",
    "system product name",
    "system version",
    "system manufacturer",
    "system serial number",
    "base board version",
    "base board serial number",
    "base board manufacturer",
];

/// 判断一个固件字符串是不是占位串。
fn is_placeholder(text: &str) -> bool {
    let lower = text.trim().to_ascii_lowercase();
    if lower.is_empty() || PLACEHOLDERS.contains(&lower.as_str()) {
        return true;
    }
    // 「Rev 1.xx」「XXXXXXXX」这类用 x 占位的版本号。
    if lower.contains("xxx") || lower.contains(".xx") {
        return true;
    }
    // 整串都是同一种填充字符（000000、------、******）。
    let mut characters = lower.chars();
    characters.next().is_some_and(|first| {
        characters.all(|character| character == first)
            && (first == '0' || !first.is_ascii_alphanumeric())
    })
}

/// 一个从表里读出来的文本字段。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldText {
    /// 读到了真实的字符串。
    Value(String),
    /// 固件没有设置，或者只填了占位串：按「未识别」处理。
    Unknown,
    /// 表里没有这种结构，或者这个版本的表里没有这个字段：这台机器的固件不提供。
    NotSupported,
}

impl FieldText {
    /// 装配成字段信封。值是从表里直接读来的，所以读到了就是 `Exact`。
    pub fn into_field(self, spec: &FieldSpec, source: Source) -> FieldValue<String> {
        match self {
            FieldText::Value(value) => spec.exact(value, source),
            FieldText::Unknown => spec.error(FieldError::Unknown, source, Confidence::Exact),
            FieldText::NotSupported => {
                spec.error(FieldError::NotSupported, source, Confidence::Exact)
            }
        }
    }
}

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
            vendor: FieldText::NotSupported,
            version: FieldText::NotSupported,
            release_date: FieldText::NotSupported,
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
            manufacturer: FieldText::NotSupported,
            model: FieldText::NotSupported,
            version: FieldText::NotSupported,
            serial_number: FieldText::NotSupported,
        },
        Some(structure) => Baseboard {
            manufacturer: text(structure, 0x04),
            model: text(structure, 0x05),
            version: text(structure, 0x06),
            serial_number: text(structure, 0x07),
        },
    }
}

/// 读取结构里偏移 `offset` 处的字符串：这个位置存的是字符串表里的编号。
fn text(structure: &Structure<'_>, offset: usize) -> FieldText {
    let Some(index) = structure.byte(offset) else {
        return FieldText::NotSupported;
    };
    match structure.string(index) {
        Some(value) if !is_placeholder(value) => FieldText::Value(value.trim().to_owned()),
        Some(_) | None => FieldText::Unknown,
    }
}

/// BIOS 的发布日期（08h）。固件里最常见的是 `MM/DD/YYYY`，整理成 `YYYY-MM-DD`；
/// 认不出的格式不猜，原样保留。
fn release_date(structure: &Structure<'_>) -> FieldText {
    match text(structure, 0x08) {
        FieldText::Value(value) => {
            FieldText::Value(normalize_date(&value).map_or(value, |date| date.to_string()))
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

/// 把一张原始表脱敏成可以入库的测试样本。
///
/// 只有解析器会用到的结构（BIOS、整机、主板）保留内容，并且：
/// - 整机、主板的序列号与资产标签换成固定的假值；
/// - 整机的 UUID 换成固定的假值。
///
/// 其余结构的格式区清零、字符串表清空，但数量、类型、长度与顺序都不变。
pub fn scrub(raw: &[u8]) -> Result<Vec<u8>, ParseError> {
    let header = raw.get(..HEADER_LEN).ok_or(ParseError::TooShort)?;
    let data = table_data(raw)?;

    let mut out: Vec<u8> = Vec::with_capacity(data.len());
    let mut offset = 0;
    loop {
        let (structure, next) = read_structure(data, offset)?;
        // 结构头（类型、长度、句柄）原样保留。
        out.extend_from_slice(&data[offset..offset + STRUCTURE_HEADER_LEN]);
        let Some(structure) = structure else {
            // 结束标记固定带两个 0，和真机上的表保持一致。
            out.extend_from_slice(&[0, 0]);
            break;
        };
        let kind = structure.kind;
        let keep = matches!(kind, TYPE_BIOS | TYPE_SYSTEM | TYPE_BASEBOARD);

        // 格式区。
        if kind == TYPE_SYSTEM {
            // 整机的 UUID 在 08h–17h，换成固定的假值。
            let mut replaced = structure.formatted.to_vec();
            let start = UUID_OFFSET - STRUCTURE_HEADER_LEN;
            let end = (UUID_OFFSET + UUID_LEN - STRUCTURE_HEADER_LEN).min(replaced.len());
            if let Some(uuid) = replaced.get_mut(start..end) {
                for (index, byte) in uuid.iter_mut().enumerate() {
                    *byte = index as u8 + 1;
                }
            }
            out.extend_from_slice(&replaced);
        } else if keep {
            out.extend_from_slice(structure.formatted);
        } else {
            out.extend(std::iter::repeat_n(0, structure.formatted.len()));
        }

        // 字符串表。
        if keep {
            for (index, value) in structure.strings.iter().enumerate() {
                out.extend_from_slice(scrub_string(kind, index + 1, value).as_bytes());
                out.push(0);
            }
            out.push(0);
        } else {
            out.extend_from_slice(&[0, 0]);
        }
        offset = next;
    }

    let mut result = header.to_vec();
    let length = u32::try_from(out.len()).unwrap_or(u32::MAX);
    result[4..8].copy_from_slice(&length.to_le_bytes());
    result.extend_from_slice(&out);
    Ok(result)
}

/// 按下标（从 1 开始）判断某个字符串是否敏感，是的话换成假值。
fn scrub_string(kind: u8, index: usize, value: &str) -> String {
    let sensitive = match kind {
        TYPE_SYSTEM => matches!(index, 4 | 6),
        TYPE_BASEBOARD => matches!(index, 4 | 5),
        _ => false,
    };
    if sensitive && !value.is_empty() {
        format!("SCRUBBED-{index}")
    } else {
        value.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_are_recognized() {
        for text in [
            "Default string",
            "To Be Filled By O.E.M.",
            "System Product Name",
            "None",
            "N/A",
            "Not Specified",
            "Rev 1.xx",
            "XXXXXXXX",
            "000000000",
            "------",
            "  ",
        ] {
            assert!(is_placeholder(text), "{text:?} 应是占位串");
        }
        for text in [
            "ASUS",
            "TUF GAMING B850M-PLUS WIFI7",
            "1804",
            "American Megatrends Inc.",
            "X670E",
            "1408123456789",
        ] {
            assert!(!is_placeholder(text), "{text:?} 不应是占位串");
        }
    }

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

    /// 手工拼一张最小合法的表：8 字节表头、一个指定类型的结构、结束标记。
    fn mini_table(kind: u8, formatted: &[u8], strings: &[&str]) -> Vec<u8> {
        let mut data = Vec::new();
        data.push(kind);
        data.push((STRUCTURE_HEADER_LEN + formatted.len()) as u8);
        data.extend_from_slice(&[0x00, 0x00]);
        data.extend_from_slice(formatted);
        for text in strings {
            data.extend_from_slice(text.as_bytes());
            data.push(0);
        }
        // 字符串表以两个连续的 0 结束：最后一条字符串结尾的 0 算第一个，没有字符串时补两个。
        data.extend(std::iter::repeat_n(
            0,
            if strings.is_empty() { 2 } else { 1 },
        ));
        data.extend_from_slice(&[END_OF_TABLE, STRUCTURE_HEADER_LEN as u8, 0xFF, 0xFF, 0, 0]);
        let mut raw = vec![0, 3, 6, 0];
        raw.extend_from_slice(&(data.len() as u32).to_le_bytes());
        raw.extend_from_slice(&data);
        raw
    }

    #[test]
    fn bios_strings_are_read_from_their_offsets() {
        // 04h 厂商=1，05h 版本=2，06h–07h 起始段地址 0xF000，08h 日期=3。
        let raw = mini_table(
            TYPE_BIOS,
            &[1, 2, 0x00, 0xF0, 3],
            &["AMI", "1804", "09/15/2026"],
        );
        let info = bios(&Tables::parse(&raw).unwrap());
        assert_eq!(info.vendor, FieldText::Value("AMI".to_owned()));
        assert_eq!(info.version, FieldText::Value("1804".to_owned()));
        assert_eq!(info.release_date, FieldText::Value("2026-09-15".to_owned()));
    }

    #[test]
    fn unreadable_bios_strings_degrade() {
        // 日期认不出格式：原样保留。版本是占位串：未识别。
        let raw = mini_table(
            TYPE_BIOS,
            &[1, 0, 0x00, 0xF0, 3],
            &["AMI", "Rev 1.xx", "15.09.2026"],
        );
        let info = bios(&Tables::parse(&raw).unwrap());
        assert_eq!(info.version, FieldText::Unknown);
        assert_eq!(info.release_date, FieldText::Value("15.09.2026".to_owned()));

        // 老固件的 BIOS 结构只到 07h：没有日期这个字段。
        let raw = mini_table(TYPE_BIOS, &[1, 2, 0x00, 0xF0], &["AMI", "1.0"]);
        let info = bios(&Tables::parse(&raw).unwrap());
        assert_eq!(info.release_date, FieldText::NotSupported);
    }

    #[test]
    fn unset_strings_are_unknown_and_missing_structures_are_not_supported() {
        // 04h 厂商=1，05h 型号=0（没设置），06h 版本指向不存在的编号，07h 序列号=2。
        let raw = mini_table(TYPE_BASEBOARD, &[1, 0, 9, 2], &["ASUS", "   "]);
        let tables = Tables::parse(&raw).unwrap();
        let board = baseboard(&tables);
        assert_eq!(board.manufacturer, FieldText::Value("ASUS".to_owned()));
        assert_eq!(board.model, FieldText::Unknown);
        assert_eq!(board.version, FieldText::Unknown);
        assert_eq!(board.serial_number, FieldText::Unknown);
        assert_eq!(bios(&tables).vendor, FieldText::NotSupported);
    }

    #[test]
    fn fields_beyond_the_end_of_a_short_structure_are_not_supported() {
        // 老固件的主板结构只到 04h：后面的字段都读不到。
        let raw = mini_table(TYPE_BASEBOARD, &[1], &["ASUS"]);
        let board = baseboard(&Tables::parse(&raw).unwrap());
        assert_eq!(board.manufacturer, FieldText::Value("ASUS".to_owned()));
        assert_eq!(board.model, FieldText::NotSupported);
        assert_eq!(board.version, FieldText::NotSupported);
        assert_eq!(board.serial_number, FieldText::NotSupported);
    }

    #[test]
    fn malformed_tables_are_rejected() {
        assert_eq!(Tables::parse(&[]), Err(ParseError::TooShort));
        assert_eq!(Tables::parse(&[0; 7]), Err(ParseError::TooShort));
        // 表头声明了 100 字节，实际只有 0 字节。
        let mut bad_header = vec![0, 3, 6, 0, 100, 0, 0, 0];
        bad_header.extend_from_slice(&[0; 8]);
        assert_eq!(Tables::parse(&bad_header), Err(ParseError::BadHeader));

        // 结构长度为 0（小于 4 字节的头）。
        let mut truncated = vec![0, 3, 6, 0, 4, 0, 0, 0, TYPE_BIOS, 0, 0, 0];
        assert_eq!(
            Tables::parse(&truncated),
            Err(ParseError::Malformed { offset: 0 })
        );

        // 声明 6 字节，但字符串表没有结束标记。
        truncated.truncate(8);
        truncated[4] = 6;
        truncated.extend_from_slice(&[TYPE_BIOS, 4, 0, 0, 1, 2]);
        assert_eq!(
            Tables::parse(&truncated),
            Err(ParseError::Malformed { offset: 0 })
        );
    }

    #[test]
    fn scrub_removes_identifying_values_and_keeps_the_layout() {
        let uuid = [0xABu8; 16];
        // 类型 1 的格式区：04h–07h 四个字符串编号，08h–17h 是 UUID，18h 是唤醒方式。
        let mut system = vec![1, 2, 3, 4];
        system.extend_from_slice(&uuid);
        system.push(6);
        let mut raw = mini_table(
            TYPE_BASEBOARD,
            &[1, 2, 3, 4, 0],
            &["ACME", "Board 1", "1.0", "REAL-SERIAL"],
        );
        // 在结束标记之前再放进整机和两个不保留的结构（类型 4 带内容，类型 127 之外）。
        let end = raw.len() - 6;
        let mut extra = vec![TYPE_SYSTEM, (system.len() + 4) as u8, 0x08, 0];
        extra.extend_from_slice(&system);
        // 类型 1：05h 产品、07h 序列号、08h 资产标签，这里再放一条不敏感的 SKU。
        for text in [
            "ACME",
            "Desktop",
            "1.0",
            "REAL-SYSTEM-SERIAL",
            "SKU-1",
            "REAL-ASSET-TAG",
        ] {
            extra.extend_from_slice(text.as_bytes());
            extra.push(0);
        }
        extra.push(0);
        // 类型 4：格式区 28 字节，字符串表里有一条字符串。
        extra.extend_from_slice(&[4, 4 + 28, 0x0A, 0]);
        extra.extend(std::iter::repeat_n(0xAAu8, 28));
        extra.extend_from_slice(b"PROCESSOR-SERIAL\0\0");
        raw.splice(end..end, extra);
        let length = u32::try_from(raw.len() - HEADER_LEN).unwrap();
        raw[4..8].copy_from_slice(&length.to_le_bytes());

        let scrubbed = scrub(&raw).unwrap();
        let tables = Tables::parse(&scrubbed).unwrap();
        assert_eq!(tables.len(), 3, "结构数量不变");

        let board = baseboard(&tables);
        assert_eq!(
            board.serial_number,
            FieldText::Value("SCRUBBED-4".to_owned())
        );
        assert_eq!(board.model, FieldText::Value("Board 1".to_owned()));

        let system = tables.first(TYPE_SYSTEM).unwrap();
        // 类型 1 的格式区去掉 4 字节头之后，UUID 在下标 4–19。
        assert_eq!(
            &system.formatted[4..20],
            &[1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16][..]
        );
        assert_eq!(system.string(4), Some("SCRUBBED-4"));
        assert_eq!(system.string(5), Some("SKU-1"), "不敏感的字符串原样保留");
        assert_eq!(system.string(6), Some("SCRUBBED-6"));

        let other = &tables.structures[2];
        assert_eq!(other.kind, 4);
        assert!(
            other.formatted.iter().all(|byte| *byte == 0),
            "其余结构的格式区清零"
        );
        assert!(other.strings.is_empty(), "其余结构的字符串表清空");
        assert_eq!(other.formatted.len(), 28, "结构长度不变");

        // 再脱敏一次结果不变：样本已经是脱敏后的形态。
        assert_eq!(scrub(&scrubbed).unwrap(), scrubbed);
    }
}
