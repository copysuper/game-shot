//! 手柄与键盘底层全局嗅探服务协调器

use crate::context::GlobalContext;
use crate::gamepad::run_gilrs_loop;
use crate::model::{InputEvent, TriggerKey};
use crate::win32_window::{run_win32_message_loop, SafeHwnd, WM_UPDATE_HOTKEY};
use crossbeam_channel::Sender;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use tracing::info;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};

/// 手柄与键盘底层全局嗅探器
pub struct InputSniffer {
    target_trigger: Arc<RwLock<TriggerKey>>,
    is_recording: Arc<AtomicBool>,
    worker_handle: Option<std::thread::JoinHandle<()>>,
    gilrs_handle: Option<std::thread::JoinHandle<()>>,
    worker_hwnd: Arc<Mutex<Option<SafeHwnd>>>,
    is_running: Arc<AtomicBool>,
}

impl InputSniffer {
    /// 启动输入嗅探后台服务线程 (Win32 RawInput/键盘钩子 + Gilrs 手柄多按键联动)
    ///
    /// # 参数
    /// * `initial_trigger` - 初始需要监听的截图快捷键
    /// * `event_sender` - 用于向外部（如 Tauri 业务层）发送事件的通道
    pub fn start(initial_trigger: TriggerKey, event_sender: Sender<InputEvent>) -> Self {
        let target_trigger = Arc::new(RwLock::new(initial_trigger));
        let is_recording = Arc::new(AtomicBool::new(false));
        let is_running = Arc::new(AtomicBool::new(true));
        let worker_hwnd = Arc::new(Mutex::new(None));

        let ctx = Arc::new(GlobalContext::new(
            target_trigger.clone(),
            is_recording.clone(),
            event_sender,
        ));

        // 1. Win32 消息循环线程 (RawInput + Keyboard Hook + RegisterHotKey)
        let is_running_wnd = is_running.clone();
        let worker_hwnd_clone = worker_hwnd.clone();
        let ctx_wnd = ctx.clone();

        let handle = std::thread::Builder::new()
            .name("gameshot-input-worker".to_string())
            .spawn(move || {
                info!("🎮 [InputSniffer] 启动底层 Win32 输入监听线程...");
                unsafe {
                    run_win32_message_loop(is_running_wnd, worker_hwnd_clone, ctx_wnd);
                }
                info!("🎮 [InputSniffer] Win32 输入监听线程已安全退出");
            })
            .expect("未能创建 gameshot-input-worker 线程");

        // 2. Gilrs 手柄状态机轮询线程 (多按键组合、扳机键与热插拔)
        let is_running_gilrs = is_running.clone();
        let ctx_gilrs = ctx.clone();

        let gilrs_handle = std::thread::Builder::new()
            .name("gameshot-gilrs-worker".to_string())
            .spawn(move || {
                info!("🎮 [InputSniffer] 启动 Gilrs 全局手柄联动监听线程...");
                run_gilrs_loop(is_running_gilrs, ctx_gilrs);
                info!("🎮 [InputSniffer] Gilrs 手柄监听线程已安全退出");
            })
            .ok();

        Self {
            target_trigger,
            is_recording,
            worker_handle: Some(handle),
            gilrs_handle,
            worker_hwnd,
            is_running,
        }
    }

    /// 热更新当前需要监听的目标快捷键
    pub fn set_target_trigger(&self, new_trigger: TriggerKey) {
        info!("🎯 [InputSniffer] 截图目标按键已更新为: {:?}", new_trigger);
        {
            let mut guard = self.target_trigger.write().unwrap();
            *guard = new_trigger;
        }
        let hwnd_opt = { *self.worker_hwnd.lock().unwrap() };
        if let Some(safe_hwnd) = hwnd_opt {
            unsafe {
                let _ = PostMessageW(Some(safe_hwnd.0), WM_UPDATE_HOTKEY, WPARAM(0), LPARAM(0));
            }
        }
    }

    /// 开启按键录制模式
    pub fn start_recording(&self) {
        info!("🔴 [InputSniffer] 开启按键录制模式，等待用户按下手柄或键盘键...");
        self.is_recording.store(true, Ordering::SeqCst);
    }

    /// 取消按键录制模式
    pub fn cancel_recording(&self) {
        info!("⚪ [InputSniffer] 已取消按键录制模式");
        self.is_recording.store(false, Ordering::SeqCst);
    }

    /// 查询当前是否处于录制模式
    pub fn is_recording(&self) -> bool {
        self.is_recording.load(Ordering::SeqCst)
    }

    /// 优雅停止监听并释放线程与窗口句柄
    pub fn stop(&mut self) {
        info!("🛑 [InputSniffer] 正在停止输入监听器...");
        self.is_running.store(false, Ordering::SeqCst);

        let hwnd_opt = { *self.worker_hwnd.lock().unwrap() };
        if let Some(safe_hwnd) = hwnd_opt {
            unsafe {
                let _ = PostMessageW(Some(safe_hwnd.0), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }

        if let Some(handle) = self.worker_handle.take() {
            let _ = handle.join();
        }

        if let Some(handle) = self.gilrs_handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for InputSniffer {
    fn drop(&mut self) {
        self.stop();
    }
}
