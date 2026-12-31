//! 主板与固件相关原始值的整理。

use crate::model::FirmwareType;

/// `GetFirmwareType` 返回的固件类型。
///
/// 1 是传统 BIOS，2 是 UEFI。0（未知）与其他值返回 `None`，调用方应标记为未识别。
pub fn firmware_type(raw: i32) -> Option<FirmwareType> {
    match raw {
        1 => Some(FirmwareType::Legacy),
        2 => Some(FirmwareType::Uefi),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn firmware_types_are_recognized() {
        assert_eq!(firmware_type(1), Some(FirmwareType::Legacy));
        assert_eq!(firmware_type(2), Some(FirmwareType::Uefi));
        assert_eq!(firmware_type(0), None);
        assert_eq!(firmware_type(3), None);
    }
}
