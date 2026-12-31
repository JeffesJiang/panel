//! 字段信封：HAL 交给前端的每一个值都包在 [`FieldValue`] 里。
//!
//! 契约见需求文档 §8.2：一个字段要么有值，要么带一个失败原因，二者必居其一。

use serde::{Deserialize, Serialize};

/// 数值的物理单位。DTO 内部一律使用基单位（字节、Hz、°C…），换算成展示单位由前端负责。
///
/// 例外是数值天然很小、系统也以「毫」为单位给出的量（电池容量、内存电压），它们用毫单位，
/// 免得为了几个小数引入浮点数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Unit {
    /// 非数值字段。
    None,
    Byte,
    Hertz,
    Celsius,
    Volt,
    Watt,
    /// 0–100。
    Percent,
    Second,
    /// 电池容量。
    MilliwattHour,
    /// 内存电压这类由固件以毫伏给出的电压。
    Millivolt,
    /// 每秒传输次数，用于内存速率这类按数据传输次数计的速率：5600 MT/s 即 5_600_000_000。
    TransferPerSecond,
}

/// 读取该字段所需的权限（需求文档 §8.3.1）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Privilege {
    /// 默认即可读取。
    User,
    /// ①类：提权即可读取。
    Admin,
    /// ②类：提权也不够，还需要内核驱动。
    AdminPlusRing0,
}

/// 数据来源（需求文档 §8.2.1）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    /// CPU 指令直接读取，只有 x86/x64 可用。
    Cpuid,
    /// 系统信息类 Win32 API 直读，例如 `GlobalMemoryStatusEx`、`GetLogicalProcessorInformationEx`。
    WindowsApi,
    /// Windows Management Instrumentation。
    Wmi,
    /// 注册表。
    Registry,
    /// 设备枚举与设备属性。
    SetupApi,
    /// 主板固件表（SMBIOS / DMI）。
    SmBios,
    /// 性能计数器。
    Pdh,
    /// DirectX 图形基础设施（显卡与显示器）。
    Dxgi,
    /// 无线局域网 API。
    Wlan,
    /// 电池 IOCTL。
    BatteryIoctl,
    /// 存储 IOCTL。
    StorageIoctl,
    /// GPU 厂商库（NVML / ADLX / IGCL）。
    VendorLib,
    /// 内核驱动（MSR / SMBus / PCI 配置空间）。
    Ring0,
    /// 内置静态规格库。
    StaticDb,
    /// 外部网络服务，仅在用户主动触发时使用。
    ExternalApi,
    /// Windows 事件日志。
    EventLog,
    /// 电源管理 API。
    PowerApi,
}

/// 值的可信程度（需求文档 §8.2.1）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Confidence {
    /// 直接读取，没有推算。
    Exact,
    /// 经数据库匹配或换算得到。
    Derived,
    /// 估算值，可能与真实值有偏差。
    Estimated,
    /// 未识别，值本身只是原始标识（例如 PCI `VID:PID`）。
    Unknown,
}

/// 字段读不到的原因（需求文档 §8.2.1）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FieldError {
    /// 读取失败或超时，重试可能成功。
    Unavailable,
    /// 需要管理员权限（①类字段）。
    PermissionDenied,
    /// 依赖尚不具备（②类字段：待 ring0 驱动）。重试和提权都没有用。
    NotImplemented,
    /// 平台或硬件不支持。
    NotSupported,
    /// 无法识别，或规格库未收录。
    Unknown,
}

/// 一个字段的契约：单位、权限、允许的来源与置信度（需求文档 §8.2.2）。
///
/// 契约与 DTO 的字段由 [`crate::hardware_struct!`] 一处定义，不会各写一份而走样。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldSpec {
    /// 稳定的字段标识，形如 `cpu.model`。前端用它查找翻译文案。
    pub id: &'static str,
    pub unit: Unit,
    pub privilege: Privilege,
    /// 序列号、地址、用户名等敏感字段，导出时默认脱敏（FR-12-5）。
    pub sensitive: bool,
    /// 允许出现的数据来源。
    pub sources: &'static [Source],
    /// 允许出现的置信度。
    pub confidences: &'static [Confidence],
}

impl FieldSpec {
    pub const fn new(
        id: &'static str,
        unit: Unit,
        privilege: Privilege,
        sources: &'static [Source],
        confidences: &'static [Confidence],
        sensitive: bool,
    ) -> Self {
        Self {
            id,
            unit,
            privilege,
            sensitive,
            sources,
            confidences,
        }
    }

    /// 直接读到的值。
    pub fn exact<T>(&self, value: T, source: Source) -> FieldValue<T> {
        self.with(value, source, Confidence::Exact)
    }

    /// 经数据库匹配或换算得到的值。
    pub fn derived<T>(&self, value: T, source: Source) -> FieldValue<T> {
        self.with(value, source, Confidence::Derived)
    }

    /// 估算值。
    pub fn estimated<T>(&self, value: T, source: Source) -> FieldValue<T> {
        self.with(value, source, Confidence::Estimated)
    }

    /// 未识别：值本身只是原始标识。
    pub fn raw<T>(&self, raw: T, source: Source) -> FieldValue<T> {
        self.with(raw, source, Confidence::Unknown)
    }

    /// 读不到。`source` 与 `confidence` 填的是「权限或驱动具备后可达到的期望值」。
    pub fn error<T>(
        &self,
        error: FieldError,
        source: Source,
        confidence: Confidence,
    ) -> FieldValue<T> {
        self.debug_check(source, confidence);
        match error {
            FieldError::PermissionDenied => debug_assert_eq!(
                self.privilege,
                Privilege::Admin,
                "{}: PermissionDenied 只用于①类字段",
                self.id
            ),
            FieldError::NotImplemented => debug_assert_eq!(
                self.privilege,
                Privilege::AdminPlusRing0,
                "{}: NotImplemented 只用于②类字段",
                self.id
            ),
            FieldError::Unavailable | FieldError::NotSupported | FieldError::Unknown => {}
        }
        FieldValue {
            value: None,
            unit: self.unit,
            source,
            confidence,
            error: Some(error),
            privilege: self.privilege,
            sensitive: self.sensitive,
        }
    }

    fn with<T>(&self, value: T, source: Source, confidence: Confidence) -> FieldValue<T> {
        self.debug_check(source, confidence);
        FieldValue {
            value: Some(value),
            unit: self.unit,
            source,
            confidence,
            error: None,
            privilege: self.privilege,
            sensitive: self.sensitive,
        }
    }

    /// 正式的检查在 [`crate::contract`]；这里只在调试构建里尽早暴露笔误。
    fn debug_check(&self, source: Source, confidence: Confidence) {
        debug_assert!(
            self.sources.contains(&source),
            "{}: 来源 {source:?} 不在契约里",
            self.id
        );
        debug_assert!(
            self.confidences.contains(&confidence),
            "{}: 置信度 {confidence:?} 不在契约里",
            self.id
        );
    }
}

/// 一个字段的值与它的元数据（需求文档 §8.2.1）。
///
/// `value` 为 `None` 表示该字段不可用，此时 `error` 必有值；`value` 有值时 `error` 为 `None`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldValue<T> {
    pub value: Option<T>,
    pub unit: Unit,
    pub source: Source,
    pub confidence: Confidence,
    pub error: Option<FieldError>,
    pub privilege: Privilege,
    pub sensitive: bool,
}

impl<T> FieldValue<T> {
    /// 去掉值之后的信封，供不关心 `T` 的代码统一处理。
    pub fn envelope(&self) -> Envelope {
        Envelope {
            has_value: self.value.is_some(),
            unit: self.unit,
            source: self.source,
            confidence: self.confidence,
            error: self.error,
            privilege: self.privilege,
            sensitive: self.sensitive,
        }
    }
}

/// [`FieldValue`] 中与值类型无关的部分。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Envelope {
    pub has_value: bool,
    pub unit: Unit,
    pub source: Source,
    pub confidence: Confidence,
    pub error: Option<FieldError>,
    pub privilege: Privilege,
    pub sensitive: bool,
}
