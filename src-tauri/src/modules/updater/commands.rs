//! 自动更新模块 Tauri IPC 命令接口

use super::model::{UpdateCheckResult, UpdaterRuntimeInfo};
use super::service::UpdaterService;
use crate::modules::config::model::UpdateChannel;
use crate::modules::config::service::ConfigService;
use tauri::{AppHandle, Runtime, State};

/// 获取更新器运行时信息（当前版本、安装形态、公钥状态）
#[tauri::command]
pub async fn get_updater_runtime_info<R: Runtime>(
    app: AppHandle<R>,
    updater_service: State<'_, UpdaterService>,
) -> Result<UpdaterRuntimeInfo, String> {
    Ok(updater_service.get_runtime_info(&app))
}

/// 检查 GitHub Releases 是否存在可用更新
#[tauri::command]
pub async fn check_update<R: Runtime>(
    app: AppHandle<R>,
    updater_service: State<'_, UpdaterService>,
    config_service: State<'_, ConfigService>,
    channel: Option<UpdateChannel>,
) -> Result<UpdateCheckResult, String> {
    let target_channel = channel.unwrap_or_else(|| config_service.get_config().update_channel);
    updater_service.check_update(&app, target_channel).await
}

/// 下载并安装缓存的更新包（Windows 下将以 passive 模式覆盖并自动重启）
#[tauri::command]
pub async fn download_and_install_update<R: Runtime>(
    app: AppHandle<R>,
    updater_service: State<'_, UpdaterService>,
) -> Result<(), String> {
    updater_service.download_and_install(&app).await
}

/// 使用系统浏览器打开官方 GitHub Release 页面
#[tauri::command]
pub async fn open_release_page<R: Runtime>(
    app: AppHandle<R>,
    updater_service: State<'_, UpdaterService>,
    url: Option<String>,
) -> Result<(), String> {
    updater_service.open_release_page(&app, url)
}
