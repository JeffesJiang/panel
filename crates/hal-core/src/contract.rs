//! 字段契约检查（NFR-24）。
//!
//! 每个字段的单位、权限、来源与置信度都登记在 [`FieldSpec`] 里；这里核对 DTO 的实际值是否
//! 符合契约，并统计覆盖率。任何平台的 provider 都跑同一套检查。

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::field::{Envelope, FieldError, FieldSpec, FieldValue, Privilege};
use crate::provider::ModuleSnapshot;

/// 一个 DTO 的字段清单，由 [`crate::hardware_struct!`] 自动实现。
pub trait ContractFields {
    /// 模块名，同时是字段 id 的前缀。
    const MODULE: &'static str;
    /// 全部字段契约，按声明顺序。
    const SPECS: &'static [&'static FieldSpec];
    /// 运行时的字段信封，顺序与 [`Self::SPECS`] 一致。
    fn envelopes(&self) -> Vec<Envelope>;
    /// 可写的字段句柄，顺序与 [`Self::SPECS`] 一致。测试用它逐字段构造违规值。
    fn fields_mut(&mut self) -> Vec<&mut dyn ErasedField>;
}

/// 与值类型无关的字段句柄。
pub trait ErasedField {
    fn envelope(&self) -> Envelope;
    /// 用 `envelope` 的元数据覆盖本字段（`has_value` 取决于值本身，不会被改动）。
    fn overwrite_with(&mut self, envelope: &Envelope);
}

impl<T> ErasedField for FieldValue<T> {
    fn envelope(&self) -> Envelope {
        FieldValue::envelope(self)
    }

    fn overwrite_with(&mut self, envelope: &Envelope) {
        self.unit = envelope.unit;
        self.source = envelope.source;
        self.confidence = envelope.confidence;
        self.error = envelope.error;
        self.privilege = envelope.privilege;
        self.sensitive = envelope.sensitive;
    }
}

/// 一处不符合契约的地方。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// 违规字段的 id。
    pub field: &'static str,
    pub reason: String,
}

/// 检查契约本身是否自洽：id 带模块前缀且不重复，来源与置信度不为空。
pub fn check_specs(module: &str, specs: &[&FieldSpec]) -> Vec<Violation> {
    let prefix = format!("{module}.");
    let mut seen = BTreeSet::new();
    let mut violations = Vec::new();
    for spec in specs {
        if !spec.id.starts_with(&prefix) {
            violations.push(violation(spec.id, format!("id 应以 {prefix} 开头")));
        }
        if !seen.insert(spec.id) {
            violations.push(violation(spec.id, "id 重复"));
        }
        if spec.sources.is_empty() {
            violations.push(violation(spec.id, "没有登记任何来源"));
        }
        if spec.confidences.is_empty() {
            violations.push(violation(spec.id, "没有登记任何置信度"));
        }
    }
    violations
}

/// 检查一个字段的实际值是否符合它的契约。
pub fn check_envelope(spec: &FieldSpec, envelope: &Envelope) -> Vec<Violation> {
    let mut violations = Vec::new();

    if envelope.has_value == envelope.error.is_some() {
        violations.push(violation(spec.id, "值与失败原因必须恰有其一"));
    }
    if envelope.unit != spec.unit {
        violations.push(violation(
            spec.id,
            format!("单位应为 {:?}，实际 {:?}", spec.unit, envelope.unit),
        ));
    }
    if envelope.privilege != spec.privilege {
        violations.push(violation(
            spec.id,
            format!(
                "权限应为 {:?}，实际 {:?}",
                spec.privilege, envelope.privilege
            ),
        ));
    }
    if envelope.sensitive != spec.sensitive {
        violations.push(violation(
            spec.id,
            format!(
                "sensitive 应为 {}，实际 {}",
                spec.sensitive, envelope.sensitive
            ),
        ));
    }

    match envelope.error {
        None => {
            check_source_and_confidence(spec, envelope, &mut violations);
        }
        Some(FieldError::PermissionDenied) if spec.privilege != Privilege::Admin => {
            violations.push(violation(spec.id, "PermissionDenied 只用于①类字段"));
        }
        Some(FieldError::NotImplemented) if spec.privilege != Privilege::AdminPlusRing0 => {
            violations.push(violation(spec.id, "NotImplemented 只用于②类字段"));
        }
        // 平台或硬件不支持时，来源与置信度没有意义，不作要求。
        Some(FieldError::NotSupported) => {}
        Some(_) => {
            check_source_and_confidence(spec, envelope, &mut violations);
        }
    }

    violations
}

fn check_source_and_confidence(
    spec: &FieldSpec,
    envelope: &Envelope,
    violations: &mut Vec<Violation>,
) {
    if !spec.sources.contains(&envelope.source) {
        violations.push(violation(
            spec.id,
            format!("来源 {:?} 不在契约里", envelope.source),
        ));
    }
    if !spec.confidences.contains(&envelope.confidence) {
        violations.push(violation(
            spec.id,
            format!("置信度 {:?} 不在契约里", envelope.confidence),
        ));
    }
}

/// 检查一个 DTO 的全部字段。
pub fn check<T: ContractFields + ?Sized>(dto: &T) -> Vec<Violation> {
    let mut violations = check_specs(T::MODULE, T::SPECS);
    let envelopes = dto.envelopes();
    if envelopes.len() != T::SPECS.len() {
        violations.push(violation(
            T::MODULE,
            format!(
                "字段数量 {} 与契约 {} 不一致",
                envelopes.len(),
                T::SPECS.len()
            ),
        ));
        return violations;
    }
    for (spec, envelope) in T::SPECS.iter().zip(&envelopes) {
        violations.extend(check_envelope(spec, envelope));
    }
    violations
}

/// 检查一次扫描结果里的全部字段。列表型模块（显卡）逐项检查；
/// 值是「子 DTO 列表」的字段（内存的插槽、内存条）里，每一项也逐项检查。
pub fn check_snapshot(snapshot: &ModuleSnapshot) -> Vec<Violation> {
    use crate::provider::ModuleData;
    match &snapshot.data {
        ModuleData::Os(os) => check(os),
        ModuleData::Cpu(cpu) => check(cpu),
        ModuleData::Memory(memory) => {
            let mut violations = check(memory);
            for slot in memory.slots.value.iter().flatten() {
                violations.extend(check(slot));
            }
            for module in memory.modules.value.iter().flatten() {
                violations.extend(check(module));
            }
            violations
        }
        ModuleData::Gpu(adapters) => adapters.iter().flat_map(check).collect(),
        ModuleData::Motherboard(board) => check(board),
    }
}

/// 统计一次扫描结果里全部字段的读取情况。列表型模块（显卡）把各项加在一起。
pub fn snapshot_counts(snapshot: &ModuleSnapshot) -> FieldCounts {
    use crate::provider::ModuleData;
    let mut total = FieldCounts::default();
    match &snapshot.data {
        ModuleData::Os(os) => total += counts(os),
        ModuleData::Cpu(cpu) => total += counts(cpu),
        ModuleData::Memory(memory) => {
            total += counts(memory);
            for slot in memory.slots.value.iter().flatten() {
                total += counts(slot);
            }
            for module in memory.modules.value.iter().flatten() {
                total += counts(module);
            }
        }
        ModuleData::Motherboard(board) => total += counts(board),
        ModuleData::Gpu(adapters) => {
            for adapter in adapters {
                total += counts(adapter);
            }
        }
    }
    total
}

impl core::ops::AddAssign for FieldCounts {
    fn add_assign(&mut self, rhs: Self) {
        self.total += rhs.total;
        self.with_value += rhs.with_value;
        self.unavailable += rhs.unavailable;
        self.permission_denied += rhs.permission_denied;
        self.not_implemented += rhs.not_implemented;
        self.not_supported += rhs.not_supported;
        self.unknown += rhs.unknown;
    }
}

impl FieldCounts {
    /// 去掉「按设计降级」的字段（②类的 `NotImplemented`）之后，读取失败的字段数。
    pub fn unexpected_degraded(&self) -> usize {
        self.unavailable + self.permission_denied + self.not_supported + self.unknown
    }
}

/// 一组字段的读取情况统计。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldCounts {
    pub total: usize,
    /// 成功读到值的字段数。
    pub with_value: usize,
    pub unavailable: usize,
    pub permission_denied: usize,
    pub not_implemented: usize,
    pub not_supported: usize,
    pub unknown: usize,
}

impl FieldCounts {
    pub fn add(&mut self, envelope: &Envelope) {
        self.total += 1;
        match envelope.error {
            None => self.with_value += 1,
            Some(FieldError::Unavailable) => self.unavailable += 1,
            Some(FieldError::PermissionDenied) => self.permission_denied += 1,
            Some(FieldError::NotImplemented) => self.not_implemented += 1,
            Some(FieldError::NotSupported) => self.not_supported += 1,
            Some(FieldError::Unknown) => self.unknown += 1,
        }
    }

    /// 读到值的字段占全部字段的比例；没有字段时为 0。
    pub fn coverage(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.with_value as f64 / self.total as f64
        }
    }
}

/// 统计一个 DTO 的字段读取情况。
pub fn counts<T: ContractFields + ?Sized>(dto: &T) -> FieldCounts {
    let mut counts = FieldCounts::default();
    for envelope in dto.envelopes() {
        counts.add(&envelope);
    }
    counts
}

fn violation(field: &'static str, reason: impl Into<String>) -> Violation {
    Violation {
        field,
        reason: reason.into(),
    }
}

/// 定义一个 DTO，并在同一处登记它每个字段的契约。
///
/// 每个字段都必须是 [`FieldValue`]，后面括号里依次是：单位、权限、允许的来源、允许的置信度、
/// 是否敏感。宏会生成结构体、名为 `$specs` 的契约模块，以及 [`ContractFields`] 实现。
///
/// ```ignore
/// hardware_struct! {
///     /// 处理器。
///     pub struct CpuInfo: cpu_specs ("cpu") {
///         /// 型号。
///         pub model: FieldValue<String> =
///             (Unit::None, Privilege::User, [Source::Cpuid], [Confidence::Exact], false);
///     }
/// }
/// ```
#[macro_export]
macro_rules! hardware_struct {
    (
        $(#[$meta:meta])*
        pub struct $name:ident : $specs:ident ( $module:literal ) {
            $(
                $(#[doc = $doc:expr])*
                pub $field:ident : FieldValue<$inner:ty> = (
                    $unit:expr, $privilege:expr,
                    [$($source:path),*], [$($confidence:path),*],
                    $sensitive:expr
                );
            )*
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq, ::serde::Deserialize, ::serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        pub struct $name {
            $(
                $(#[doc = $doc])*
                pub $field: FieldValue<$inner>,
            )*
        }

        /// [`super::$name`] 的字段契约，字段名与结构体一一对应。
        #[allow(non_upper_case_globals)]
        pub mod $specs {
            // 契约参数是在调用处写下的，展开后落在这个子模块里，所以要在这里导入它们用到的类型。
            use $crate::field::{Confidence, FieldSpec, Privilege, Source, Unit};

            $(
                pub const $field: FieldSpec = FieldSpec::new(
                    concat!($module, ".", stringify!($field)),
                    $unit,
                    $privilege,
                    &[$($source),*],
                    &[$($confidence),*],
                    $sensitive,
                );
            )*
        }

        impl $crate::contract::ContractFields for $name {
            const MODULE: &'static str = $module;
            const SPECS: &'static [&'static $crate::field::FieldSpec] = &[
                $( &$specs::$field, )*
            ];

            fn envelopes(&self) -> Vec<$crate::field::Envelope> {
                vec![ $( self.$field.envelope(), )* ]
            }

            fn fields_mut(&mut self) -> Vec<&mut dyn $crate::contract::ErasedField> {
                vec![ $( &mut self.$field, )* ]
            }
        }
    };
}
