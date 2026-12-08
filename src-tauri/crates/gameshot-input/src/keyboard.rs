//! Win32 全局键盘钩子 (WH_KEYBOARD_LL) 与内核级热键 (RegisterHotKey) 引擎

use crate::context::GlobalContext;
use crate::mapping::{
    build_combo_string, is_modifier_vk, parse_combo_for_hotkey, should_register_system_hotkey,
    unpack_keyboard_trigger, vk_to_string, MOD_BIT_ALT, MOD_BIT_CTRL, MOD_BIT_SHIFT, MOD_BIT_WIN,
};
use crate::model::{InputEvent, TriggerKey};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tracing::{debug, info, warn};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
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
        let mut g = GLOBAL_CTX_HOOK.lock().unwrap_or_else(|e| e.into_inner());
        *g = Some(ctx);
    }

    let hinst = GetModuleHandleW(None).ok().map(|h| HINSTANCE(h.0));
    let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(low_level_keyboard_proc), hinst, 0);
    if let Ok(hook_handle) = hook {
        *GLOBAL_HOOK_HANDLE.lock().unwrap_or_else(|e| e.into_inner()) = Some(SafeHhook(hook_handle));
        info!("  ✅ [KeyboardHook] 全局底层键盘监听钩子已挂载");
        true
    } else {
        warn!("  ❌ [KeyboardHook] 挂载键盘监听钩子失败: {:?}", hook);
        false
    }
}

/// 卸载全局底层键盘钩子
pub unsafe fn uninstall_keyboard_hook() {
    if let Some(safe_hook) = GLOBAL_HOOK_HANDLE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
    {
        let _ = UnhookWindowsHookEx(safe_hook.0);
    }
    let mut g = GLOBAL_CTX_HOOK.lock().unwrap_or_else(|e| e.into_inner());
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

#[inline(always)]
fn modifiers_to_mask(ctrl: bool, alt: bool, shift: bool, win: bool) -> u8 {
    let mut m = 0u8;
    if ctrl {
        m |= MOD_BIT_CTRL;
    }
    if alt {
        m |= MOD_BIT_ALT;
    }
    if shift {
        m |= MOD_BIT_SHIFT;
    }
    if win {
        m |= MOD_BIT_WIN;
    }
    m
}

/// 键盘低级钩子回调函数（非录制路径保持零堆分配、无锁 O(1) 极速放行，杜绝钩子超时被系统摘除）
pub unsafe extern "system" fn low_level_keyboard_proc(
    ncode: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if ncode < 0 {
        return CallNextHookEx(None, ncode, wparam, lparam);
    }

    let msg = wparam.0 as u32;
    let kb = *(lparam.0 as *const KBDLLHOOKSTRUCT);
    let vk = kb.vkCode;

    // PrintScreen (VK_SNAPSHOT = 0x2C) 在多数键盘仅产生 WM_KEYUP / WM_SYSKEYUP
    let is_key_event = msg == WM_KEYDOWN
        || msg == WM_SYSKEYDOWN
        || ((msg == WM_KEYUP || msg == WM_SYSKEYUP) && vk == 0x2C);

    if !is_key_event || is_modifier_vk(vk) {
        return CallNextHookEx(None, ncode, wparam, lparam);
    }

    let ctx_opt = GLOBAL_CTX_HOOK
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let Some(ctx) = ctx_opt else {
        return CallNextHookEx(None, ncode, wparam, lparam);
    };

    // 1. 录制模式（单一事实来源，Esc 取消录制而不是录入 Escape，录制命中时吞掉按键防止触发 DevTools/截图提示/取消按钮）
    if ctx.is_recording.load(Ordering::SeqCst) {
        let (ctrl, alt, shift, win) = get_current_modifiers();
        // 永不拦截系统安全键 Ctrl+Alt+Delete
        if ctrl && alt && vk == 0x2E {
            return CallNextHookEx(None, ncode, wparam, lparam);
        }
        if vk == 0x1B && !ctrl && !alt && !shift && !win {
            ctx.is_recording.store(false, Ordering::SeqCst);
            info!("⚪ [KeyboardHook] 按下 Esc，取消快捷键录制");
            let _ = ctx.sender.send(InputEvent::RecordingCancelled);
            return LRESULT(1);
        }

        if let Some(primary_name) = vk_to_string(vk) {
            let combo_name = build_combo_string(ctrl, alt, shift, win, &primary_name);
            let pressed_key = TriggerKey::Keyboard(combo_name);
            ctx.is_recording.store(false, Ordering::SeqCst);
            info!("🎯 [KeyboardHook] 录制到键盘快捷键: {:?}", pressed_key);
            let _ = ctx.sender.send(InputEvent::KeyRecorded(pressed_key));
            return LRESULT(1);
        }

        debug!(
            "⌨️ [KeyboardHook] 录制模式忽略未映射按键 VK=0x{:02X} (msg=0x{:X})",
            vk, msg
        );
        return CallNextHookEx(None, ncode, wparam, lparam);
    }

    // 2. 正常监听模式：无锁 O(1) 比对原子缓存的 (modifiers, vk)
    let packed = ctx.cached_kb_trigger.load(Ordering::Relaxed);
    if let Some((target_mods, target_vk)) = unpack_keyboard_trigger(packed) {
        if vk == target_vk {
            let (ctrl, alt, shift, win) = get_current_modifiers();
            if modifiers_to_mask(ctrl, alt, shift, win) == target_mods {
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
                    let target = ctx
                        .target_trigger
                        .read()
                        .unwrap_or_else(|e| e.into_inner())
                        .clone();
                    info!("⚡ [KeyboardHook] 命中键盘截图快捷键: {:?}", target);
                    let _ = ctx.sender.send(InputEvent::TriggerFired(target));
                }
            }
        }
    }

    CallNextHookEx(None, ncode, wparam, lparam)
}

/// 注册或更新 Windows 系统内核全局热键 (仅针对带修饰键的组合键，单键交由非吞键的底层钩子)
pub unsafe fn update_registered_hotkey(hwnd: HWND, target: &TriggerKey) {
    let _ = UnregisterHotKey(Some(hwnd), HOTKEY_ID);

    if let TriggerKey::Keyboard(ref combo) = target {
        if !should_register_system_hotkey(combo) {
            info!(
                "  ℹ️ [RegisterHotKey] 单键热键 {} 使用非侵入式底层钩子监听（不拦截游戏按键）",
                combo
            );
            return;
        }
        if let Some((mods, vk)) = parse_combo_for_hotkey(combo) {
            let res = RegisterHotKey(Some(hwnd), HOTKEY_ID, mods, vk);
            if res.is_ok() {
                info!(
                    "  ✅ [RegisterHotKey] 已注册组合热键: {} (Mods: {:?}, VK: 0x{:02X})",
                    combo, mods, vk
                );
            } else {
                warn!(
                    "  ⚠️ [RegisterHotKey] 注册组合热键失败 ({:?})，将由底层全局键盘钩子兜底",
                    res
                );
            }
        }
    }
}
