//! 系统模块 Tauri IPC 命令接口

use super::service::SystemService;
use crate::modules::config::service::ConfigService;
use tauri::State;

/// 打开截图保存主文件夹
#[tauri::command]
pub async fn open_capture_folder(
    system_service: State<'_, SystemService>,
    config_service: State<'_, ConfigService>,
) -> Result<(), String> {
    let save_dir = config_service.get_config().save_directory;
    system_service.open_folder(&save_dir)
}

/// 打开系统运行日志所在文件夹
#[tauri::command]
pub async fn open_log_folder(
    system_service: State<'_, SystemService>,
) -> Result<(), String> {
    system_service.open_log_folder()
}

/// 打开指定的文件
#[tauri::command]
pub async fn open_file_in_viewer(
    system_service: State<'_, SystemService>,
    file_path: String,
) -> Result<(), String> {
    system_service.open_file(&file_path)
}

/// 唤起 Windows 游戏 DVR 捕获设置
#[tauri::command]
pub async fn open_game_bar_settings(
    system_service: State<'_, SystemService>,
) -> Result<(), String> {
    system_service.open_game_bar_settings()
}

/// 弹出系统原生文件夹选择弹窗
#[tauri::command]
pub async fn select_directory(
    system_service: State<'_, SystemService>,
) -> Result<Option<String>, String> {
    system_service.select_directory()
}

/// 设置开机自启动
#[tauri::command]
pub async fn set_autostart(
    system_service: State<'_, SystemService>,
    enable: bool,
) -> Result<(), String> {
    system_service.set_autostart(enable)
}

/// 获取开机自启动状态
#[tauri::command]
pub async fn get_autostart(
    system_service: State<'_, SystemService>,
) -> Result<bool, String> {
    Ok(system_service.get_autostart())
}

/// 最小化当前窗口并修剪后台工作集物理内存
#[tauri::command]
pub async fn minimize_window<R: tauri::Runtime>(
    system_service: State<'_, SystemService>,
    window: tauri::Window<R>,
) -> Result<(), String> {
    window.minimize().map_err(|e| e.to_string())?;
    system_service.trim_memory_working_set_async();
    Ok(())
}

/// 关闭当前主窗口 (若配置托盘常驻则由生命周期钩子拦截隐藏)
#[tauri::command]
pub async fn close_window<R: tauri::Runtime>(window: tauri::Window<R>) -> Result<(), String> {
    window.close().map_err(|e| e.to_string())
}

/// 获取 Windows Game DVR / AppCaptureEnabled 状态
#[tauri::command]
pub async fn get_game_dvr_status(
    system_service: State<'_, SystemService>,
) -> Result<bool, String> {
    system_service.get_game_dvr_status()
}

/// 设置 Windows Game DVR / AppCaptureEnabled 状态
#[tauri::command]
pub async fn set_game_dvr_enabled(
    system_service: State<'_, SystemService>,
    enable: bool,
) -> Result<(), String> {
    system_service.set_game_dvr_enabled(enable)
}

/// 重启计算机
#[tauri::command]
pub async fn restart_computer(
    system_service: State<'_, SystemService>,
) -> Result<(), String> {
    system_service.restart_computer()
}

