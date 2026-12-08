//! Win32 隐藏后台消息窗口与主消息泵循环

use crate::context::GlobalContext;
use crate::keyboard::{
    install_keyboard_hook, uninstall_keyboard_hook, update_registered_hotkey, HOTKEY_ID,
};
use crate::model::InputEvent;
use crate::raw_input::{process_raw_input_message, register_raw_input_devices};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tracing::{info, warn};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::UnregisterHotKey;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, IsWindow,
    PostQuitMessage, RegisterClassW, MSG, WINDOW_EX_STYLE, WM_CLOSE, WM_DESTROY, WM_HOTKEY,
    WM_INPUT, WM_USER, WNDCLASSW, WS_OVERLAPPED,
};

pub const WM_UPDATE_HOTKEY: u32 = WM_USER + 101;
pub const WM_SUSPEND_HOTKEY: u32 = WM_USER + 102;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SafeHwnd(pub HWND);
unsafe impl Send for SafeHwnd {}
unsafe impl Sync for SafeHwnd {}

static GLOBAL_WND_CTX: Mutex<Option<Arc<GlobalContext>>> = Mutex::new(None);

/// 运行 Win32 消息泵主循环
pub unsafe fn run_win32_message_loop(
    is_running: Arc<AtomicBool>,
    hwnd_store: Arc<Mutex<Option<SafeHwnd>>>,
    ctx: Arc<GlobalContext>,
) {
    {
        let mut g = GLOBAL_WND_CTX.lock().unwrap_or_else(|e| e.into_inner());
        *g = Some(ctx.clone());
    }

    let class_name = w!("GameShotInputWindowClass");
    let wnd_class = WNDCLASSW {
        lpfnWndProc: Some(input_wnd_proc),
        lpszClassName: class_name,
        ..Default::default()
    };

    if RegisterClassW(&wnd_class) == 0 {
        warn!("⚠️ [Win32Window] RegisterClassW 返回 0 (窗口类可能已注册)");
    }

    let hwnd = CreateWindowExW(
        WINDOW_EX_STYLE(0),
        class_name,
        w!("GameShotInputWindow"),
        WS_OVERLAPPED,
        0,
        0,
        0,
        0,
        None,
        None,
        None,
        None,
    );

    if let Ok(h) = hwnd {
        if !h.is_invalid() {
            *hwnd_store.lock().unwrap_or_else(|e| e.into_inner()) = Some(SafeHwnd(h));

            register_raw_input_devices(h);
            install_keyboard_hook(ctx.clone());

            let target = ctx
                .target_trigger
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            update_registered_hotkey(h, &target);

            let mut msg = MSG::default();
            while is_running.load(Ordering::SeqCst) {
                let ret = GetMessageW(&mut msg, None, 0, 0);
                if ret.0 <= 0 {
                    break;
                }
                let _ = DispatchMessageW(&msg);
            }

            let _ = UnregisterHotKey(Some(h), HOTKEY_ID);
            uninstall_keyboard_hook();
            if IsWindow(Some(h)).as_bool() {
                let _ = DestroyWindow(h);
            }
            *hwnd_store.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
    }

    let mut g = GLOBAL_WND_CTX.lock().unwrap_or_else(|e| e.into_inner());
    *g = None;
}

/// 窗口回调过程
unsafe extern "system" fn input_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_HOTKEY => {
            let ctx_opt = GLOBAL_WND_CTX
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            if let Some(ctx) = ctx_opt {
                if ctx.is_recording.load(Ordering::SeqCst) {
                    return LRESULT(0);
                }
                info!("⚡ [Win32Window] 命中 Windows 内核全局热键 (WM_HOTKEY)");
                let target = ctx
                    .target_trigger
                    .read()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone();
                let now = Instant::now();
                let mut last_trig = ctx
                    .last_trigger_time
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                let can_trig = last_trig
                    .map(|t| now.duration_since(t) > Duration::from_millis(250))
                    .unwrap_or(true);

                if can_trig {
                    *last_trig = Some(now);
                    let _ = ctx.sender.send(InputEvent::TriggerFired(target));
                }
            }
            LRESULT(0)
        }
        WM_UPDATE_HOTKEY => {
            let ctx_opt = GLOBAL_WND_CTX
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            if let Some(ctx) = ctx_opt {
                if !ctx.is_recording.load(Ordering::SeqCst) {
                    let target = ctx
                        .target_trigger
                        .read()
                        .unwrap_or_else(|e| e.into_inner())
                        .clone();
                    update_registered_hotkey(hwnd, &target);
                }
            }
            LRESULT(0)
        }
        WM_SUSPEND_HOTKEY => {
            let _ = UnregisterHotKey(Some(hwnd), HOTKEY_ID);
            LRESULT(0)
        }
        WM_INPUT => {
            let ctx_opt = GLOBAL_WND_CTX
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            if let Some(ctx) = ctx_opt {
                process_raw_input_message(lparam, &ctx)
            } else {
                LRESULT(0)
            }
        }
        0x007E => {
            // WM_DISPLAYCHANGE: 系统显示器模式/HDR/分辨率发生变动
            info!("🖥️ [Win32Window] 监听到系统显示器状态变动事件 (WM_DISPLAYCHANGE)");
            let ctx_opt = GLOBAL_WND_CTX
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            if let Some(ctx) = ctx_opt {
                let _ = ctx.sender.send(InputEvent::DisplayChanged);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_CLOSE => {
            let _ = UnregisterHotKey(Some(hwnd), HOTKEY_ID);
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            // 确保 GetMessageW 退出阻塞循环，防止 InputSniffer::stop() 死锁
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
