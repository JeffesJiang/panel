//! 显卡（FR-05）。
//!
//! 一台机器可能有多块显卡，所以模块数据是 [`GpuAdapter`] 的列表。M2 先做适配器本身的基本信息；
//! 占用率、温度、输出接口与显示器信息在后续切片补。

use crate::field::FieldValue;
use crate::hardware_struct;

hardware_struct! {
    /// 一块显卡，对应一个 DXGI 适配器（软件渲染器不算）。
    pub struct GpuAdapter: gpu_specs ("gpu") {
        /// 型号（适配器的描述字符串）。
        pub model: FieldValue<String> =
            (Unit::None, Privilege::User, [Source::Dxgi], [Confidence::Exact], false);
        /// 厂商名称。内置厂商表里有的是 `StaticDb` + `Derived`；表里没有的厂商只给出标识，
        /// 来源记为 `Dxgi`、置信度为 `Unknown`（NFR-17）。
        pub vendor: FieldValue<String> =
            (Unit::None, Privilege::User, [Source::StaticDb, Source::Dxgi], [Confidence::Derived, Confidence::Unknown], false);
        /// PCI 设备标识 `VID:PID`（十六进制）。没收录的设备靠它去搜索（NFR-17）。
        pub device_id: FieldValue<String> =
            (Unit::None, Privilege::User, [Source::Dxgi], [Confidence::Exact], false);
        /// 独立显存容量。
        pub dedicated_memory: FieldValue<u64> =
            (Unit::Byte, Privilege::User, [Source::Dxgi], [Confidence::Exact], false);
        /// 显存用完后可以借用的系统内存上限。
        pub shared_memory: FieldValue<u64> =
            (Unit::Byte, Privilege::User, [Source::Dxgi], [Confidence::Exact], false);
    }
}
