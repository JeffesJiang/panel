//! 诊断用途的原始数据入口，例如给测试录制原始样本。不属于 HAL 接口，正式功能不调用。
//!
//! 返回的都是没有整理过的原始数据，**可能含有序列号、UUID 等敏感信息**，不要原样外传。

use super::smbios;

/// 本机的 SMBIOS 原始表（含表头）。失败时返回原因。
pub fn smbios_raw_table() -> Result<Vec<u8>, String> {
    smbios::raw_table().map_err(|error| format!("读取 SMBIOS 表失败：{error}"))
}
