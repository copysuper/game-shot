//! 手柄与键盘底层全局嗅探服务协调器

use crate::context::GlobalContext;
use crate::gamepad::run_gilrs_loop;
use crate::mapping::pack_keyboard_trigger;
use crate::model::{InputEvent, TriggerKey};
use crate::win32_window::{
    run_win32_message_loop, SafeHwnd, WM_SUSPEND_HOTKEY, WM_UPDATE_HOTKEY,
};
use crossbeam_channel::Sender;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use tracing::info;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};

/// 手柄与键盘底层全局嗅探器
pub struct InputSniffer {
    ctx: Arc<GlobalContext>,
    target_trigger: Arc<RwLock<TriggerKey>>,
    is_recording: Arc<AtomicBool>,
    hotkey_suspended: Arc<AtomicBool>,
    worker_handle: Option<std::thread::JoinHandle<()>>,
    gilrs_handle: Option<std::thread::JoinHandle<()>>,
    worker_hwnd: Arc<Mutex<Option<SafeHwnd>>>,
    is_running: Arc<AtomicBool>,
}

impl InputSniffer {
    /// 启动输入嗅探后台服务线程
    pub fn start(initial_trigger: TriggerKey, event_sender: Sender<InputEvent>) -> Self {
        let target_trigger = Arc::new(RwLock::new(initial_trigger));
        let is_recording = Arc::new(AtomicBool::new(false));
        let hotkey_suspended = Arc::new(AtomicBool::new(false));
        let is_running = Arc::new(AtomicBool::new(true));
        let worker_hwnd = Arc::new(Mutex::new(None));

        let ctx = Arc::new(GlobalContext::new(
            target_trigger.clone(),
            is_recording.clone(),
            event_sender,
        ));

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
            ctx,
            target_trigger,
            is_recording,
            hotkey_suspended,
            worker_handle: Some(handle),
            gilrs_handle,
            worker_hwnd,
            is_running,
        }
    }

    /// 热更新当前需要监听的目标快捷键（去重跳过未变化且未挂起的热键，避免事件总线回环重复刷屏）
    pub fn set_target_trigger(&self, new_trigger: TriggerKey) {
        let was_suspended = self.hotkey_suspended.swap(false, Ordering::SeqCst);
        let changed = {
            let mut guard = self
                .target_trigger
                .write()
                .unwrap_or_else(|e| e.into_inner());
            if *guard == new_trigger {
                false
            } else {
                *guard = new_trigger.clone();
                true
            }
        };
        if !changed && !was_suspended {
            return;
        }
        info!("🎯 [InputSniffer] 截图目标按键已更新为: {:?}", new_trigger);
        self.ctx
            .cached_kb_trigger
            .store(pack_keyboard_trigger(&new_trigger), Ordering::SeqCst);
        let hwnd_opt = *self.worker_hwnd.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(safe_hwnd) = hwnd_opt {
            unsafe {
                let _ = PostMessageW(Some(safe_hwnd.0), WM_UPDATE_HOTKEY, WPARAM(0), LPARAM(0));
            }
        }
    }

    /// 开启按键录制模式（暂停系统全局热键防止冲突）
    pub fn start_recording(&self) {
        info!("🔴 [InputSniffer] 开启按键录制模式，等待用户按下手柄或键盘键...");
        self.hotkey_suspended.store(true, Ordering::SeqCst);
        self.is_recording.store(true, Ordering::SeqCst);
        let hwnd_opt = *self.worker_hwnd.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(safe_hwnd) = hwnd_opt {
            unsafe {
                let _ = PostMessageW(Some(safe_hwnd.0), WM_SUSPEND_HOTKEY, WPARAM(0), LPARAM(0));
            }
        }
    }

    /// 取消按键录制模式并恢复全局热键监听
    pub fn cancel_recording(&self) {
        info!("⚪ [InputSniffer] 已取消按键录制模式");
        self.hotkey_suspended.store(false, Ordering::SeqCst);
        self.is_recording.store(false, Ordering::SeqCst);
        let hwnd_opt = *self.worker_hwnd.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(safe_hwnd) = hwnd_opt {
            unsafe {
                let _ = PostMessageW(Some(safe_hwnd.0), WM_UPDATE_HOTKEY, WPARAM(0), LPARAM(0));
            }
        }
    }

    /// 查询当前是否处于录制模式
    pub fn is_recording(&self) -> bool {
        self.is_recording.load(Ordering::SeqCst)
    }

    /// 获取当前手柄设备连接状态与名称
    pub fn get_device_status(&self) -> (bool, String) {
        self.ctx
            .device_status
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// 优雅停止监听并释放线程与窗口句柄
    pub fn stop(&mut self) {
        if !self.is_running.swap(false, Ordering::SeqCst)
            && self.worker_handle.is_none()
            && self.gilrs_handle.is_none()
        {
            return;
        }
        info!("🛑 [InputSniffer] 正在停止输入监听器...");

        let hwnd_opt = *self.worker_hwnd.lock().unwrap_or_else(|e| e.into_inner());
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

#[cfg(test)]
mod tests {
    use super::*;
    use crossbeam_channel::unbounded;
    use std::time::{Duration, Instant};

    #[test]
    fn test_sniffer_start_and_stop_no_deadlock() {
        let (tx, _rx) = unbounded();
        let mut sniffer = InputSniffer::start(TriggerKey::f12(), tx);
        std::thread::sleep(Duration::from_millis(60));
        let start = Instant::now();
        sniffer.stop();
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "InputSniffer::stop() hung or deadlocked"
        );
    }
}
