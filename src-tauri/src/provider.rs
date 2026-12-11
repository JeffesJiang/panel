//! 选择使用哪个硬件提供者。

use std::sync::Arc;

use hal_core::provider::HardwareProvider;

/// 生产构建使用 Windows 提供者；开启 `mock-provider` 特性时改用 mock，便于在没有对应硬件的
/// 机器上开发界面。
pub fn create() -> Arc<dyn HardwareProvider> {
    #[cfg(feature = "mock-provider")]
    {
        Arc::new(hal_core::mock::MockProvider::healthy())
    }

    #[cfg(not(feature = "mock-provider"))]
    {
        Arc::new(hal_windows::WindowsProvider)
    }
}
