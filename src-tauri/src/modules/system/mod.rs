//! 系统领域模块 (System Domain Plugin)

pub mod commands;
pub mod service;

use service::SystemService;
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Runtime};

/// 构造并初始化系统插件（仅托管状态，命令统一由 lib.rs 微内核挂载）
pub fn init<R: Runtime>(service: SystemService) -> TauriPlugin<R> {
    Builder::new("system")
        .setup(|app, _api| {
            app.manage(service);
            Ok(())
        })
        .build()
}
