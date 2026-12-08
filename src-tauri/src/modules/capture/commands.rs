//! 截屏模块 Tauri IPC 命令接口

use super::model::CaptureFinishedPayload;
use super::service::CaptureService;
use tauri::{AppHandle, Runtime, State};

/// 手动触发一次全局截屏（在阻塞线程池执行，绝不阻塞 Tokio 异步工作线程）
#[tauri::command]
pub async fn trigger_capture<R: Runtime>(
    app: AppHandle<R>,
    capture_service: State<'_, CaptureService>,
) -> Result<CaptureFinishedPayload, String> {
    let service = capture_service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || service.trigger_capture(&app))
        .await
        .map_err(|e| format!("截屏任务调度失败: {:?}", e))?
}

/// 获取相册历史截图列表（结合内存热记录与磁盘扫描持久化加载）
#[tauri::command]
pub async fn get_recent_captures(
    capture_service: State<'_, CaptureService>,
) -> Result<Vec<CaptureFinishedPayload>, String> {
    let service = capture_service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || service.get_gallery_captures())
        .await
        .map_err(|e| format!("扫描相册列表失败: {:?}", e))
}

/// 获取当前主显示器的实时物理色彩空间、HDR 状态与分辨率
#[tauri::command]
pub async fn get_display_info() -> Result<gameshot_capture::DisplayInfo, String> {
    tauri::async_runtime::spawn_blocking(gameshot_capture::probe_display_info)
        .await
        .map_err(|e| format!("探测显示器状态失败: {:?}", e))?
}
