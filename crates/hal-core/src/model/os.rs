//! 操作系统（FR-09）。

use crate::field::FieldValue;
use crate::hardware_struct;

hardware_struct! {
    /// 操作系统信息。M1 只含摘要页要用的字段，M3 补全。
    pub struct OsInfo: os_specs ("os") {
        /// 产品名，例如 `Windows 11 Pro`。
        pub name: FieldValue<String> =
            (Unit::None, Privilege::User, [Source::Registry, Source::Wmi], [Confidence::Exact], false);
        /// 显示版本，例如 `24H2`。
        pub display_version: FieldValue<String> =
            (Unit::None, Privilege::User, [Source::Registry, Source::Wmi], [Confidence::Exact], false);
        /// 内部版本号，含修订号，例如 `26100.4061`。
        pub build: FieldValue<String> =
            (Unit::None, Privilege::User, [Source::Registry, Source::Wmi], [Confidence::Exact], false);
        /// 系统架构，例如 `x64`、`arm64`。不认识的架构名原样展示，置信度为 `Unknown`。
        pub arch: FieldValue<String> =
            (Unit::None, Privilege::User, [Source::Registry], [Confidence::Exact, Confidence::Unknown], false);
        /// 设备名（主机名）。
        pub device_name: FieldValue<String> =
            (Unit::None, Privilege::User, [Source::WindowsApi], [Confidence::Exact], true);
        /// 当前登录用户名。
        pub user_name: FieldValue<String> =
            (Unit::None, Privilege::User, [Source::WindowsApi], [Confidence::Exact], true);
    }
}
