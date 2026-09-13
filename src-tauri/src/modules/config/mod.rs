//! 配置领域模块 (Config Domain Plugin)

pub mod commands;
pub mod model;
pub mod service;

use service::ConfigService;
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Runtime};

/// 构造并初始化配置插件
pub fn init<R: Runtime>(service: ConfigService) -> TauriPlugin<R> {
    Builder::new("config")
        .setup(|app, _api| {
            app.manage(service);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_config,
            commands::save_config,
            commands::reset_config,
        ])
        .build()
}
