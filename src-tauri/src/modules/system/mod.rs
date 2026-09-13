//! 系统领域模块 (System Domain Plugin)

pub mod commands;
pub mod service;

use service::SystemService;
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Runtime};

/// 构造并初始化系统插件
pub fn init<R: Runtime>(service: SystemService) -> TauriPlugin<R> {
    Builder::new("system")
        .setup(|app, _api| {
            app.manage(service);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::open_capture_folder,
            commands::open_file_in_viewer,
            commands::open_game_bar_settings,
            commands::select_directory,
            commands::set_autostart,
            commands::get_autostart,
            commands::minimize_window,
            commands::close_window,
        ])
        .build()
}
