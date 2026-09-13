//! 配置模块 Tauri IPC 命令接口

use super::model::AppConfig;
use super::service::ConfigService;
use tauri::{AppHandle, Runtime, State};

/// 获取当前所有应用配置
#[tauri::command]
pub async fn get_config(
    config_service: State<'_, ConfigService>,
) -> Result<AppConfig, String> {
    Ok(config_service.get_config())
}

/// 保存并热应用新的应用配置
#[tauri::command]
pub async fn save_config<R: Runtime>(
    app: AppHandle<R>,
    config_service: State<'_, ConfigService>,
    new_config: AppConfig,
) -> Result<(), String> {
    config_service.update_config(&app, new_config)
}

/// 恢复系统默认配置
#[tauri::command]
pub async fn reset_config<R: Runtime>(
    app: AppHandle<R>,
    config_service: State<'_, ConfigService>,
) -> Result<AppConfig, String> {
    config_service.reset_config(&app)
}
