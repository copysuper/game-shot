//! Win32 RawInput HID 硬件报文嗅探引擎 (Xbox Share 键等物理硬件流)

use crate::context::GlobalContext;
use crate::model::{InputEvent, TriggerKey};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tracing::{debug, error, info};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT};
use windows::Win32::UI::Input::{
    GetRawInputData, RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE,
    RAWINPUTHEADER, RIDEV_INPUTSINK, RID_INPUT,
};

/// 注册 Win32 RawInput HID 设备流
pub unsafe fn register_raw_input_devices(hwnd: HWND) -> bool {
    let rids = [
        RAWINPUTDEVICE {
            usUsagePage: 0x01, // Generic Desktop Controls
            usUsage: 0x05,     // Gamepad
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: hwnd,
        },
        RAWINPUTDEVICE {
            usUsagePage: 0x0C, // Consumer Controls
            usUsage: 0x01,     // Consumer Control
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: hwnd,
        },
    ];

    let res = RegisterRawInputDevices(&rids, std::mem::size_of::<RAWINPUTDEVICE>() as u32);
    if res.is_ok() {
        info!("  ✅ [RawInput] 成功注册手柄硬件报文后台监听流 (RIDEV_INPUTSINK)");
        true
    } else {
        error!("  ❌ [RawInput] 注册手柄硬件报文监听失败: {:?}", res);
        false
    }
}

/// 处理 WM_INPUT 消息
pub unsafe fn process_raw_input_message(lparam: LPARAM, ctx: &GlobalContext) -> LRESULT {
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
            // dwType == 2 表示 HID 原始设备
            if raw.header.dwType == 2 {
                let hid_size = raw.data.hid.dwSizeHid as usize;
                let hid_count = raw.data.hid.dwCount as usize;
                let total_len = (hid_size * hid_count).min(64);

                if total_len > 0 {
                    let payload_ptr = std::ptr::addr_of!(raw.data.hid.bRawData) as *const u8;
                    let payload = std::slice::from_raw_parts(payload_ptr, total_len);
                    handle_hid_payload(ctx, payload);
                }
            }
        }
    }

    LRESULT(0)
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
                let is_xbox_share = offset == 12 && mask == 0x08;
                let name = if is_xbox_share {
                    "Xbox Share".to_string()
                } else {
                    format!("Gamepad B{}:M{:02X}", offset, mask)
                };

                let pressed_gamepad_key = TriggerKey::Gamepad {
                    name,
                    byte_offset: offset,
                    bit_mask: mask,
                    buttons: Vec::new(),
                };

                // 1. 录制模式：如果命中了专属的物理 Xbox Share 键，直接录入
                if ctx.is_recording.load(Ordering::SeqCst) && is_xbox_share {
                    ctx.is_recording.store(false, Ordering::SeqCst);
                    info!("🎯 [RawInput] 录制到专属物理手柄按键: {:?}", pressed_gamepad_key);
                    let _ = ctx.sender.send(InputEvent::KeyRecorded(pressed_gamepad_key.clone()));
                    return;
                }

                // 2. 正常模式：判断是否命中配置的目标手柄键 (如物理 Xbox Share 键)
                let target = { ctx.target_trigger.read().unwrap().clone() };
                if let TriggerKey::Gamepad { byte_offset: target_offset, bit_mask: target_mask, .. } = target {
                    if target_offset == offset && (target_mask & mask) != 0 && (target_offset == 12 || is_xbox_share) {
                        let now = Instant::now();
                        let mut last_trig = ctx.last_trigger_time.lock().unwrap();
                        let can_trig = last_trig
                            .map(|t| now.duration_since(t) > Duration::from_millis(250))
                            .unwrap_or(true);

                        if can_trig {
                            *last_trig = Some(now);
                            info!("⚡ [RawInput] 命中手柄物理截图键: {:?}", pressed_gamepad_key);
                            let _ = ctx.sender.send(InputEvent::TriggerFired(pressed_gamepad_key));
                        }
                    }
                }
            }
        }
    }
}
