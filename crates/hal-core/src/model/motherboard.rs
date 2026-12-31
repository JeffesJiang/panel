//! 主板与 BIOS（FR-03）。芯片组、插槽、TPM 在后续里程碑补全。

use serde::{Deserialize, Serialize};

use crate::field::FieldValue;
use crate::hardware_struct;

/// 固件类型，指这台机器当前以哪种方式启动。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FirmwareType {
    Uefi,
    /// 传统 BIOS。
    Legacy,
}

hardware_struct! {
    /// 主板与 BIOS 信息。
    pub struct MotherboardInfo: motherboard_specs ("motherboard") {
        /// 主板厂商。
        pub manufacturer: FieldValue<String> =
            (Unit::None, Privilege::User, [Source::SmBios], [Confidence::Exact], false);
        /// 主板型号。
        pub model: FieldValue<String> =
            (Unit::None, Privilege::User, [Source::SmBios], [Confidence::Exact], false);
        /// 主板版本（PCB 版本）。
        pub version: FieldValue<String> =
            (Unit::None, Privilege::User, [Source::SmBios], [Confidence::Exact], false);
        /// 主板序列号。
        pub serial_number: FieldValue<String> =
            (Unit::None, Privilege::User, [Source::SmBios], [Confidence::Exact], true);
        /// BIOS 厂商。
        pub bios_vendor: FieldValue<String> =
            (Unit::None, Privilege::User, [Source::SmBios], [Confidence::Exact], false);
        /// BIOS 版本。
        pub bios_version: FieldValue<String> =
            (Unit::None, Privilege::User, [Source::SmBios], [Confidence::Exact], false);
        /// BIOS 发布日期，通常是 `YYYY-MM-DD`。
        pub bios_date: FieldValue<String> =
            (Unit::None, Privilege::User, [Source::SmBios], [Confidence::Exact], false);
        pub firmware_type: FieldValue<FirmwareType> =
            (Unit::None, Privilege::User, [Source::WindowsApi], [Confidence::Exact], false);
        /// 安全启动是否开启。Legacy 模式下没有这个概念。
        pub secure_boot: FieldValue<bool> =
            (Unit::None, Privilege::User, [Source::Registry], [Confidence::Exact], false);
    }
}
