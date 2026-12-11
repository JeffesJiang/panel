//! 内存（FR-04）。

use crate::field::FieldValue;
use crate::hardware_struct;

hardware_struct! {
    /// 内存信息。M1 只含摘要页要用的字段，M2 补全。
    pub struct MemoryInfo: memory_specs ("memory") {
        /// 物理内存总量。
        pub total_physical: FieldValue<u64> =
            (Unit::Byte, Privilege::User, [Source::WindowsApi], [Confidence::Exact], false);
        /// 当前可用的物理内存。
        pub available_physical: FieldValue<u64> =
            (Unit::Byte, Privilege::User, [Source::WindowsApi], [Confidence::Exact], false);
        /// 时序，依次为 CL、tRCD、tRP、tRAS。②类字段：需要内核驱动，v0.2 评估（Q8-A）。
        pub timing: FieldValue<Vec<u16>> =
            (Unit::None, Privilege::AdminPlusRing0, [Source::Ring0], [Confidence::Derived], false);
    }
}
