//! 把原始表拆成一个个结构，以及各处共用的小工具。只供 [`super`] 里的解析器使用。
//!
//! 这里出现的偏移都按规范的写法，从结构开头算起。

use crate::field::{Confidence, FieldError, FieldSpec, FieldValue, Source};

/// 原始表开头的表头长度。
pub(super) const HEADER_LEN: usize = 8;
/// 每个结构开头的头（类型、长度、句柄）的长度。
pub(super) const STRUCTURE_HEADER_LEN: usize = 4;
/// 结束标记的结构类型。
pub(super) const END_OF_TABLE: u8 = 0x7F;

/// 结构类型：BIOS 信息。
pub(super) const TYPE_BIOS: u8 = 0;
/// 结构类型：整机信息。
pub(super) const TYPE_SYSTEM: u8 = 1;
/// 结构类型：主板。
pub(super) const TYPE_BASEBOARD: u8 = 2;
/// 结构类型：物理内存阵列。
pub(super) const TYPE_MEMORY_ARRAY: u8 = 16;
/// 结构类型：内存设备。
pub(super) const TYPE_MEMORY_DEVICE: u8 = 17;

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
pub(super) struct Structure<'a> {
    pub(super) kind: u8,
    /// 去掉 4 字节头之后的格式区。
    formatted: &'a [u8],
    /// 字符串表，下标就是 SMBIOS 的字符串编号减一。
    strings: Vec<String>,
}

impl Structure<'_> {
    /// 结构里偏移 `offset` 处的一个字节；结构比这个偏移还短时返回 `None`。
    pub(super) fn byte(&self, offset: usize) -> Option<u8> {
        self.formatted
            .get(offset.checked_sub(STRUCTURE_HEADER_LEN)?)
            .copied()
    }

    /// 结构里从 `offset` 开始的 `len` 个字节；结构不够长时返回 `None`。
    fn bytes(&self, offset: usize, len: usize) -> Option<&[u8]> {
        let start = offset.checked_sub(STRUCTURE_HEADER_LEN)?;
        self.formatted.get(start..start + len)
    }

    /// 偏移 `offset` 处的小端 16 位整数。
    pub(super) fn word(&self, offset: usize) -> Option<u16> {
        self.bytes(offset, 2)
            .and_then(|raw| <[u8; 2]>::try_from(raw).ok())
            .map(u16::from_le_bytes)
    }

    /// 偏移 `offset` 处的小端 32 位整数。
    pub(super) fn dword(&self, offset: usize) -> Option<u32> {
        self.bytes(offset, 4)
            .and_then(|raw| <[u8; 4]>::try_from(raw).ok())
            .map(u32::from_le_bytes)
    }

    /// 字符串表里编号为 `index` 的原始字符串。SMBIOS 规定 0 表示「没有设置」；越界也按没有设置处理。
    pub(super) fn text(&self, index: u8) -> Option<&str> {
        if index == 0 {
            return None;
        }
        self.strings
            .get(usize::from(index) - 1)
            .map(|value| value.as_str())
    }

    /// 格式区与字符串表的原样内容。脱敏时要逐字节重写，才需要它们。
    pub(super) fn raw(&self) -> (&[u8], &[String]) {
        (self.formatted, &self.strings)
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

    /// 表里某种类型的第一个结构。主板、BIOS 这类一种类型只有一条的才用它。
    pub(super) fn first(&self, kind: u8) -> Option<&Structure<'a>> {
        self.of_kind(kind).next()
    }

    /// 表里某种类型的全部结构，按出现的先后。内存插槽这类一种类型有多条结构的才用它。
    pub(super) fn of_kind(&self, kind: u8) -> impl Iterator<Item = &Structure<'a>> + '_ {
        self.structures
            .iter()
            .filter(move |structure| structure.kind == kind)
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
pub(super) fn table_data(raw: &[u8]) -> Result<&[u8], ParseError> {
    let header = raw.get(..HEADER_LEN).ok_or(ParseError::TooShort)?;
    let declared = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
    raw.get(HEADER_LEN..HEADER_LEN + declared)
        .filter(|data| !data.is_empty())
        .ok_or(ParseError::BadHeader)
}

/// 从 `offset` 开始读一个结构，返回它和下一个结构的起始位置。
/// 读到结束标记时返回 `None`；数据越界或找不到字符串表结束时返回 `Err`。
pub(super) fn read_structure<'a>(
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
pub(super) fn is_placeholder(text: &str) -> bool {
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

/// 一个从表里读出来的字段。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Field<T> {
    /// 直接读到的值。
    Value(T),
    /// 由表里的其他内容推断出来的值。
    Inferred(T),
    /// 固件没有设置，或者只填了占位串：按「未识别」处理。
    Unknown,
    /// 表里没有这种结构，或者这个版本的表里没有这个字段：这台机器的固件不提供。
    NotSupported,
}

impl<T> Field<T> {
    /// 装配成字段信封。直接读到的是 `Exact`，推断出来的是 `Estimated`。
    pub fn into_field(self, spec: &FieldSpec, source: Source) -> FieldValue<T> {
        match self {
            Field::Value(value) => spec.exact(value, source),
            Field::Inferred(value) => spec.estimated(value, source),
            Field::Unknown => spec.error(FieldError::Unknown, source, Confidence::Exact),
            Field::NotSupported => spec.error(FieldError::NotSupported, source, Confidence::Exact),
        }
    }
}

/// 文本字段。
pub type FieldText = Field<String>;

/// 读取结构里偏移 `offset` 处的字符串：这个位置存的是字符串表里的编号。
pub(super) fn text(structure: &Structure<'_>, offset: usize) -> FieldText {
    let Some(index) = structure.byte(offset) else {
        // 结构比这个偏移还短：固件那一代的规范里没有这个字段。
        return Field::NotSupported;
    };
    match structure.text(index) {
        Some(value) if !is_placeholder(value) => Field::Value(value.trim().to_owned()),
        Some(_) | None => Field::Unknown,
    }
}

#[cfg(test)]
pub(super) mod testing {
    /// 手工拼一个结构：4 字节头、格式区、字符串表。
    pub fn structure(kind: u8, formatted: &[u8], strings: &[&str]) -> Vec<u8> {
        assert!(formatted.len() <= u8::MAX as usize - super::STRUCTURE_HEADER_LEN);
        let mut data = Vec::new();
        data.push(kind);
        data.push((super::STRUCTURE_HEADER_LEN + formatted.len()) as u8);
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
        data
    }

    /// 把若干结构拼成一张完整的表：8 字节表头、这些结构、结束标记。
    pub fn table(parts: &[Vec<u8>]) -> Vec<u8> {
        let mut data = Vec::new();
        for part in parts {
            data.extend_from_slice(part);
        }
        data.extend_from_slice(&[super::END_OF_TABLE, 4, 0xFF, 0xFF, 0, 0]);
        let mut raw = vec![0, 3, 6, 0];
        raw.extend_from_slice(&(data.len() as u32).to_le_bytes());
        raw.extend_from_slice(&data);
        raw
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{structure, table};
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
    fn structures_are_read_in_order_with_their_strings() {
        let raw = table(&[
            structure(4, &[0xAA, 0xBB], &["socket"]),
            structure(4, &[0xCC], &[]),
        ]);
        let tables = Tables::parse(&raw).unwrap();
        assert_eq!(tables.len(), 2);
        let kinds: Vec<u8> = tables.of_kind(4).map(|item| item.kind).collect();
        assert_eq!(kinds, [4, 4]);
        assert!(tables.first(TYPE_BIOS).is_none());

        let first = tables.first(4).unwrap();
        let (formatted, strings) = first.raw();
        assert_eq!(formatted, &[0xAA, 0xBB]);
        assert_eq!(strings, ["socket"]);
        assert_eq!(first.text(1), Some("socket"));
        assert_eq!(first.text(0), None, "0 表示没有设置");
        assert_eq!(first.text(2), None, "越界也按没有设置处理");
    }

    #[test]
    fn integers_are_little_endian_and_absent_past_the_end() {
        let raw = table(&[structure(
            4,
            &[
                0x34, 0x12, 0x78, 0x56, 0x34, 0x12, 0xEF, 0xCD, 0xAB, 0x89, 0x67, 0x45, 0x23, 0x01,
            ],
            &[],
        )]);
        let tables = Tables::parse(&raw).unwrap();
        let item = tables.first(4).unwrap();
        assert_eq!(item.word(0x04), Some(0x1234));
        assert_eq!(item.dword(0x06), Some(0x1234_5678));
        assert_eq!(item.word(0x0E), Some(0x4567));
        assert_eq!(item.word(0x10), Some(0x0123));
        assert_eq!(item.byte(0x11), Some(0x01));
        assert_eq!(item.word(0x11), None, "跨过结构末尾的整数读不到");
        assert_eq!(item.byte(0x12), None);
        assert_eq!(item.word(0x03), None, "头部的字节不算在格式区里");
    }

    #[test]
    fn text_fields_distinguish_unset_from_absent() {
        // 04h 指向字符串 1，05h 指向占位串，06h 没设置，07h 指向不存在的编号，结构到 07h 为止。
        let raw = table(&[structure(4, &[1, 2, 0, 9], &["AMD", "None"])]);
        let tables = Tables::parse(&raw).unwrap();
        let item = tables.first(4).unwrap();
        assert_eq!(text(item, 0x04), Field::Value("AMD".to_owned()));
        assert_eq!(text(item, 0x05), Field::Unknown);
        assert_eq!(text(item, 0x06), Field::Unknown);
        assert_eq!(text(item, 0x07), Field::Unknown);
        assert_eq!(text(item, 0x08), Field::NotSupported);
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
}
