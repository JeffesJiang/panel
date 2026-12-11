//! 硬件提供者 trait 与模块快照。

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::model::{CpuInfo, GpuAdapter, MemoryInfo, MotherboardInfo, OsInfo};

/// 可以单独扫描的模块。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModuleId {
    Os,
    Cpu,
    Memory,
    Gpu,
    Motherboard,
}

impl ModuleId {
    pub const ALL: &'static [ModuleId] = &[
        ModuleId::Os,
        ModuleId::Cpu,
        ModuleId::Memory,
        ModuleId::Gpu,
        ModuleId::Motherboard,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            ModuleId::Os => "os",
            ModuleId::Cpu => "cpu",
            ModuleId::Memory => "memory",
            ModuleId::Gpu => "gpu",
            ModuleId::Motherboard => "motherboard",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|module| module.as_str() == value)
    }
}

impl fmt::Display for ModuleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// 一个模块的扫描结果。序列化成 `{"module": "cpu", "data": {...}}`。
///
/// 一台机器可能有多份的硬件（显卡）用列表：`{"module": "gpu", "data": [{...}, {...}]}`。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "module", content = "data", rename_all = "camelCase")]
pub enum ModuleData {
    Os(OsInfo),
    Cpu(CpuInfo),
    Memory(MemoryInfo),
    Gpu(Vec<GpuAdapter>),
    Motherboard(MotherboardInfo),
}

impl ModuleData {
    pub fn id(&self) -> ModuleId {
        match self {
            ModuleData::Os(_) => ModuleId::Os,
            ModuleData::Cpu(_) => ModuleId::Cpu,
            ModuleData::Memory(_) => ModuleId::Memory,
            ModuleData::Gpu(_) => ModuleId::Gpu,
            ModuleData::Motherboard(_) => ModuleId::Motherboard,
        }
    }
}

/// 一个模块某次扫描的结果。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleSnapshot {
    /// 采集时间，Unix 毫秒。
    pub scanned_at: u64,
    #[serde(flatten)]
    pub data: ModuleData,
}

impl ModuleSnapshot {
    pub fn now(data: ModuleData) -> Self {
        Self {
            scanned_at: now_unix_ms(),
            data,
        }
    }

    pub fn id(&self) -> ModuleId {
        self.data.id()
    }
}

/// 当前时间，Unix 毫秒。
pub fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}

/// 提供者运行的平台。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Platform {
    WindowsX64,
}

impl Platform {
    /// 当前编译目标对应的平台；尚不支持的平台返回 `None`。
    pub fn current() -> Option<Platform> {
        #[cfg(all(windows, target_arch = "x86_64"))]
        {
            Some(Platform::WindowsX64)
        }
        #[cfg(not(all(windows, target_arch = "x86_64")))]
        {
            None
        }
    }
}

/// 提供者级失败：整个模块都拿不到（例如 WMI 服务不可用）。
///
/// 单个字段读不到不算提供者级失败，走 [`crate::field::FieldValue`] 的降级状态（NFR-16）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderError {
    pub module: ModuleId,
    pub message: String,
}

impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "模块 {} 扫描失败：{}", self.module, self.message)
    }
}

/// 硬件信息的来源。每个平台提供一个实现，前端只认识 [`ModuleSnapshot`]。
pub trait HardwareProvider: Send + Sync {
    /// 提供者名称，例如 `mock`、`windows`。
    fn name(&self) -> &'static str;

    fn platform(&self) -> Option<Platform>;

    /// 扫描一个模块。只有整个模块都拿不到时才返回 `Err`。
    fn scan(&self, module: ModuleId) -> Result<ModuleSnapshot, ProviderError>;
}
