//! Win32 RawInput HID 硬件报文嗅探引擎 (按设备隔离 + HidP_GetUsages 蓝牙/USB 双模解析)

use crate::context::{GlobalContext, HidDeviceState};
use crate::model::{InputEvent, TriggerKey};
use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tracing::{debug, error, info};
use windows::Win32::Devices::HumanInterfaceDevice::{
    HidP_GetCaps, HidP_GetUsages, HidP_Input, HIDP_CAPS, HIDP_STATUS_SUCCESS, PHIDP_PREPARSED_DATA,
};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT};
use windows::Win32::UI::Input::{
    GetRawInputData, GetRawInputDeviceInfoW, RegisterRawInputDevices, HRAWINPUT, RAWINPUT,
    RAWINPUTDEVICE, RAWINPUTHEADER, RIDEV_INPUTSINK, RIDI_PREPARSEDDATA, RID_INPUT,
};

/// HID Consumer Page (0x0C) Usage 0x00B2 = Record（Xbox Series 蓝牙模式物理 Share 键标准 HID 编码）
const HID_USAGE_PAGE_CONSUMER: u16 = 0x0C;
const HID_USAGE_CONSUMER_RECORD: u16 = 0x00B2;
/// HID Button Page (0x09)：通用手柄/摇杆数字按键页
const HID_USAGE_PAGE_BUTTON: u16 = 0x09;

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
            usUsagePage: 0x01, // Generic Desktop Controls
            usUsage: 0x04,     // Joystick
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: hwnd,
        },
        RAWINPUTDEVICE {
            usUsagePage: HID_USAGE_PAGE_CONSUMER, // Consumer Controls (含 BLE Xbox Share 键)
            usUsage: 0x01,
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: hwnd,
        },
    ];

    let res = RegisterRawInputDevices(&rids, std::mem::size_of::<RAWINPUTDEVICE>() as u32);
    if res.is_ok() {
        info!("  ✅ [RawInput] 成功注册手柄硬件报文后台监听流 (Gamepad/Joystick/Consumer)");
        true
    } else {
        error!("  ❌ [RawInput] 注册手柄硬件报文监听失败: {:?}", res);
        false
    }
}

/// 读取指定 RawInput 设备句柄的 HID 预解析描述符
unsafe fn fetch_preparsed_data(hdevice: HANDLE) -> Option<Vec<u8>> {
    let mut size = 0u32;
    let res = GetRawInputDeviceInfoW(Some(hdevice), RIDI_PREPARSEDDATA, None, &mut size);
    if res == u32::MAX || size == 0 {
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    let read = GetRawInputDeviceInfoW(
        Some(hdevice),
        RIDI_PREPARSEDDATA,
        Some(buf.as_mut_ptr() as *mut _),
        &mut size,
    );
    if read == u32::MAX {
        None
    } else {
        Some(buf)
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
            if raw.header.dwType == 2 {
                let hid_size = raw.data.hid.dwSizeHid as usize;
                let hid_count = raw.data.hid.dwCount as usize;
                let total_len = hid_size.saturating_mul(hid_count).min(1024);

                if hid_size > 0 && total_len >= hid_size {
                    let payload_ptr = std::ptr::addr_of!(raw.data.hid.bRawData) as *const u8;
                    let payload = std::slice::from_raw_parts(payload_ptr, total_len);
                    // 逐条拆分多联报文，确保 HidP_GetUsages 始终收到精确 dwSizeHid 长度的单帧 HID 报告
                    for report in payload.chunks_exact(hid_size) {
                        handle_hid_payload(ctx, raw.header.hDevice, report);
                    }
                }
            }
        }
    }

    LRESULT(0)
}

/// 调用 `HidP_GetUsages` 提取指定 HID Usage Page 上当前按下的全部 Usage 编号
unsafe fn query_hid_usages(
    preparsed_opt: &Option<Vec<u8>>,
    usage_page: u16,
    payload: &[u8],
) -> Option<HashSet<u16>> {
    let preparsed_bytes = preparsed_opt.as_ref()?;
    let preparsed = PHIDP_PREPARSED_DATA(preparsed_bytes.as_ptr() as isize);

    let mut caps = HIDP_CAPS::default();
    if HidP_GetCaps(preparsed, &mut caps) != HIDP_STATUS_SUCCESS {
        return None;
    }

    let mut usages = [0u16; 32];
    let mut usage_len = usages.len() as u32;
    let mut report_copy = payload.to_vec();
    let status = HidP_GetUsages(
        HidP_Input,
        usage_page,
        None,
        usages.as_mut_ptr(),
        &mut usage_len,
        preparsed,
        &mut report_copy,
    );

    if status != HIDP_STATUS_SUCCESS {
        return None;
    }

    Some(usages[..usage_len as usize].iter().copied().collect())
}

/// 检测蓝牙模式 Xbox Share 物理键 (Consumer Page 0x0C / Usage 0x00B2) 上升沿
unsafe fn detect_ble_share_press(state: &mut HidDeviceState, payload: &[u8]) -> bool {
    let Some(current) = query_hid_usages(&state.preparsed, HID_USAGE_PAGE_CONSUMER, payload) else {
        return false;
    };
    let newly_pressed = current.contains(&HID_USAGE_CONSUMER_RECORD)
        && !state.last_consumer_usages.contains(&HID_USAGE_CONSUMER_RECORD);
    state.last_consumer_usages = current;
    newly_pressed
}

/// 检测非 XInput 手柄/摇杆通用数字按键 (Button Page 0x09) 首次按下上升沿
unsafe fn detect_hid_button_press(state: &mut HidDeviceState, payload: &[u8]) -> Option<u16> {
    let Some(current) = query_hid_usages(&state.preparsed, HID_USAGE_PAGE_BUTTON, payload) else {
        return None;
    };
    let newly_pressed = current
        .iter()
        .copied()
        .filter(|u| !state.last_button_usages.contains(u))
        .min();
    state.last_button_usages = current;
    newly_pressed
}

/// 检查目标触发器是否为 Xbox 物理 Share 键（字节 12 掩码 0x08 或名称为 Xbox Share）
fn is_target_xbox_share(target: &TriggerKey) -> bool {
    matches!(
        target,
        TriggerKey::Gamepad { byte_offset: 12, bit_mask: 0x08, .. }
    )
}

fn try_fire_trigger(ctx: &GlobalContext, pressed_key: TriggerKey, log_label: &str) {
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
        info!("⚡ [RawInput] {}: {:?}", log_label, pressed_key);
        let _ = ctx.sender.send(InputEvent::TriggerFired(pressed_key));
    }
}

/// 按 `hDevice` 隔离分析手柄 HID 报文差异并触发按键判定
fn handle_hid_payload(ctx: &GlobalContext, hdevice: HANDLE, current_payload: &[u8]) {
    let dev_key = hdevice.0 as isize;

    let (ble_share_pressed, hid_button_pressed, diffs) = {
        let mut states = ctx.hid_states.lock().unwrap_or_else(|e| e.into_inner());
        let state = states.entry(dev_key).or_insert_with(|| HidDeviceState {
            last_payload: Vec::new(),
            preparsed: unsafe { fetch_preparsed_data(hdevice) },
            last_consumer_usages: HashSet::new(),
            last_button_usages: HashSet::new(),
        });

        let ble_share = unsafe { detect_ble_share_press(state, current_payload) };
        let hid_button = unsafe { detect_hid_button_press(state, current_payload) };

        if state.last_payload.is_empty() || state.last_payload.len() != current_payload.len() {
            state.last_payload = current_payload.to_vec();
            debug!(
                "🎮 [RawInput] 设备 0x{:X} 基线报文已记录 ({} 字节)",
                dev_key,
                current_payload.len()
            );
            (ble_share, hid_button, Vec::new())
        } else {
            let mut diffs = Vec::new();
            for i in 0..current_payload.len() {
                let old = state.last_payload[i];
                let new = current_payload[i];
                if old != new {
                    diffs.push((i, old, new));
                }
            }
            state.last_payload = current_payload.to_vec();
            (ble_share, hid_button, diffs)
        }
    };

    let target = ctx
        .target_trigger
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone();

    let is_recording = ctx.is_recording.load(Ordering::SeqCst);
    if is_recording && !diffs.is_empty() {
        debug!(
            "🎮 [RawInput] 录制态捕获 HID 变化 (dev=0x{:X}, ble_share={}, hid_btn={:?}, diffs={:02X?})",
            dev_key, ble_share_pressed, hid_button_pressed, diffs
        );
    }

    // A. 蓝牙模式 Xbox Share 键 (Consumer Page 0x0C / Usage 0x00B2)
    if ble_share_pressed {
        let share_key = TriggerKey::xbox_share();
        if is_recording {
            ctx.is_recording.store(false, Ordering::SeqCst);
            info!("🎯 [RawInput] 录制到蓝牙 Xbox Share 物理键");
            let _ = ctx.sender.send(InputEvent::KeyRecorded(share_key));
            return;
        }
        if is_target_xbox_share(&target) {
            try_fire_trigger(ctx, share_key, "命中蓝牙 Xbox Share 物理键");
            return;
        }
    }

    // B. USB / GIP / 通用非 XInput 手柄 HID 报文差分
    let gilrs_connected = ctx
        .device_status
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .0;
    let mut first_rising_hid_key: Option<(usize, u8)> = None;

    for (offset, old_val, new_val) in diffs {
        let xor = old_val ^ new_val;
        let pressed_bits = new_val & xor;
        if pressed_bits == 0 {
            continue;
        }

        for bit_idx in 0..8 {
            let mask = 1u8 << bit_idx;
            if (pressed_bits & mask) == 0 {
                continue;
            }

            if first_rising_hid_key.is_none() {
                first_rising_hid_key = Some((offset, mask));
            }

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

            if is_recording && is_xbox_share {
                ctx.is_recording.store(false, Ordering::SeqCst);
                info!("🎯 [RawInput] 录制到物理 Xbox Share 键: {:?}", pressed_gamepad_key);
                let _ = ctx.sender.send(InputEvent::KeyRecorded(pressed_gamepad_key));
                return;
            }

            if let TriggerKey::Gamepad {
                byte_offset: target_offset,
                bit_mask: target_mask,
                ..
            } = target
            {
                if target_mask != 0 && target_offset == offset && (target_mask & mask) != 0 {
                    try_fire_trigger(ctx, pressed_gamepad_key, "命中手柄 HID 物理截图键");
                    return;
                }
            }
        }
    }

    // C. 仅当 Gilrs 未连接 XInput 手柄时，允许通用 HID Button Page 0x09 设备独立完成录制（避免抢占 LB+RB 组合键）
    if is_recording && !gilrs_connected {
        if let (Some(btn_usage), Some((offset, mask))) = (hid_button_pressed, first_rising_hid_key) {
            let generic_key = TriggerKey::Gamepad {
                name: format!("Gamepad Button #{}", btn_usage),
                byte_offset: offset,
                bit_mask: mask,
                buttons: Vec::new(),
            };
            ctx.is_recording.store(false, Ordering::SeqCst);
            info!("🎯 [RawInput] 录制到通用 HID 手柄按键: {:?}", generic_key);
            let _ = ctx.sender.send(InputEvent::KeyRecorded(generic_key));
        }
    }
}
