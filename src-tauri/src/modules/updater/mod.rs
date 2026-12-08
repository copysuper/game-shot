//! 自动更新领域模块 (Updater Domain Plugin)

pub mod commands;
pub mod model;
pub mod service;

use service::UpdaterService;
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Runtime};

/// 构造并初始化自动更新领域插件（仅托管状态，命令统一由 lib.rs 微内核挂载）
pub fn init<R: Runtime>(service: UpdaterService) -> TauriPlugin<R> {
    Builder::new("gameshot-updater")
        .setup(|app, _api| {
            app.manage(service);
            Ok(())
        })
        .build()
}
