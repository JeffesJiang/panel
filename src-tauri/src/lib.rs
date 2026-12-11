// 非生成代码一律禁止 unsafe（NFR-22）。确实需要 unsafe 的系统调用都在 `hal-windows` 里逐处审查。

mod commands;
mod provider;

use tauri::Manager;

pub fn run() {
    let provider = provider::create();

    tauri::Builder::default()
        // 单实例（FR-14-3）：重复启动时唤起已有窗口。官方要求这个插件最先注册。
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .manage(commands::AppState { provider })
        .invoke_handler(tauri::generate_handler![
            commands::get_module,
            commands::provider_info
        ])
        .run(tauri::generate_context!())
        .expect("SpecPanel 启动失败");
}
