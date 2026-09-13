use crate::model::{InputEvent, TriggerKey};
use crossbeam_channel::Sender;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tracing::{debug, error, info, warn};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::{
    GetRawInputData, RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE,
    RAWINPUTHEADER, RIDEV_INPUTSINK, RID_INPUT,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU,
    VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    PostMessageW, RegisterClassW, SetWindowsHookExW, UnhookWindowsHookEx, HHOOK,
    KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WINDOW_EX_STYLE, WM_CLOSE, WM_DESTROY, WM_INPUT,
    WM_KEYDOWN, WM_SYSKEYDOWN, WNDCLASSW, WS_OVERLAPPED,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SafeHwnd(HWND);
unsafe impl Send for SafeHwnd {}
unsafe impl Sync for SafeHwnd {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SafeHhook(HHOOK);
unsafe impl Send for SafeHhook {}
unsafe impl Sync for SafeHhook {}

/// 内部全局上下文，用于供 Win32 回调函数访问
struct GlobalContext {
    sender: Sender<InputEvent>,
    target_trigger: Arc<RwLock<TriggerKey>>,
    is_recording: Arc<AtomicBool>,
    last_trigger_time: Mutex<Option<Instant>>,
    last_hid_payload: Mutex<Vec<u8>>,
}

static GLOBAL_CTX: Mutex<Option<Arc<GlobalContext>>> = Mutex::new(None);
static GLOBAL_HOOK: Mutex<Option<SafeHhook>> = Mutex::new(None);

/// 手柄与键盘底层全局嗅探器
pub struct InputSniffer {
    target_trigger: Arc<RwLock<TriggerKey>>,
    is_recording: Arc<AtomicBool>,
    worker_handle: Option<std::thread::JoinHandle<()>>,
    worker_hwnd: Arc<Mutex<Option<SafeHwnd>>>,
    is_running: Arc<AtomicBool>,
}

impl InputSniffer {
    /// 启动输入嗅探后台服务线程
    ///
    /// # 参数
    /// * `initial_trigger` - 初始需要监听的截图快捷键
    /// * `event_sender` - 用于向外部（如 Tauri 业务层）发送事件的通道
    pub fn start(initial_trigger: TriggerKey, event_sender: Sender<InputEvent>) -> Self {
        let target_trigger = Arc::new(RwLock::new(initial_trigger));
        let is_recording = Arc::new(AtomicBool::new(false));
        let is_running = Arc::new(AtomicBool::new(true));
        let worker_hwnd = Arc::new(Mutex::new(None));

        let ctx = Arc::new(GlobalContext {
            sender: event_sender,
            target_trigger: target_trigger.clone(),
            is_recording: is_recording.clone(),
            last_trigger_time: Mutex::new(None),
            last_hid_payload: Mutex::new(Vec::new()),
        });

        {
            let mut global = GLOBAL_CTX.lock().unwrap();
            *global = Some(ctx);
        }

        let is_running_clone = is_running.clone();
        let worker_hwnd_clone = worker_hwnd.clone();

        let handle = std::thread::Builder::new()
            .name("gameshot-input-worker".to_string())
            .spawn(move || {
                info!("🎮 [InputSniffer] 启动底层输入监听线程...");
                unsafe {
                    run_win32_input_loop(is_running_clone, worker_hwnd_clone);
                }
                info!("🎮 [InputSniffer] 输入监听线程已安全退出");
            })
            .expect("未能创建 gameshot-input-worker 线程");

        Self {
            target_trigger,
            is_recording,
            worker_handle: Some(handle),
            worker_hwnd,
            is_running,
        }
    }

    /// 热更新当前需要监听的截图快捷键
    pub fn set_target_trigger(&self, new_trigger: TriggerKey) {
        info!("🎯 [InputSniffer] 截图目标按键已更新为: {:?}", new_trigger);
        let mut guard = self.target_trigger.write().unwrap();
        *guard = new_trigger;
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

    /// 优雅停止监听并释放 Win32 钩子与隐藏窗口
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

        {
            let mut global = GLOBAL_CTX.lock().unwrap();
            *global = None;
        }
    }
}

impl Drop for InputSniffer {
    fn drop(&mut self) {
        self.stop();
    }
}

// ============================================================================
// Win32 底层消息循环与回调函数
// ============================================================================

unsafe fn run_win32_input_loop(
    is_running: Arc<AtomicBool>,
    hwnd_store: Arc<Mutex<Option<SafeHwnd>>>,
) {
    let class_name = w!("GameShotInputWindowClass");

    let wnd_class = WNDCLASSW {
        lpfnWndProc: Some(raw_input_wnd_proc),
        lpszClassName: class_name,
        ..Default::default()
    };

    let reg_res = RegisterClassW(&wnd_class);
    if reg_res == 0 {
        warn!("⚠️ [InputSniffer] RegisterClassW 返回 0 (可能已注册)");
    }

    // 创建隐藏后台消息接收窗口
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

            // 注册 RawInput HID 硬件流: Gamepad (0x01/0x05) 与 Consumer (0x0C/0x01)
            let rids = [
                RAWINPUTDEVICE {
                    usUsagePage: 0x01, // Generic Desktop Controls
                    usUsage: 0x05,     // Gamepad
                    dwFlags: RIDEV_INPUTSINK,
                    hwndTarget: h,
                },
                RAWINPUTDEVICE {
                    usUsagePage: 0x0C, // Consumer Controls
                    usUsage: 0x01,     // Consumer Control
                    dwFlags: RIDEV_INPUTSINK,
                    hwndTarget: h,
                },
            ];

            let reg_ok = RegisterRawInputDevices(&rids, std::mem::size_of::<RAWINPUTDEVICE>() as u32);
            if reg_ok.is_ok() {
                info!("  ✅ [RawInput] 成功注册手柄硬件报文后台监听流 (RIDEV_INPUTSINK)");
            } else {
                error!("  ❌ [RawInput] 注册手柄硬件报文监听失败: {:?}", reg_ok);
            }

            // 安装底层键盘钩子
            let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(low_level_keyboard_proc), None, 0);
            if let Ok(hook_handle) = hook {
                *GLOBAL_HOOK.lock().unwrap() = Some(SafeHhook(hook_handle));
                info!("  ✅ [KeyboardHook] 全局底层键盘监听钩子已挂载");
            } else {
                error!("  ❌ [KeyboardHook] 挂载键盘监听钩子失败: {:?}", hook);
            }

            // 进入标准 Win32 消息循环
            let mut msg = MSG::default();
            while is_running.load(Ordering::SeqCst) {
                if GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = DispatchMessageW(&msg);
                } else {
                    break;
                }
            }

            // 清理键盘钩子与窗口
            if let Some(safe_hook) = GLOBAL_HOOK.lock().unwrap().take() {
                let _ = UnhookWindowsHookEx(safe_hook.0);
            }
            let _ = DestroyWindow(h);
        }
    }
}

/// 键盘低级钩子回调
unsafe extern "system" fn low_level_keyboard_proc(
    ncode: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if ncode >= 0 {
        let msg = wparam.0 as u32;
        if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
            let kb = *(lparam.0 as *const KBDLLHOOKSTRUCT);
            let vk = kb.vkCode;

            // 过滤单独修饰键（避免用户刚按下 Ctrl 时就提前触发或录制成半成品）
            if is_modifier_vk(vk) {
                return CallNextHookEx(None, ncode, wparam, lparam);
            }

            if let Some(primary_name) = vk_to_string(vk) {
                let (ctrl, alt, shift, win) = get_current_modifiers();
                let combo_name = build_combo_string(ctrl, alt, shift, win, &primary_name);
                let pressed_key = TriggerKey::Keyboard(combo_name);

                let ctx_opt = { GLOBAL_CTX.lock().unwrap().clone() };
                if let Some(ctx) = ctx_opt {
                    // 1. 若处于录制模式，捕获完整组合键并退出录制
                    if ctx.is_recording.load(Ordering::SeqCst) {
                        ctx.is_recording.store(false, Ordering::SeqCst);
                        info!("🎯 [InputSniffer] 录制到键盘快捷键: {:?}", pressed_key);
                        let _ = ctx.sender.send(InputEvent::KeyRecorded(pressed_key.clone()));
                        return CallNextHookEx(None, ncode, wparam, lparam);
                    }

                    // 2. 正常监听模式：比对是否命中配置的目标快捷键 (支持标准化组合键比对)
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
                            info!("⚡ [InputSniffer] 命中键盘截图快捷键: {:?}", pressed_key);
                            let _ = ctx.sender.send(InputEvent::TriggerFired(pressed_key));
                        }
                    }
                }
            }
        }
    }

    CallNextHookEx(None, ncode, wparam, lparam)
}

/// 窗口过程：处理 RawInput 原始手柄报文
unsafe extern "system" fn raw_input_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_INPUT => {
            let mut size = 0u32;
            let hraw = HRAWINPUT(lparam.0 as *mut _);
            let _ = GetRawInputData(
                hraw,
                RID_INPUT,
                None,
                &mut size,
                std::mem::size_of::<RAWINPUTHEADER>() as u32,
            );

            if size > 0 {
                let mut raw_buf = vec![0u8; size as usize];
                let res = GetRawInputData(
                    hraw,
                    RID_INPUT,
                    Some(raw_buf.as_mut_ptr() as *mut _),
                    &mut size,
                    std::mem::size_of::<RAWINPUTHEADER>() as u32,
                );

                if res != u32::MAX {
                    let raw: &RAWINPUT = &*(raw_buf.as_ptr() as *const RAWINPUT);
                    // dwType: 2 表示 HID 原始设备
                    if raw.header.dwType == 2 {
                        let hid_size = raw.data.hid.dwSizeHid as usize;
                        let hid_count = raw.data.hid.dwCount as usize;
                        let total_len = (hid_size * hid_count).min(64);

                        if total_len > 0 {
                            let payload_ptr = std::ptr::addr_of!(raw.data.hid.bRawData) as *const u8;
                            let payload = std::slice::from_raw_parts(payload_ptr, total_len);

                            let ctx_opt = { GLOBAL_CTX.lock().unwrap().clone() };
                            if let Some(ctx) = ctx_opt {
                                handle_hid_payload(&ctx, payload);
                            }
                        }
                    }
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => LRESULT(0),
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// 分析手柄 HID 报文差异并触发按键判定
fn handle_hid_payload(ctx: &GlobalContext, current_payload: &[u8]) {
    let mut last_payload_guard = ctx.last_hid_payload.lock().unwrap();

    if last_payload_guard.is_empty() {
        *last_payload_guard = current_payload.to_vec();
        debug!(
            "🎮 [RawInput] 捕获手柄基线报文 ({} 字节): {:02X?}",
            current_payload.len(),
            current_payload
        );
        return;
    }

    if last_payload_guard.len() != current_payload.len() {
        *last_payload_guard = current_payload.to_vec();
        return;
    }

    // 扫描电平发生变化的字节
    let mut diffs = Vec::new();
    for i in 0..current_payload.len() {
        let old = last_payload_guard[i];
        let new = current_payload[i];
        if old != new {
            diffs.push((i, old, new));
        }
    }

    // 更新基线报文
    *last_payload_guard = current_payload.to_vec();

    if diffs.is_empty() {
        return;
    }

    // 遍历每一个电平变化的按键
    for (offset, old_val, new_val) in diffs {
        let xor = old_val ^ new_val;
        // 仅在按键按下瞬间（0 -> 1）处理
        let pressed_bits = new_val & xor;
        if pressed_bits == 0 {
            continue;
        }

        // 识别掩码中的每一位
        for bit_idx in 0..8 {
            let mask = 1 << bit_idx;
            if (pressed_bits & mask) != 0 {
                let name = if offset == 12 && mask == 0x08 {
                    "Xbox Share".to_string()
                } else {
                    format!("Gamepad B{}:M{:02X}", offset, mask)
                };

                let pressed_gamepad_key = TriggerKey::Gamepad {
                    name,
                    byte_offset: offset,
                    bit_mask: mask,
                };

                // 1. 录制模式：直接录入
                if ctx.is_recording.load(Ordering::SeqCst) {
                    ctx.is_recording.store(false, Ordering::SeqCst);
                    info!("🎯 [InputSniffer] 录制到手柄按键: {:?}", pressed_gamepad_key);
                    let _ = ctx.sender.send(InputEvent::KeyRecorded(pressed_gamepad_key.clone()));
                    return;
                }

                // 2. 正常模式：判断是否命中配置的目标手柄键
                let target = { ctx.target_trigger.read().unwrap().clone() };
                if let TriggerKey::Gamepad { byte_offset: target_offset, bit_mask: target_mask, .. } = target {
                    if target_offset == offset && (target_mask & mask) != 0 {
                        let now = Instant::now();
                        let mut last_trig = ctx.last_trigger_time.lock().unwrap();
                        let can_trig = last_trig
                            .map(|t| now.duration_since(t) > Duration::from_millis(250))
                            .unwrap_or(true);

                        if can_trig {
                            *last_trig = Some(now);
                            info!("⚡ [InputSniffer] 命中手柄物理截图键: {:?}", pressed_gamepad_key);
                            let _ = ctx.sender.send(InputEvent::TriggerFired(pressed_gamepad_key));
                        }
                    }
                }
            }
        }
    }
}

/// 将 Windows 虚拟键码转换为人类可读名称
fn vk_to_string(vk: u32) -> Option<String> {
    let name = match vk {
        0x2C => "PrintScreen",
        0x13 => "Pause",
        0x91 => "ScrollLock",
        0x2D => "Insert",
        0x2E => "Delete",
        0x24 => "Home",
        0x23 => "End",
        0x21 => "PageUp",
        0x22 => "PageDown",
        0x25 => "ArrowLeft",
        0x26 => "ArrowUp",
        0x27 => "ArrowRight",
        0x28 => "ArrowDown",
        0x20 => "Space",
        0x0D => "Enter",
        0x09 => "Tab",
        0x1B => "Escape",
        0x08 => "Backspace",
        0x70..=0x87 => {
            return Some(format!("F{}", vk - 0x70 + 1));
        }
        0x60..=0x69 => {
            return Some(format!("Num{}", vk - 0x60));
        }
        0x6A => "NumMultiply",
        0x6B => "NumAdd",
        0x6D => "NumSubtract",
        0x6E => "NumDecimal",
        0x6F => "NumDivide",
        0x30..=0x39 => {
            return Some(format!("{}", (vk - 0x30)));
        }
        0x41..=0x5A => {
            let ch = (b'A' + (vk - 0x41) as u8) as char;
            return Some(ch.to_string());
        }
        0xBA => ";",
        0xBB => "=",
        0xBC => ",",
        0xBD => "-",
        0xBE => ".",
        0xBF => "/",
        0xC0 => "`",
        0xDB => "[",
        0xDC => "\\",
        0xDD => "]",
        0xDE => "'",
        _ => return None,
    };
    Some(name.to_string())
}

/// 检查虚拟键码是否为单独的修饰键 (Ctrl/Alt/Shift/Win)
pub fn is_modifier_vk(vk: u32) -> bool {
    matches!(
        vk,
        0x10 | 0x11 | 0x12 | // VK_SHIFT, VK_CONTROL, VK_MENU
        0xA0 | 0xA1 |       // VK_LSHIFT, VK_RSHIFT
        0xA2 | 0xA3 |       // VK_LCONTROL, VK_RCONTROL
        0xA4 | 0xA5 |       // VK_LMENU, VK_RMENU
        0x5B | 0x5C         // VK_LWIN, VK_RWIN
    )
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

/// 组装标准组合键字符串 (格式: Ctrl+Alt+Shift+Win+<Key>)
pub fn build_combo_string(ctrl: bool, alt: bool, shift: bool, win: bool, primary_key: &str) -> String {
    let mut parts = Vec::new();
    if ctrl {
        parts.push("Ctrl");
    }
    if alt {
        parts.push("Alt");
    }
    if shift {
        parts.push("Shift");
    }
    if win {
        parts.push("Win");
    }
    parts.push(primary_key);
    parts.join("+")
}

/// 组合键归一化比对（忽略键名大小写及修饰键顺序差异，如 Ctrl+Shift+S 等同于 Shift+Ctrl+S）
pub fn matches_keyboard_trigger(target: &str, pressed: &str) -> bool {
    let mut target_parts: Vec<String> = target.split('+').map(|s| s.trim().to_uppercase()).collect();
    let mut pressed_parts: Vec<String> = pressed.split('+').map(|s| s.trim().to_uppercase()).collect();
    target_parts.sort();
    pressed_parts.sort();
    target_parts == pressed_parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_matches_keyboard_trigger() {
        // 单键比对
        assert!(matches_keyboard_trigger("F12", "F12"));
        assert!(matches_keyboard_trigger("f12", "F12"));
        assert!(matches_keyboard_trigger("PrintScreen", "PrintScreen"));

        // 组合键顺序无关性比对
        assert!(matches_keyboard_trigger("Ctrl+Shift+S", "Shift+Ctrl+S"));
        assert!(matches_keyboard_trigger("ctrl+alt+a", "Ctrl+Alt+A"));
        assert!(matches_keyboard_trigger("Alt+Ctrl+S", "Ctrl+Alt+S"));
        assert!(matches_keyboard_trigger("Ctrl+F12", "Ctrl+F12"));

        // 不匹配情况
        assert!(!matches_keyboard_trigger("Ctrl+Shift+S", "Ctrl+S"));
        assert!(!matches_keyboard_trigger("Ctrl+Shift+S", "Alt+Shift+S"));
    }

    #[test]
    fn test_build_combo_string() {
        assert_eq!(build_combo_string(true, false, true, false, "S"), "Ctrl+Shift+S");
        assert_eq!(build_combo_string(true, true, false, false, "A"), "Ctrl+Alt+A");
        assert_eq!(build_combo_string(false, false, false, false, "F12"), "F12");
        assert_eq!(build_combo_string(true, false, false, false, "F1"), "Ctrl+F1");
    }

    #[test]
    fn test_is_modifier_vk() {
        assert!(is_modifier_vk(0x11)); // VK_CONTROL
        assert!(is_modifier_vk(0x10)); // VK_SHIFT
        assert!(is_modifier_vk(0x12)); // VK_MENU
        assert!(is_modifier_vk(0x5B)); // VK_LWIN
        assert!(!is_modifier_vk(0x7B)); // VK_F12
        assert!(!is_modifier_vk(0x41)); // 'A'
    }

    #[test]
    fn test_hook_registration() {
        let hmod = unsafe {
            windows::Win32::System::LibraryLoader::GetModuleHandleW(None).ok()
        };
        println!("GetModuleHandleW: {:?}", hmod);
        let hook_none = unsafe {
            SetWindowsHookExW(WH_KEYBOARD_LL, Some(low_level_keyboard_proc), None, 0)
        };
        println!("Hook with None: {:?}", hook_none);
        let hook_hmod = unsafe {
            SetWindowsHookExW(WH_KEYBOARD_LL, Some(low_level_keyboard_proc), hmod.map(|h| windows::Win32::Foundation::HINSTANCE(h.0)), 0)
        };
        println!("Hook with HMODULE: {:?}", hook_hmod);
    }
}

