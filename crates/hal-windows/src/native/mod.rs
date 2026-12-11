//! Windows 采集实现的内部模块。只有 [`super::WindowsProvider`] 是公开的。

pub(crate) mod cpu;
pub mod diagnostics;
pub(crate) mod error;
pub(crate) mod gpu;
pub mod provider;
pub(crate) mod registry;
pub(crate) mod smbios;
pub(crate) mod sys;
pub(crate) mod text;
