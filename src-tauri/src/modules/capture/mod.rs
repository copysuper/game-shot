//! 截屏领域模块 (Capture Domain Plugin)

pub mod commands;
pub mod model;
pub mod service;

use service::CaptureService;
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Runtime};

/// 构造并初始化截屏插件（仅托管状态，命令统一由 lib.rs 微内核挂载）
pub fn init<R: Runtime>(service: CaptureService) -> TauriPlugin<R> {
    Builder::new("capture")
        .setup(|app, _api| {
            app.manage(service);
            Ok(())
        })
        .build()
}
