//! Win32 全局键盘钩子 (WH_KEYBOARD_LL) 与内核级热键 (RegisterHotKey) 引擎

use crate::context::GlobalContext;
use crate::mapping::{
    build_combo_string, is_modifier_vk, matches_keyboard_trigger, parse_combo_for_hotkey,
    vk_to_string,
};
use crate::model::{InputEvent, TriggerKey};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tracing::{info, warn};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, RegisterHotKey, UnregisterHotKey, VK_CONTROL, VK_LCONTROL, VK_LMENU,
    VK_LSHIFT, VK_LWIN, VK_MENU, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, SetWindowsHookExW, UnhookWindowsHookEx, HHOOK, KBDLLHOOKSTRUCT,
    WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

pub const HOTKEY_ID: i32 = 1001;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SafeHhook(pub HHOOK);
unsafe impl Send for SafeHhook {}
unsafe impl Sync for SafeHhook {}

pub static GLOBAL_CTX_HOOK: Mutex<Option<Arc<GlobalContext>>> = Mutex::new(None);
pub static GLOBAL_HOOK_HANDLE: Mutex<Option<SafeHhook>> = Mutex::new(None);

/// 安装全局底层键盘钩子
pub unsafe fn install_keyboard_hook(ctx: Arc<GlobalContext>) -> bool {
    {
        let mut g = GLOBAL_CTX_HOOK.lock().unwrap();
        *g = Some(ctx);
    }

    let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(low_level_keyboard_proc), None, 0);
    if let Ok(hook_handle) = hook {
        *GLOBAL_HOOK_HANDLE.lock().unwrap() = Some(SafeHhook(hook_handle));
        info!("  ✅ [KeyboardHook] 全局底层键盘监听钩子已挂载");
        true
    } else {
        warn!("  ❌ [KeyboardHook] 挂载键盘监听钩子失败: {:?}", hook);
        false
    }
}

/// 卸载全局底层键盘钩子
pub unsafe fn uninstall_keyboard_hook() {
    if let Some(safe_hook) = GLOBAL_HOOK_HANDLE.lock().unwrap().take() {
        let _ = UnhookWindowsHookEx(safe_hook.0);
    }
    let mut g = GLOBAL_CTX_HOOK.lock().unwrap();
    *g = None;
}

/// 检查系统当前物理按下的修饰键状态 (Ctrl, Alt, Shift, Win)
pub unsafe fn get_current_modifiers() -> (bool, bool, bool, bool) {
    let ctrl = GetAsyncKeyState(VK_CONTROL.0 as i32) < 0
        || GetAsyncKeyState(VK_LCONTROL.0 as i32) < 0
        || GetAsyncKeyState(VK_RCONTROL.0 as i32) < 0;

    let alt = GetAsyncKeyState(VK_MENU.0 as i32) < 0
        || GetAsyncKeyState(VK_LMENU.0 as i32) < 0
        || GetAsyncKeyState(VK_RMENU.0 as i32) < 0;

    let shift = GetAsyncKeyState(VK_SHIFT.0 as i32) < 0
        || GetAsyncKeyState(VK_LSHIFT.0 as i32) < 0
        || GetAsyncKeyState(VK_RSHIFT.0 as i32) < 0;

    let win = GetAsyncKeyState(VK_LWIN.0 as i32) < 0
        || GetAsyncKeyState(VK_RWIN.0 as i32) < 0;

    (ctrl, alt, shift, win)
}

/// 键盘低级钩子回调函数
pub unsafe extern "system" fn low_level_keyboard_proc(
    ncode: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if ncode >= 0 {
        let msg = wparam.0 as u32;
        let kb = *(lparam.0 as *const KBDLLHOOKSTRUCT);
        let vk = kb.vkCode;

        // Windows 机制特殊性: PrintScreen (VK_SNAPSHOT = 0x2C) 在很多键盘与系统底层仅产生 WM_KEYUP / WM_SYSKEYUP
        let is_key_event = msg == WM_KEYDOWN
            || msg == WM_SYSKEYDOWN
            || ((msg == WM_KEYUP || msg == WM_SYSKEYUP) && vk == 0x2C);

        if is_key_event {
            // 过滤单独修饰键
            if is_modifier_vk(vk) {
                return CallNextHookEx(None, ncode, wparam, lparam);
            }

            if let Some(primary_name) = vk_to_string(vk) {
                let (ctrl, alt, shift, win) = get_current_modifiers();
                let combo_name = build_combo_string(ctrl, alt, shift, win, &primary_name);
                let pressed_key = TriggerKey::Keyboard(combo_name);

                let ctx_opt = { GLOBAL_CTX_HOOK.lock().unwrap().clone() };
                if let Some(ctx) = ctx_opt {
                    // 1. 若处于录制模式，捕获完整组合键并退出录制
                    if ctx.is_recording.load(Ordering::SeqCst) {
                        ctx.is_recording.store(false, Ordering::SeqCst);
                        info!("🎯 [KeyboardHook] 录制到键盘快捷键: {:?}", pressed_key);
                        let _ = ctx.sender.send(InputEvent::KeyRecorded(pressed_key.clone()));
                        return CallNextHookEx(None, ncode, wparam, lparam);
                    }

                    // 2. 正常监听模式：比对是否命中配置的目标快捷键
                    let target = { ctx.target_trigger.read().unwrap().clone() };
                    let matched = match (&target, &pressed_key) {
                        (TriggerKey::Keyboard(t), TriggerKey::Keyboard(p)) => {
                            matches_keyboard_trigger(t, p)
                        }
                        _ => target == pressed_key,
                    };

                    if matched {
                        let now = Instant::now();
                        let mut last_trig = ctx.last_trigger_time.lock().unwrap();
                        let can_trig = last_trig
                            .map(|t| now.duration_since(t) > Duration::from_millis(250))
                            .unwrap_or(true);

                        if can_trig {
                            *last_trig = Some(now);
                            info!("⚡ [KeyboardHook] 命中键盘截图快捷键 (钩子响应): {:?}", pressed_key);
                            let _ = ctx.sender.send(InputEvent::TriggerFired(pressed_key));
                        }
                    }
                }
            }
        }
    }

    CallNextHookEx(None, ncode, wparam, lparam)
}

/// 注册或更新 Windows 系统内核全局热键 (RegisterHotKey)，穿透管理员权限游戏
pub unsafe fn update_registered_hotkey(hwnd: HWND, target: &TriggerKey) {
    let _ = UnregisterHotKey(Some(hwnd), HOTKEY_ID);

    if let TriggerKey::Keyboard(ref combo) = target {
        if let Some((mods, vk)) = parse_combo_for_hotkey(combo) {
            let res = RegisterHotKey(Some(hwnd), HOTKEY_ID, mods, vk);
            if res.is_ok() {
                info!("  ✅ [RegisterHotKey] 成功向 Windows 内核注册全局热键: {} (Mods: {:?}, VK: 0x{:02X})", combo, mods, vk);
            } else {
                warn!("  ⚠️ [RegisterHotKey] 注册全局热键失败 ({:?})，将由底层全局键盘钩子兜底", res);
            }
        }
    }
}
