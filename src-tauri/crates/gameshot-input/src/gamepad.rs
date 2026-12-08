//! Gilrs 全局手柄事件循环、多按键联动 (LB+RB) 录制与触发状态机

use crate::context::GlobalContext;
use crate::mapping::{button_sort_priority, button_to_str, is_button_in_target, str_to_button};
use crate::model::{InputEvent, TriggerKey};
use gilrs::{Button, Event, EventType, GamepadId, Gilrs};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tracing::{debug, info, warn};

/// 运行 Gilrs 手柄事件循环
pub fn run_gilrs_loop(is_running: Arc<AtomicBool>, ctx: Arc<GlobalContext>) {
    let mut gilrs = match Gilrs::new() {
        Ok(g) => g,
        Err(e) => {
            warn!("⚠️ [GamepadEngine] 初始化 Gilrs 手柄引擎失败: {:?}", e);
            return;
        }
    };

    // 启动时同步探测当前已连接的手柄设备并上报真实状态
    if let Some((_, gp)) = gilrs.gamepads().find(|(_, gp)| gp.is_connected()) {
        let dev_name = gp.name().to_string();
        *ctx.device_status.lock().unwrap_or_else(|e| e.into_inner()) = (true, dev_name.clone());
        let _ = ctx.sender.send(InputEvent::DeviceStatusChanged {
            connected: true,
            device_name: dev_name,
        });
    }

    info!("🎮 [GamepadEngine] Gilrs 手柄引擎就绪，正在后台轮询手柄设备事件...");

    let mut held_by_pad: HashMap<GamepadId, HashSet<Button>> = HashMap::new();
    let mut recording_set: HashSet<Button> = HashSet::new();
    let mut recording_last_press: Option<Instant> = None;
    let mut recording_all_released_time: Option<Instant> = None;
    let mut combo_fired = false;

    while is_running.load(Ordering::SeqCst) {
        let mut had_event = false;

        while let Some(Event { id, event, .. }) = gilrs.next_event() {
            had_event = true;
            match event {
                EventType::ButtonPressed(btn, _) => {
                    let pad_held = held_by_pad.entry(id).or_default();
                    pad_held.insert(btn);

                    if ctx.is_recording.load(Ordering::SeqCst) {
                        if button_to_str(btn).is_some() {
                            recording_set.insert(btn);
                            recording_last_press = Some(Instant::now());
                            recording_all_released_time = None;
                            debug!("🎮 [GamepadEngine] 录制中捕获手柄按键: {:?}", btn);
                        }
                    } else {
                        check_gamepad_trigger(&ctx, pad_held, btn, &mut combo_fired);
                    }
                }
                EventType::ButtonReleased(btn, _) => {
                    let pad_held = held_by_pad.entry(id).or_default();
                    pad_held.remove(&btn);

                    let target = ctx
                        .target_trigger
                        .read()
                        .unwrap_or_else(|e| e.into_inner())
                        .clone();
                    if is_button_in_target(&target, btn) {
                        combo_fired = false;
                    }

                    if ctx.is_recording.load(Ordering::SeqCst)
                        && !recording_set.is_empty()
                        && pad_held.is_empty()
                    {
                        recording_all_released_time = Some(Instant::now());
                    }
                }
                EventType::ButtonChanged(btn, val, _) => {
                    if val < 0.2 {
                        let pad_held = held_by_pad.entry(id).or_default();
                        if pad_held.remove(&btn) {
                            let target = ctx
                                .target_trigger
                                .read()
                                .unwrap_or_else(|e| e.into_inner())
                                .clone();
                            if is_button_in_target(&target, btn) {
                                combo_fired = false;
                            }
                            if ctx.is_recording.load(Ordering::SeqCst)
                                && !recording_set.is_empty()
                                && pad_held.is_empty()
                            {
                                recording_all_released_time = Some(Instant::now());
                            }
                        }
                    }
                }
                EventType::Connected => {
                    let dev_name = gilrs.gamepad(id).name().to_string();
                    info!("🎮 [GamepadEngine] 手柄设备已连接: {}", dev_name);
                    *ctx.device_status.lock().unwrap_or_else(|e| e.into_inner()) =
                        (true, dev_name.clone());
                    let _ = ctx.sender.send(InputEvent::DeviceStatusChanged {
                        connected: true,
                        device_name: dev_name,
                    });
                }
                EventType::Disconnected => {
                    info!("🎮 [GamepadEngine] 手柄设备已断开连接: {:?}", id);
                    held_by_pad.remove(&id);
                    combo_fired = false;

                    let remaining = gilrs
                        .gamepads()
                        .find(|(other_id, gp)| *other_id != id && gp.is_connected())
                        .map(|(_, gp)| gp.name().to_string());

                    if let Some(name) = remaining {
                        *ctx.device_status.lock().unwrap_or_else(|e| e.into_inner()) =
                            (true, name.clone());
                        let _ = ctx.sender.send(InputEvent::DeviceStatusChanged {
                            connected: true,
                            device_name: name,
                        });
                    } else {
                        let disconnected_name = "未连接手柄".to_string();
                        *ctx.device_status.lock().unwrap_or_else(|e| e.into_inner()) =
                            (false, disconnected_name.clone());
                        let _ = ctx.sender.send(InputEvent::DeviceStatusChanged {
                            connected: false,
                            device_name: disconnected_name,
                        });
                    }
                }
                _ => {}
            }
        }

        // 录制结算逻辑：
        // 1. 所有按键释放且保持空闲 180ms，完成录制
        // 2. 或按住不放超过 800ms，自动完成录制
        if ctx.is_recording.load(Ordering::SeqCst) {
            let should_finalize_released = recording_all_released_time
                .map(|rel_t| rel_t.elapsed() > Duration::from_millis(180) && !recording_set.is_empty())
                .unwrap_or(false);

            let should_finalize_held = recording_last_press
                .map(|last_t| last_t.elapsed() > Duration::from_millis(800) && !recording_set.is_empty())
                .unwrap_or(false);

            if should_finalize_released || should_finalize_held {
                finalize_gamepad_recording(
                    &ctx,
                    &mut recording_set,
                    &mut recording_last_press,
                    &mut recording_all_released_time,
                );
                // 防止长按 800ms 完成录制后未松手立即误触发截屏
                combo_fired = true;
            }
        } else if !recording_set.is_empty() {
            recording_set.clear();
            recording_last_press = None;
            recording_all_released_time = None;
        }

        if !had_event {
            std::thread::sleep(Duration::from_millis(6));
        }
    }
}

fn finalize_gamepad_recording(
    ctx: &GlobalContext,
    recording_set: &mut HashSet<Button>,
    recording_last_press: &mut Option<Instant>,
    recording_all_released_time: &mut Option<Instant>,
) {
    if recording_set.is_empty() {
        return;
    }

    let mut names: Vec<&'static str> = recording_set
        .iter()
        .filter_map(|b| button_to_str(*b))
        .collect();
    recording_set.clear();
    *recording_last_press = None;
    *recording_all_released_time = None;

    if names.is_empty() {
        return;
    }

    names.sort_by_key(|n| button_sort_priority(n));
    let combo_name = names.join(" + ");
    let buttons: Vec<String> = names.into_iter().map(|s| s.to_string()).collect();

    let trigger = TriggerKey::Gamepad {
        name: combo_name,
        byte_offset: 0,
        bit_mask: 0,
        buttons,
    };

    ctx.is_recording.store(false, Ordering::SeqCst);
    info!("🎯 [GamepadEngine] 手柄组合键录制完成: {:?}", trigger);
    let _ = ctx.sender.send(InputEvent::KeyRecorded(trigger));
}

fn check_gamepad_trigger(
    ctx: &GlobalContext,
    held_buttons: &HashSet<Button>,
    just_pressed: Button,
    combo_fired: &mut bool,
) {
    let target = ctx
        .target_trigger
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone();

    if !is_button_in_target(&target, just_pressed) {
        return;
    }

    if let TriggerKey::Gamepad {
        ref buttons,
        ref name,
        byte_offset,
        bit_mask,
    } = target
    {
        let matched = if !buttons.is_empty() {
            buttons
                .iter()
                .all(|b_name| str_to_button(b_name).is_some_and(|b| held_buttons.contains(&b)))
        } else if byte_offset == 12 && bit_mask == 0x08 {
            false
        } else {
            str_to_button(name).is_some_and(|b| held_buttons.contains(&b))
        };

        if matched && !*combo_fired {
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
                *combo_fired = true;
                info!("⚡ [GamepadEngine] 命中手柄截图按键 (上升沿触发): {:?}", target);
                let _ = ctx.sender.send(InputEvent::TriggerFired(target));
            }
        }
    }
}
