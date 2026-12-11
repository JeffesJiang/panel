//! 暴露给前端的命令。前端只通过这几个入口拿到数据。

use std::sync::Arc;

use hal_core::provider::{HardwareProvider, ModuleId, ModuleSnapshot, Platform, ProviderError};
use serde::Serialize;
use tauri::State;

/// 应用状态：当前使用的硬件提供者。
pub struct AppState {
    pub provider: Arc<dyn HardwareProvider>,
}

/// 提供者的基本信息。前端据此标明数据来自真实硬件还是演示样例。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderInfo {
    pub name: &'static str,
    pub platform: Option<Platform>,
}

#[tauri::command]
pub fn provider_info(state: State<'_, AppState>) -> ProviderInfo {
    ProviderInfo {
        name: state.provider.name(),
        platform: state.provider.platform(),
    }
}

/// 扫描一个模块。
///
/// 采集是阻塞操作，所以放到专门的线程上执行，不占用处理窗口消息的线程。
#[tauri::command]
pub async fn get_module(
    state: State<'_, AppState>,
    module: ModuleId,
) -> Result<ModuleSnapshot, ProviderError> {
    let provider = Arc::clone(&state.provider);
    tauri::async_runtime::spawn_blocking(move || provider.scan(module))
        .await
        .map_err(|join_error| ProviderError {
            module,
            message: format!("采集线程异常结束：{join_error}"),
        })?
}
