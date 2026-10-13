//! Win32 隐藏后台消息窗口与主消息泵循环

use crate::context::GlobalContext;
use crate::keyboard::{install_keyboard_hook, uninstall_keyboard_hook, update_registered_hotkey, HOTKEY_ID};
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
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    RegisterClassW, MSG, WINDOW_EX_STYLE, WM_CLOSE, WM_DESTROY, WM_HOTKEY, WM_INPUT,
    WM_USER, WNDCLASSW, WS_OVERLAPPED,
};

pub const WM_UPDATE_HOTKEY: u32 = WM_USER + 101;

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
        let mut g = GLOBAL_WND_CTX.lock().unwrap();
        *g = Some(ctx.clone());
    }

    let class_name = w!("GameShotInputWindowClass");
    let wnd_class = WNDCLASSW {
        lpfnWndProc: Some(input_wnd_proc),
        lpszClassName: class_name,
        ..Default::default()
    };

    let reg_res = RegisterClassW(&wnd_class);
    if reg_res == 0 {
        warn!("⚠️ [Win32Window] RegisterClassW 返回 0 (可能已注册)");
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
            *hwnd_store.lock().unwrap() = Some(SafeHwnd(h));

            // 1. 注册 RawInput 设备
            register_raw_input_devices(h);

            // 2. 安装键盘钩子
            install_keyboard_hook(ctx.clone());

            // 3. 注册内核级热键
            let target = { ctx.target_trigger.read().unwrap().clone() };
            update_registered_hotkey(h, &target);

            // 4. 进入消息循环
            let mut msg = MSG::default();
            while is_running.load(Ordering::SeqCst) {
                if GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = DispatchMessageW(&msg);
                } else {
                    break;
                }
            }

            // 5. 清理资源
            let _ = UnregisterHotKey(Some(h), HOTKEY_ID);
            uninstall_keyboard_hook();
            let _ = DestroyWindow(h);
        }
    }

    let mut g = GLOBAL_WND_CTX.lock().unwrap();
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
            info!("⚡ [Win32Window] 命中 Windows 系统内核全局热键 (WM_HOTKEY)！");
            let ctx_opt = { GLOBAL_WND_CTX.lock().unwrap().clone() };
            if let Some(ctx) = ctx_opt {
                let target = { ctx.target_trigger.read().unwrap().clone() };
                let now = Instant::now();
                let mut last_trig = ctx.last_trigger_time.lock().unwrap();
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
            let ctx_opt = { GLOBAL_WND_CTX.lock().unwrap().clone() };
            if let Some(ctx) = ctx_opt {
                let target = { ctx.target_trigger.read().unwrap().clone() };
                update_registered_hotkey(hwnd, &target);
            }
            LRESULT(0)
        }
        WM_INPUT => {
            let ctx_opt = { GLOBAL_WND_CTX.lock().unwrap().clone() };
            if let Some(ctx) = ctx_opt {
                process_raw_input_message(lparam, &ctx)
            } else {
                LRESULT(0)
            }
        }
        0x007E => {
            // WM_DISPLAYCHANGE: 系统显示器模式/HDR/分辨率发生变动
            info!("🖥️ [Win32Window] 监听到系统显示器状态变动事件 (WM_DISPLAYCHANGE)");
            let ctx_opt = { GLOBAL_WND_CTX.lock().unwrap().clone() };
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
        WM_DESTROY => LRESULT(0),
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
