//! 截屏模块 Tauri IPC 命令接口

use super::model::CaptureFinishedPayload;
use super::service::CaptureService;
use tauri::{AppHandle, Runtime, State};

/// 手动触发一次全局截屏
#[tauri::command]
pub async fn trigger_capture<R: Runtime>(
    app: AppHandle<R>,
    capture_service: State<'_, CaptureService>,
) -> Result<CaptureFinishedPayload, String> {
    capture_service.trigger_capture(&app)
}

/// 获取最近的历史截图记录
#[tauri::command]
pub async fn get_recent_captures(
    capture_service: State<'_, CaptureService>,
) -> Result<Vec<CaptureFinishedPayload>, String> {
    Ok(capture_service.get_recent_captures())
}

/// 获取当前主显示器的实时物理色彩空间、HDR 状态与分辨率
#[tauri::command]
pub async fn get_display_info() -> Result<gameshot_capture::DisplayInfo, String> {
    gameshot_capture::probe_display_info()
}
