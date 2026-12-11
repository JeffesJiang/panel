//! 处理器（FR-02）。

use crate::field::FieldValue;
use crate::hardware_struct;

hardware_struct! {
    /// 处理器信息。M1 只含摘要页要用的字段，M2 补全。
    pub struct CpuInfo: cpu_specs ("cpu") {
        /// 型号（系统给出的原始名）。识别不出型号时值只是原始标识，置信度为 `Unknown`（NFR-17）。
        pub model: FieldValue<String> =
            (Unit::None, Privilege::User, [Source::Cpuid, Source::Registry, Source::SmBios, Source::Wmi], [Confidence::Exact, Confidence::Unknown], false);
        /// 物理核心数。
        pub physical_cores: FieldValue<u32> =
            (Unit::None, Privilege::User, [Source::WindowsApi, Source::Cpuid, Source::SmBios], [Confidence::Exact], false);
        /// 逻辑处理器数。
        pub logical_processors: FieldValue<u32> =
            (Unit::None, Privilege::User, [Source::WindowsApi, Source::Cpuid], [Confidence::Exact], false);
        /// 实时封装功耗。②类字段：需要内核驱动，v0.2 评估（Q8-A）。
        pub package_power: FieldValue<f64> =
            (Unit::Watt, Privilege::AdminPlusRing0, [Source::Ring0], [Confidence::Exact], false);
    }
}
