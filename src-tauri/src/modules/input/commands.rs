//! 输入模块 Tauri IPC 命令接口

use super::service::{DeviceStatusPayload, InputService};
use gameshot_input::model::TriggerKey;
use tauri::{AppHandle, Runtime, State};

/// 开启按键录制模式 (等待用户按下键盘或手柄键)
#[tauri::command]
pub async fn start_recording_shortcut(
    input_service: State<'_, InputService>,
) -> Result<(), String> {
    input_service.start_recording();
    Ok(())
}

/// 取消按键录制模式
#[tauri::command]
pub async fn cancel_recording_shortcut(
    input_service: State<'_, InputService>,
) -> Result<(), String> {
    input_service.cancel_recording();
    Ok(())
}

/// 设置并保存快捷键
#[tauri::command]
pub async fn set_shortcut<R: Runtime>(
    app: AppHandle<R>,
    input_service: State<'_, InputService>,
    shortcut: TriggerKey,
) -> Result<(), String> {
    input_service.set_shortcut(&app, shortcut)
}

/// 获取当前设置的截图快捷键
#[tauri::command]
pub async fn get_current_shortcut(
    input_service: State<'_, InputService>,
) -> Result<TriggerKey, String> {
    Ok(input_service.get_current_shortcut())
}

/// 查询当前是否处于按键录制状态
#[tauri::command]
pub async fn is_recording(input_service: State<'_, InputService>) -> Result<bool, String> {
    Ok(input_service.is_recording())
}

/// 获取当前手柄输入设备实时连接状态
#[tauri::command]
pub async fn get_device_status(
    input_service: State<'_, InputService>,
) -> Result<DeviceStatusPayload, String> {
    Ok(input_service.get_device_status())
}
