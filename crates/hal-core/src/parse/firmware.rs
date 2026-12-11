//! 主板与固件相关原始值的整理。

/// `GetFirmwareType` 返回的固件类型对应的展示名。
///
/// 1 是传统 BIOS，2 是 UEFI。0（未知）与其他值返回 `None`，调用方应标记为未识别。
pub fn type_label(raw: i32) -> Option<&'static str> {
    match raw {
        1 => Some("Legacy BIOS"),
        2 => Some("UEFI"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn firmware_types_are_named() {
        assert_eq!(type_label(1), Some("Legacy BIOS"));
        assert_eq!(type_label(2), Some("UEFI"));
        assert_eq!(type_label(0), None);
        assert_eq!(type_label(3), None);
    }
}
