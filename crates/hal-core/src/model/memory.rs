//! 内存（FR-04）。

use serde::{Deserialize, Serialize};

use crate::field::FieldValue;
use crate::hardware_struct;

/// 内存类型。值与 SMBIOS 类型 17 的 Memory Type 对应（规范表 78），只收了还会见到的几种。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MemoryType {
    Sdram,
    Ddr,
    Ddr2,
    Ddr3,
    Ddr4,
    Ddr5,
    Lpddr,
    Lpddr2,
    Lpddr3,
    Lpddr4,
    Lpddr5,
}

/// 通道模式。MVP 是按插槽布局推断的，权威读取要等内核驱动（需求文档 FR-04）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChannelMode {
    Single,
    Dual,
    Triple,
    Quad,
}

/// 插槽里有没有内存条。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MemorySlotState {
    Populated,
    Empty,
}

hardware_struct! {
    /// 一个内存插槽。固件为每个插槽报告一条记录，无论里面有没有内存条。
    pub struct MemorySlot: memory_slot_specs ("memory_slot") {
        /// 位置，例如 `DIMM_A1`。有些固件给每个插槽起的名字相同，要靠 `bank` 区分。
        pub locator: FieldValue<String> =
            (Unit::None, Privilege::User, [Source::SmBios], [Confidence::Exact], false);
        /// 通道，例如 `P0 CHANNEL A`。
        pub bank: FieldValue<String> =
            (Unit::None, Privilege::User, [Source::SmBios], [Confidence::Exact], false);
        pub state: FieldValue<MemorySlotState> =
            (Unit::None, Privilege::User, [Source::SmBios], [Confidence::Exact], false);
    }
}

hardware_struct! {
    /// 一根已安装的内存条。
    pub struct MemoryModule: memory_module_specs ("memory_module") {
        /// 所在插槽的位置。
        pub locator: FieldValue<String> =
            (Unit::None, Privilege::User, [Source::SmBios], [Confidence::Exact], false);
        /// 所在插槽的通道。
        pub bank: FieldValue<String> =
            (Unit::None, Privilege::User, [Source::SmBios], [Confidence::Exact], false);
        pub capacity: FieldValue<u64> =
            (Unit::Byte, Privilege::User, [Source::SmBios], [Confidence::Exact], false);
        /// 配置速率：开机时内存控制器实际使用的速率。
        pub speed: FieldValue<u64> =
            (Unit::TransferPerSecond, Privilege::User, [Source::SmBios], [Confidence::Exact], false);
        pub memory_type: FieldValue<MemoryType> =
            (Unit::None, Privilege::User, [Source::SmBios], [Confidence::Exact], false);
        /// 配置电压。
        pub voltage: FieldValue<u32> =
            (Unit::Millivolt, Privilege::User, [Source::SmBios], [Confidence::Exact], false);
        /// 模组厂。
        pub manufacturer: FieldValue<String> =
            (Unit::None, Privilege::User, [Source::SmBios], [Confidence::Exact], false);
        pub part_number: FieldValue<String> =
            (Unit::None, Privilege::User, [Source::SmBios], [Confidence::Exact], false);
        pub serial_number: FieldValue<String> =
            (Unit::None, Privilege::User, [Source::SmBios], [Confidence::Exact], true);
    }
}

hardware_struct! {
    /// 内存信息。
    pub struct MemoryInfo: memory_specs ("memory") {
        /// 物理内存总量。
        pub total_physical: FieldValue<u64> =
            (Unit::Byte, Privilege::User, [Source::WindowsApi], [Confidence::Exact], false);
        /// 当前可用的物理内存。
        pub available_physical: FieldValue<u64> =
            (Unit::Byte, Privilege::User, [Source::WindowsApi], [Confidence::Exact], false);
        /// 内存类型。各根内存条类型不一致时无法识别。
        pub memory_type: FieldValue<MemoryType> =
            (Unit::None, Privilege::User, [Source::SmBios], [Confidence::Exact], false);
        /// 等效速率。各根内存条的配置速率相同时直接取用；不一致时系统按最慢的一根运行，取最小值。
        pub speed: FieldValue<u64> = (
            Unit::TransferPerSecond,
            Privilege::User,
            [Source::SmBios],
            [Confidence::Exact, Confidence::Estimated],
            false
        );
        /// 通道模式，按插槽布局推断，可能误判。
        pub channel_mode: FieldValue<ChannelMode> =
            (Unit::None, Privilege::User, [Source::SmBios], [Confidence::Estimated], false);
        /// 内存插槽数量。
        pub slot_count: FieldValue<u32> =
            (Unit::None, Privilege::User, [Source::SmBios], [Confidence::Exact], false);
        /// 每个插槽有没有插内存条。
        pub slots: FieldValue<Vec<MemorySlot>> =
            (Unit::None, Privilege::User, [Source::SmBios], [Confidence::Exact], false);
        /// 已安装的每根内存条。
        pub modules: FieldValue<Vec<MemoryModule>> =
            (Unit::None, Privilege::User, [Source::SmBios], [Confidence::Exact], false);
        /// 时序，依次为 CL、tRCD、tRP、tRAS。②类字段：需要内核驱动，v0.2 评估（Q8-A）。
        pub timing: FieldValue<Vec<u16>> =
            (Unit::None, Privilege::AdminPlusRing0, [Source::Ring0], [Confidence::Derived], false);
    }
}
