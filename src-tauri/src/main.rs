// 发布构建下不弹出额外的控制台窗口，请勿移除。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    specpanel_lib::run()
}
