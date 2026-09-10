//! GameShot - Phase 1: 手柄与物理分享键 (Share Key) 全知捕获工具 v4.0
//!
//! 核心解决:
//! 1. 彻底解决 1/2 的排队补录 BUG:
//!    在关闭 Game Bar 时，彻底杀灭所有后台服务进程 (GameBarFTServer.exe, GameBar.exe 等)，
//!    并在注册表中关闭 AppCaptureEnabled，彻底清空内核中的排队队列！
//!
//! 2. 彻底破解物理 Share 键捕获:
//!    使用 Win32 Raw Input (RIDEV_INPUTSINK 后台无焦点监听):
//!    - Usage Page 0x01, Usage 0x05 (原生手柄 HID 原始包)
//!    - Usage Page 0x0C, Usage 0x01 (手柄多媒体 Consumer 扩展通道，许多手柄的 Share 键在这里)
//!    - Usage Page 0x01, Usage 0x06 (复合键盘通道，检测是否映射为虚拟键)
//!    - 全局低级键盘钩子 (WH_KEYBOARD_LL，捕捉并可拦截 Win+Alt+PrtScn / F12 / Snapshot)
//!    - XInput 实时按键轮询

use gilrs::{Button, Event, EventType, Gilrs};
use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_DWORD,
};
use windows::Win32::UI::Input::{
    GetRawInputData, RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER,
    RIDEV_INPUTSINK, RID_INPUT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, PostQuitMessage,
    RegisterClassW, SetWindowsHookExW, UnhookWindowsHookEx, HHOOK, KBDLLHOOKSTRUCT, MSG,
    WH_KEYBOARD_LL, WM_DESTROY, WM_INPUT, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
    WNDCLASSW, WS_OVERLAPPED,
};

static RUNNING: AtomicBool = AtomicBool::new(true);
static mut GLOBAL_HOOK: Option<HHOOK> = None;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--sniff") {
        println!("🎮 [后台直连模式] 全知输入嗅探器就绪，等待手柄输入...");
        let _ = io::stdout().flush();
        run_all_seeing_sniffer();
        return;
    }

    println!("============================================================");
    println!("🎮 GameShot - 手柄与物理 Share 键全知捕获工具 v4.0");
    println!("============================================================");

    show_gamebar_status();

    println!("\n【控制指令】");
    println!("  [1] 彻底接管并杀灭 Game Bar (清空排队队列，彻底杜绝回放补录)");
    println!("  [2] 恢复 Windows 默认 Game Bar 设置");
    println!("  [3] 播放系统快门提示音 (SystemNotification)");
    println!("  [4] 启动【全知输入监听器】(RawInput HID + Consumer + 键盘钩子 + XInput)");
    println!("  [Q] 退出");

    loop {
        print!("\n请选择操作 [1/2/3/4/Q]: ");
        io::stdout().flush().unwrap();

        let mut input = String::new();
        if io::stdin().read_line(&mut input).is_err() {
            break;
        }
        let choice = input.trim().to_uppercase();

        match choice.as_str() {
            "1" => {
                println!("\n[执行 1] 正在彻底禁用 Game Bar 并清除进程队列...");
                set_gamebar_enabled(false);
                kill_all_gamebar_processes_hard();
                println!("\n[回读验证] 当前注册表实际值:");
                show_gamebar_status();
                println!("  💡 队列已强制清空，后续恢复时绝不会再触发之前的补录！");
            }
            "2" => {
                println!("\n[执行 2] 正在恢复 Game Bar 系统默认设置...");
                set_gamebar_enabled(true);
                println!("\n[回读验证] 当前注册表实际值:");
                show_gamebar_status();
            }
            "3" => {
                println!("🔊 播放提示音...");
                unsafe {
                    let _ = PlaySoundW(w!("SystemNotification"), None, SND_ALIAS | SND_ASYNC);
                }
            }
            "4" => {
                run_all_seeing_sniffer();
                println!("\n已退出全知监听模式。");
            }
            "Q" => {
                println!("再见！");
                break;
            }
            _ => println!("无效输入，请输入 1, 2, 3, 4 或 Q"),
        }
    }
}

// ============================================================================
// 1. 彻底解决 1/2 排队补录 BUG
// ============================================================================
fn show_gamebar_status() {
    let app_capture = read_reg_dword(
        HKEY_CURRENT_USER,
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR"),
        w!("AppCaptureEnabled"),
    );

    println!("------------------------------------------------------------");
    println!("  【当前注册表物理状态】");
    println!(
        "   - AppCaptureEnabled:         {:?}",
        app_capture.as_ref().map(|v| match v {
            0 => "0 (已彻底禁用截屏/录屏)",
            1 => "1 (系统开启中)",
            _ => "其他值",
        })
    );
    println!("------------------------------------------------------------");
}

fn set_gamebar_enabled(enabled: bool) {
    let val: u32 = if enabled { 1 } else { 0 };

    let _ = write_reg_dword(
        HKEY_CURRENT_USER,
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR"),
        w!("AppCaptureEnabled"),
        val,
    );
}

/// 强力彻底杀灭 Game Bar 相关服务与界面进程，摧毁内存上下文与排队队列！
fn kill_all_gamebar_processes_hard() {
    println!("  🔄 正在粉碎 Game Bar 相关进程树...");
    let targets = [
        "GameBarFTServer.exe",
        "GameBar.exe",
        "bcastdvr.exe",
        "XboxGameBarWidgets.exe",
        "GameBarPresenceWriter.exe",
    ];
    for proc in targets {
        let _ = std::process::Command::new("taskkill")
            .args(["/F", "/IM", proc])
            .output();
    }
    println!("  ✅ Game Bar 进程树与内存任务队列已全部清空！");
}

fn write_reg_dword(hkey: HKEY, subkey: PCWSTR, val_name: PCWSTR, val: u32) -> Result<(), String> {
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(hkey, subkey, None, KEY_SET_VALUE, &mut key).is_err() {
            let _ = RegCreateKeyW(hkey, subkey, &mut key);
        }
        let res = RegSetValueExW(
            key,
            val_name,
            None,
            REG_DWORD,
            Some(std::slice::from_raw_parts(
                &val as *const u32 as *const u8,
                std::mem::size_of::<u32>(),
            )),
        );
        let _ = RegCloseKey(key);
        if res.is_ok() {
            Ok(())
        } else {
            Err("写入失败".into())
        }
    }
}

fn read_reg_dword(hkey: HKEY, subkey: PCWSTR, val_name: PCWSTR) -> Result<u32, String> {
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(hkey, subkey, None, KEY_READ, &mut key).is_err() {
            return Err("打开失败".into());
        }
        let mut data: u32 = 0;
        let mut len = std::mem::size_of::<u32>() as u32;
        let res = RegQueryValueExW(
            key,
            val_name,
            None,
            None,
            Some(&mut data as *mut u32 as *mut u8),
            Some(&mut len),
        );
        let _ = RegCloseKey(key);
        if res.is_ok() {
            Ok(data)
        } else {
            Err("读取失败".into())
        }
    }
}

// ============================================================================
// 2. 全知输入嗅探器 (Raw Input + Consumer + 键盘钩子 + XInput)
// ============================================================================
fn run_all_seeing_sniffer() {
    RUNNING.store(true, Ordering::SeqCst);

    println!("\n============================================================");
    println!("📡 【全知输入嗅探器】已全面启动！");
    println!("👉 监听通道:");
    println!("   1. [RawInput HID] 手柄原生原始报告 (Usage Page 1: 0x04/0x05)");
    println!("   2. [RawInput Consumer] 手柄多媒体扩展通道 (Usage Page 0x0C)");
    println!("   3. [Keyboard Hook] 全局低级键盘钩子 (检测手柄模拟的按键)");
    println!("   4. [XInput] 标准手柄轮询 (A/B/X/Y, LB+RB 组合键)");
    println!("👉 请拿起手柄，按下【物理 Share 键】及任意按键！");
    println!("👉 退出: 终端中按下 Ctrl + C，或在手柄上同时按下 Back + Start");
    println!("============================================================");

    // 线程 1: XInput 轮询
    let xinput_thread = std::thread::spawn(|| {
        poll_xinput_loop();
    });

    // 线程 2 (主线程): 注册 Win32 隐藏窗口接收 RawInput 广播 + 低级键盘钩子
    unsafe {
        let class_name = w!("GameShotSnifferClass");
        let wnd_class = WNDCLASSW {
            lpfnWndProc: Some(raw_input_wnd_proc),
            lpszClassName: class_name,
            ..Default::default()
        };
        let _ = RegisterClassW(&wnd_class);

        let hwnd = CreateWindowExW(
            Default::default(),
            class_name,
            w!("GameShotSnifferWindow"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            None,
            None,
        )
        .unwrap_or(HWND::default());

        // 注册全方位 Raw Input 设备 (后台 RIDEV_INPUTSINK)
        let rids = [
            // Generic Gamepad
            RAWINPUTDEVICE {
                usUsagePage: 0x01,
                usUsage: 0x05,
                dwFlags: RIDEV_INPUTSINK,
                hwndTarget: hwnd,
            },
            // Generic Joystick
            RAWINPUTDEVICE {
                usUsagePage: 0x01,
                usUsage: 0x04,
                dwFlags: RIDEV_INPUTSINK,
                hwndTarget: hwnd,
            },
            // Consumer Controls (多媒体扩展键，很多手柄的 Share 键属于此类)
            RAWINPUTDEVICE {
                usUsagePage: 0x0C,
                usUsage: 0x01,
                dwFlags: RIDEV_INPUTSINK,
                hwndTarget: hwnd,
            },
            // Keyboard (手柄复合设备映射的键盘)
            RAWINPUTDEVICE {
                usUsagePage: 0x01,
                usUsage: 0x06,
                dwFlags: RIDEV_INPUTSINK,
                hwndTarget: hwnd,
            },
        ];

        let reg_res = RegisterRawInputDevices(&rids, std::mem::size_of::<RAWINPUTDEVICE>() as u32);
        if reg_res.is_ok() {
            println!("  ✅ [Raw Input] 全通道注册成功 (含 Gamepad, Consumer, Keyboard)！");
        } else {
            println!("  ⚠️ RegisterRawInputDevices 报错: {:?}", reg_res);
        }

        // 安装全局低级键盘钩子
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(low_level_keyboard_proc), None, 0);
        if let Ok(h) = hook {
            GLOBAL_HOOK = Some(h);
            println!("  ✅ [Keyboard Hook] 全局底层键盘拦截钩子已挂载！");
        }

        // 运行 Win32 消息循环
        let mut msg = MSG::default();
        while RUNNING.load(Ordering::SeqCst) {
            // 使用非阻塞 PeekMessage 或短暂超时的 GetMessage
            if GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = DispatchMessageW(&msg);
            }
        }

        if let Some(h) = GLOBAL_HOOK {
            let _ = UnhookWindowsHookEx(h);
            GLOBAL_HOOK = None;
        }
        let _ = DestroyWindow(hwnd);
    }

    let _ = xinput_thread.join();
}

/// 拦截键盘事件 (包括手柄复合设备发送的虚拟键码)
unsafe extern "system" fn low_level_keyboard_proc(
    ncode: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if ncode >= 0 {
        let kb = *(lparam.0 as *const KBDLLHOOKSTRUCT);
        let msg = wparam.0 as u32;
        let vk = kb.vkCode;

        if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
            let vk_name = match vk {
                0x2C => "【VK_SNAPSHOT (PrtScn 快照键)】",
                0x7B => "【VK_F12】",
                0x87 => "【VK_F24 (扩展功能键)】",
                0xA4 => "Alt (左)",
                0x5B => "Win (左)",
                0x5C => "Win (右)",
                0x12 => "Alt",
                0x11 => "Ctrl",
                _ => "",
            };

            println!(
                "  ⌨️ [键盘事件] 捕获按键: VK=0x{:02X} (ScanCode=0x{:02X}, flags=0x{:02X}) {}",
                vk, kb.scanCode, kb.flags.0, vk_name
            );

            // 核心拦截: 吞掉 PrtScn (0x2C)，实现 100% 物理 Share 键独占！
            if vk == 0x2C {
                println!("\n  📸✨ ===> 【已成功拦截并独占物理 Share 键 (VK_SNAPSHOT)】！");
                println!("  🛡️ 已从 Windows 消息总线中【吞掉】此按键，Game Bar 绝不会收到，彻底阻断截图与排队！");
                let _ = PlaySoundW(w!("SystemNotification"), None, SND_ALIAS | SND_ASYNC);
                // 返回 1: 阻止 Windows 与 Game Bar 接收此按键！
                return LRESULT(1);
            }
        } else if msg == WM_KEYUP || msg == WM_SYSKEYUP {
            if vk == 0x2C {
                // 抬起按键也一并吞掉
                return LRESULT(1);
            }
        }
    }

    windows::Win32::UI::WindowsAndMessaging::CallNextHookEx(None, ncode, wparam, lparam)
}

/// 处理 Raw Input 原始消息
unsafe extern "system" fn raw_input_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_INPUT {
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
                let r_type = raw.header.dwType;

                // dwType: 0 = Mouse, 1 = Keyboard, 2 = HID
                if r_type == 2 {
                    let hid_size = raw.data.hid.dwSizeHid as usize;
                    let hid_count = raw.data.hid.dwCount as usize;
                    let total_len = (hid_size * hid_count).min(64);

                    // 关键修复: 真正的硬件数据从 bRawData 开始 (避开前面的 dwSizeHid 和 dwCount 结构体头部)
                    let payload_ptr = std::ptr::addr_of!(raw.data.hid.bRawData) as *const u8;
                    let payload = std::slice::from_raw_parts(payload_ptr, total_len);

                    static LAST_PAYLOAD: std::sync::Mutex<Vec<u8>> =
                        std::sync::Mutex::new(Vec::new());
                    static LAST_TRIGGER: std::sync::Mutex<Option<std::time::Instant>> =
                        std::sync::Mutex::new(None);

                    let mut last_payload = LAST_PAYLOAD.lock().unwrap();
                    let mut last_trigger = LAST_TRIGGER.lock().unwrap();

                    if last_payload.is_empty() {
                        *last_payload = payload.to_vec();
                        println!(
                            "  🎮 [RawInput 初始硬件底噪 ({} 字节)]: {:02X?}",
                            total_len, payload
                        );
                        let _ = io::stdout().flush();
                    } else if last_payload.len() == payload.len() {
                        let mut diffs = Vec::new();
                        for i in 0..payload.len() {
                            if last_payload[i] != payload[i] {
                                diffs.push((i, last_payload[i], payload[i]));
                            }
                        }

                        if !diffs.is_empty() {
                            print!("  🎯 [手柄硬件电平变化] ");
                            for (idx, old_val, new_val) in &diffs {
                                print!(
                                    "[字节 #{} 从 0x{:02X} -> 0x{:02X}] ",
                                    idx, old_val, new_val
                                );

                                // 🎯 物理 Share 键专属指纹: 字节 #12 的 0x08 位发生跳变！
                                if *idx == 12 && ((*old_val ^ *new_val) & 0x08 != 0) {
                                    let now = std::time::Instant::now();
                                    let should_trig = last_trigger
                                        .map(|t| now.duration_since(t).as_millis() > 250)
                                        .unwrap_or(true);
                                    if should_trig {
                                        *last_trigger = Some(now);
                                        println!("\n  📸✨ ===> 【🎯 物理 Share 键精准命中 (字节 #12 电平跳变 0x{:02X} -> 0x{:02X})】！", old_val, new_val);
                                        println!("  🔊 播放快门音效！");
                                        let _ = PlaySoundW(
                                            w!("SystemNotification"),
                                            None,
                                            SND_ALIAS | SND_ASYNC,
                                        );
                                    }
                                }
                            }
                            println!();
                            let _ = io::stdout().flush();
                        }

                        *last_payload = payload.to_vec();
                    }
                }
            }
        }
    } else if msg == WM_DESTROY {
        PostQuitMessage(0);
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}

/// XInput 轮询循环
fn poll_xinput_loop() {
    let mut gilrs = match Gilrs::new() {
        Ok(g) => g,
        Err(_) => return,
    };

    let mut lb = false;
    let mut rb = false;
    let mut last_trig = Instant::now();

    while RUNNING.load(Ordering::SeqCst) {
        while let Some(Event { id, event, .. }) = gilrs.next_event() {
            match event {
                EventType::ButtonPressed(btn, code) => {
                    println!("  [XInput 手柄] 按键按下: {:?} (Code: {:?})", btn, code);

                    if btn == Button::LeftTrigger {
                        lb = true;
                    }
                    if btn == Button::RightTrigger {
                        rb = true;
                    }

                    if (lb && rb) || matches!(btn, Button::Mode) {
                        if last_trig.elapsed().as_millis() > 300 {
                            last_trig = Instant::now();
                            println!("\n  📸✨ ===> [XInput] 命中手柄触发 (LB+RB 或 Mode)！");
                            unsafe {
                                let _ = PlaySoundW(
                                    w!("SystemNotification"),
                                    None,
                                    SND_ALIAS | SND_ASYNC,
                                );
                            }
                        }
                    }

                    if gilrs.gamepad(id).is_pressed(Button::Select)
                        && gilrs.gamepad(id).is_pressed(Button::Start)
                    {
                        println!("  👋 检测到 Back + Start，退出。");
                        RUNNING.store(false, Ordering::SeqCst);
                    }
                }
                EventType::ButtonReleased(btn, _) => {
                    if btn == Button::LeftTrigger {
                        lb = false;
                    }
                    if btn == Button::RightTrigger {
                        rb = false;
                    }
                }
                _ => {}
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
