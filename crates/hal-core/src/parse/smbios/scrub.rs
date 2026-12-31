//! 把原始表脱敏成可以入库的测试样本。
//!
//! 解析器会用到的结构（BIOS、整机、主板、内存设备）保留内容，并且：
//! - 序列号与资产标签换成固定的假值；
//! - 整机的 UUID 换成固定的假值。
//!
//! 其余结构的格式区清零、字符串表清空，但数量、类型、长度与顺序都不变。

use super::table::{
    HEADER_LEN, ParseError, STRUCTURE_HEADER_LEN, TYPE_BASEBOARD, TYPE_BIOS, TYPE_MEMORY_DEVICE,
    TYPE_SYSTEM, read_structure, table_data,
};

/// 整机结构（类型 1）里 UUID 的偏移与长度。
const UUID_OFFSET: usize = 0x08;
const UUID_LEN: usize = 16;

/// 把一张原始表脱敏成可以入库的测试样本。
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
        let kept = is_kept(kind);
        let (formatted, strings) = structure.raw();

        // 格式区。
        if kind == TYPE_SYSTEM {
            // 整机的 UUID 在 08h–17h，换成固定的假值。
            let mut replaced = formatted.to_vec();
            let start = UUID_OFFSET - STRUCTURE_HEADER_LEN;
            let end = (UUID_OFFSET + UUID_LEN - STRUCTURE_HEADER_LEN).min(replaced.len());
            if let Some(uuid) = replaced.get_mut(start..end) {
                for (index, byte) in uuid.iter_mut().enumerate() {
                    *byte = index as u8 + 1;
                }
            }
            out.extend_from_slice(&replaced);
        } else if kept {
            out.extend_from_slice(formatted);
        } else {
            out.extend(std::iter::repeat_n(0, formatted.len()));
        }

        // 字符串表。
        if kept {
            for (index, value) in strings.iter().enumerate() {
                // 字符串编号从 1 起，最多 255 条。
                let index = index as u8 + 1;
                let is_sensitive = sensitive_offsets(kind)
                    .iter()
                    .any(|offset| structure.byte(*offset) == Some(index));
                if is_sensitive && !value.is_empty() {
                    out.extend_from_slice(format!("SCRUBBED-{index}").as_bytes());
                } else {
                    out.extend_from_slice(value.as_bytes());
                }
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

/// 解析器会用到的结构。
fn is_kept(kind: u8) -> bool {
    matches!(
        kind,
        TYPE_BIOS | TYPE_SYSTEM | TYPE_BASEBOARD | TYPE_MEMORY_DEVICE
    )
}

/// 各结构里存放「序列号」「资产标签」字符串编号的位置（规范表 10、表 13、表 76）。
/// 整机结构（类型 1）没有资产标签：它的 08h 起是 UUID。
///
/// 按引用关系找敏感字符串，而不是按它排在字符串表里的第几条：固件省略某个字符串时，后面的序号会前移。
fn sensitive_offsets(kind: u8) -> &'static [usize] {
    match kind {
        TYPE_SYSTEM => &[0x07],
        TYPE_BASEBOARD => &[0x07, 0x08],
        TYPE_MEMORY_DEVICE => &[0x18, 0x19],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::super::table::Tables;
    use super::super::table::testing::{structure, table};
    use super::*;

    /// 解析后的字符串表：某个结构里编号为 `index` 的字符串。
    fn string_of(raw: &[u8], kind: u8, nth: usize, index: u8) -> Option<String> {
        let data = table_data(raw).ok()?;
        let mut offset = 0;
        let mut seen = 0;
        loop {
            let (structure, next) = read_structure(data, offset).ok()?;
            let structure = structure?;
            if structure.kind == kind {
                if seen == nth {
                    return structure.text(index).map(str::to_owned);
                }
                seen += 1;
            }
            offset = next;
        }
    }

    #[test]
    fn identifying_values_are_replaced_by_reference_and_the_layout_is_kept() {
        let uuid = [0xABu8; 16];
        // 类型 1 的格式区：04h–07h 四个字符串编号，08h–17h 是 UUID，18h 唤醒方式，19h SKU=5，1Ah 产品系列=6。
        // 整机结构没有资产标签字段。
        let mut system = vec![1, 2, 3, 4];
        system.extend_from_slice(&uuid);
        system.extend_from_slice(&[6, 5, 6]);
        // 类型 2：07h 序列号=4，08h 资产标签=5。
        let baseboard = structure(
            TYPE_BASEBOARD,
            &[1, 2, 3, 4, 5],
            &["ACME", "Board 1", "1.0", "REAL-SERIAL", "REAL-ASSET-TAG"],
        );
        let mut extra = vec![TYPE_SYSTEM, (system.len() + 4) as u8, 0x08, 0];
        extra.extend_from_slice(&system);
        for text in [
            "ACME",
            "Desktop",
            "1.0",
            "REAL-SYSTEM-SERIAL",
            "SKU-1",
            "FAMILY-NAME",
        ] {
            extra.extend_from_slice(text.as_bytes());
            extra.push(0);
        }
        extra.push(0);
        // 类型 4：格式区 28 字节，字符串表里有一条字符串。
        extra.extend_from_slice(&[4, 4 + 28, 0x0A, 0]);
        extra.extend(std::iter::repeat_n(0xAAu8, 28));
        extra.extend_from_slice(b"PROCESSOR-SERIAL\0\0");
        let raw = table(&[baseboard, extra]);

        let scrubbed = scrub(&raw).unwrap();
        let tables = Tables::parse(&scrubbed).unwrap();
        assert_eq!(tables.len(), 3, "结构数量不变");

        assert_eq!(
            string_of(&scrubbed, TYPE_BASEBOARD, 0, 4).as_deref(),
            Some("SCRUBBED-4")
        );
        assert_eq!(
            string_of(&scrubbed, TYPE_BASEBOARD, 0, 5).as_deref(),
            Some("SCRUBBED-5"),
            "主板的资产标签（08h）"
        );
        assert_eq!(
            string_of(&scrubbed, TYPE_BASEBOARD, 0, 2).as_deref(),
            Some("Board 1"),
            "不敏感的字符串原样保留"
        );
        assert_eq!(
            string_of(&scrubbed, TYPE_SYSTEM, 0, 4).as_deref(),
            Some("SCRUBBED-4")
        );
        assert_eq!(
            string_of(&scrubbed, TYPE_SYSTEM, 0, 5).as_deref(),
            Some("SKU-1")
        );
        assert_eq!(
            string_of(&scrubbed, TYPE_SYSTEM, 0, 6).as_deref(),
            Some("FAMILY-NAME"),
            "整机结构没有资产标签，产品系列原样保留"
        );

        let system = tables.first(TYPE_SYSTEM).unwrap();
        let (formatted, _) = system.raw();
        // 类型 1 的格式区去掉 4 字节头之后，UUID 在下标 4–19。
        assert_eq!(
            &formatted[4..20],
            &[1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16][..]
        );

        let other = &tables.of_kind(4).next().unwrap();
        let (formatted, strings) = other.raw();
        assert!(
            formatted.iter().all(|byte| *byte == 0),
            "其余结构的格式区清零"
        );
        assert!(strings.is_empty(), "其余结构的字符串表清空");
        assert_eq!(formatted.len(), 28, "结构长度不变");

        // 再脱敏一次结果不变：样本已经是脱敏后的形态。
        assert_eq!(scrub(&scrubbed).unwrap(), scrubbed);
    }

    #[test]
    fn memory_serials_are_found_even_when_the_string_order_is_unusual() {
        // 这块固件把序列号放在字符串表第一条：10h 位置=2，11h 通道=3，17h 厂商=5，18h 序列号=1，
        // 19h 资产标签=4，1Ah 型号=6。
        let device = structure(
            TYPE_MEMORY_DEVICE,
            &[
                0, 1, 0xFF, 0xFF, 64, 0, 64, 0, 0x00, 0x40, 0x09, 0, 2, 3, 0x22, 0, 0, 0x70, 0x17,
                5, 1, 4, 6, 1,
            ],
            &[
                "REAL-SERIAL",
                "DIMM 1",
                "P0 CHANNEL A",
                "REAL-ASSET",
                "Jazer",
                "PART-1",
            ],
        );
        let scrubbed = scrub(&table(&[device])).unwrap();
        for (index, expected) in [
            (1, Some("SCRUBBED-1")),
            (2, Some("DIMM 1")),
            (3, Some("P0 CHANNEL A")),
            (4, Some("SCRUBBED-4")),
            (5, Some("Jazer")),
            (6, Some("PART-1")),
        ] {
            assert_eq!(
                string_of(&scrubbed, TYPE_MEMORY_DEVICE, 0, index).as_deref(),
                expected
            );
        }
    }
}
