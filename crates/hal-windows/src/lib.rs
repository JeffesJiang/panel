//! SpecPanel 硬件抽象层的 Windows 实现。
//!
//! 这个 crate 只负责**采集**：调用系统 API，把结果按契约装配成 DTO。解析与契约检查都在
//! `hal-core`，这样不依赖真机也能测试（NFR-24）。
//!
//! 工作区已对全部代码 `deny(unsafe_code)`。这里确实需要 unsafe 的系统调用都收在只做一件事的
//! 小函数里，逐个函数 `#[allow(unsafe_code)]`，并在每个 unsafe 块前写明 `SAFETY` 理由（NFR-22）。

#[cfg(not(windows))]
compile_error!("hal-windows 只支持 Windows");

#[cfg(windows)]
mod native;

#[cfg(windows)]
pub use native::diagnostics;

#[cfg(windows)]
pub use native::provider::WindowsProvider;
