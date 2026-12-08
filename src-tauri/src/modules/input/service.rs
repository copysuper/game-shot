//! 输入与快捷键管理服务 (手柄与键盘统一抽象)

use crate::modules::capture::service::CaptureService;
use crate::modules::config::model::AppConfig;
use crate::modules::config::service::{ConfigService, CONFIG_CHANGED_EVENT};
use crossbeam_channel::unbounded;
use gameshot_input::model::{InputEvent, TriggerKey};
use gameshot_input::sniffer::InputSniffer;
use serde::Serialize;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Listener, Runtime};
use tracing::{error, info};

pub const SHORTCUT_RECORDED_EVENT: &str = "game-shot://shortcut-recorded";
pub const RECORDING_CANCELLED_EVENT: &str = "game-shot://recording-cancelled";
pub const DEVICE_STATUS_CHANGED_EVENT: &str = "game-shot://device-status-changed";

/// 手柄连接状态载体
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DeviceStatusPayload {
    pub connected: bool,
    pub device_name: String,
}

/// 输入事件响应服务
#[derive(Clone)]
pub struct InputService {
    sniffer: Arc<Mutex<Option<InputSniffer>>>,
    config_service: ConfigService,
}

impl InputService {
    /// 实例化并启动底层全局按键嗅探线程与事件分发循环
    pub fn new<R: Runtime>(
        app_handle: AppHandle<R>,
        config_service: ConfigService,
        capture_service: CaptureService,
    ) -> Self {
        let initial_trigger = config_service.get_config().shortcut;
        let (sender, receiver) = unbounded::<InputEvent>();

        let sniffer = Arc::new(Mutex::new(Some(InputSniffer::start(initial_trigger, sender))));
        let sniffer_for_dispatch = sniffer.clone();
        let sniffer_for_cfg = sniffer.clone();

        let cfg_clone = config_service.clone();
        let app_clone = app_handle.clone();

        // 订阅配置变更事件，通过事件总线保持 sniffer 热键与 reset_config / save_config 自动同步
        app_handle.listen(CONFIG_CHANGED_EVENT, move |event| {
            if let Ok(new_cfg) = serde_json::from_str::<AppConfig>(event.payload()) {
                if let Some(s) = sniffer_for_cfg
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .as_ref()
                {
                    s.set_target_trigger(new_cfg.shortcut);
                }
            }
        });

        // 启动后台事件监听调度线程
        std::thread::Builder::new()
            .name("gameshot-input-dispatcher".to_string())
            .spawn(move || {
                while let Ok(event) = receiver.recv() {
                    match event {
                        InputEvent::TriggerFired(key) => {
                            info!("🚀 [InputService] 监听到目标按键触发: {:?}", key);
                            let app_capture = app_clone.clone();
                            let cap_srv = capture_service.clone();
                            tauri::async_runtime::spawn_blocking(move || {
                                if let Err(err) = cap_srv.trigger_capture(&app_capture) {
                                    error!("❌ [InputService] 触发截图失败: {:?}", err);
                                }
                            });
                        }
                        InputEvent::KeyRecorded(new_key) => {
                            info!("🎯 [InputService] 录制到新快捷键: {:?}", new_key);
                            if let Some(s) = sniffer_for_dispatch
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .as_ref()
                            {
                                s.set_target_trigger(new_key.clone());
                            }
                            let mut cfg = cfg_clone.get_config();
                            cfg.shortcut = new_key.clone();
                            let _ = cfg_clone.update_config(&app_clone, cfg);
                            let _ = app_clone.emit(SHORTCUT_RECORDED_EVENT, &new_key);
                        }
                        InputEvent::RecordingCancelled => {
                            info!("⚪ [InputService] 快捷键录制已取消");
                            if let Some(s) = sniffer_for_dispatch
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .as_ref()
                            {
                                s.cancel_recording();
                            }
                            let _ = app_clone.emit(RECORDING_CANCELLED_EVENT, ());
                        }
                        InputEvent::DeviceStatusChanged {
                            connected,
                            device_name,
                        } => {
                            info!(
                                "🔌 [InputService] 设备状态变动: 设备={}, 已连接={}",
                                device_name, connected
                            );
                            let _ = app_clone.emit(
                                DEVICE_STATUS_CHANGED_EVENT,
                                DeviceStatusPayload {
                                    connected,
                                    device_name,
                                },
                            );
                        }
                        InputEvent::DisplayChanged => {
                            info!("🖥️ [InputService] 收到系统显示模式变更事件，广播通知前端...");
                            let _ = app_clone.emit("game-shot://display-changed", ());
                        }
                    }
                }
            })
            .expect("未能创建 gameshot-input-dispatcher 线程");

        Self {
            sniffer,
            config_service,
        }
    }

    /// 开启按键录制模式
    pub fn start_recording(&self) {
        if let Some(sniffer) = self
            .sniffer
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            sniffer.start_recording();
        }
    }

    /// 取消按键录制模式
    pub fn cancel_recording(&self) {
        if let Some(sniffer) = self
            .sniffer
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            sniffer.cancel_recording();
        }
    }

    /// 查询当前是否处于录制模式
    pub fn is_recording(&self) -> bool {
        self.sniffer
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|s| s.is_recording())
            .unwrap_or(false)
    }

    /// 设置并热更新目标快捷键
    pub fn set_shortcut<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        new_trigger: TriggerKey,
    ) -> Result<(), String> {
        if let Some(sniffer) = self
            .sniffer
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            sniffer.set_target_trigger(new_trigger.clone());
        }
        let mut cfg = self.config_service.get_config();
        cfg.shortcut = new_trigger;
        self.config_service.update_config(app, cfg)?;
        Ok(())
    }

    /// 获取当前目标快捷键
    pub fn get_current_shortcut(&self) -> TriggerKey {
        self.config_service.get_config().shortcut
    }

    /// 获取当前手柄设备连接状态
    pub fn get_device_status(&self) -> DeviceStatusPayload {
        let (connected, device_name) = self
            .sniffer
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|s| s.get_device_status())
            .unwrap_or((false, "未连接手柄".to_string()));
        DeviceStatusPayload {
            connected,
            device_name,
        }
    }
}
