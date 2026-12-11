//! 显卡相关原始值的整理。

/// 内置的 PCI 厂商表。完整的 pci.ids 在后续里程碑作为数据资产引入（需求文档 §5.4），
/// 这里只收三家 GPU 厂商，保证「大厂的显卡不会被标成未识别」。
pub fn vendor_name(vendor_id: u32) -> Option<&'static str> {
    match vendor_id {
        0x8086 => Some("Intel"),
        0x1002 => Some("AMD"),
        0x10DE => Some("NVIDIA"),
        _ => None,
    }
}

/// PCI 设备的展示标识 `VID:PID`：四位十六进制、字母大写，例如 `10DE:2786`。
pub fn pci_id(vendor_id: u32, device_id: u32) -> String {
    format!("{vendor_id:04X}:{device_id:04X}")
}

/// 厂商不在表里时，只显示厂商标识本身，例如 `1A2B`。
pub fn vendor_label(vendor_id: u32) -> String {
    format!("{vendor_id:04X}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_gpu_vendors_have_names() {
        assert_eq!(vendor_name(0x8086), Some("Intel"));
        assert_eq!(vendor_name(0x1002), Some("AMD"));
        assert_eq!(vendor_name(0x10DE), Some("NVIDIA"));
        assert_eq!(vendor_name(0x1A2B), None);
    }

    #[test]
    fn pci_ids_are_upper_case_hex_with_padding() {
        assert_eq!(pci_id(0x10DE, 0x2786), "10DE:2786");
        assert_eq!(pci_id(0x1234, 0x0042), "1234:0042");
        assert_eq!(vendor_label(0x1A2B), "1A2B");
        assert_eq!(vendor_label(0x0007), "0007");
    }
}
