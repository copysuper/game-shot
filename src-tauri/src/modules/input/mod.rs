//! 输入领域模块 (Input Domain Plugin)

pub mod commands;
pub mod service;

use crate::modules::capture::service::CaptureService;
use crate::modules::config::service::ConfigService;
use service::InputService;
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Runtime};

/// 构造并初始化输入插件
pub fn init<R: Runtime>(config: ConfigService, capture: CaptureService) -> TauriPlugin<R> {
    Builder::new("input")
        .setup(move |app, _api| {
            let service = InputService::new(app.clone(), config, capture);
            app.manage(service);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::start_recording_shortcut,
            commands::cancel_recording_shortcut,
            commands::set_shortcut,
            commands::get_current_shortcut,
            commands::is_recording,
        ])
        .build()
}
