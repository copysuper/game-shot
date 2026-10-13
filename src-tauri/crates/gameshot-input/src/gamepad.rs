//! Gilrs 全局手柄事件循环、多按键联动 (LB+RB) 录制与触发状态机

use crate::context::GlobalContext;
use crate::mapping::{button_sort_priority, button_to_str, is_button_in_target, str_to_button};
use crate::model::{InputEvent, TriggerKey};
use gilrs::{Button, Event, EventType, Gilrs};
use std::collections::HashSet;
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

    info!("🎮 [GamepadEngine] Gilrs 手柄引擎就绪，正在后台轮询手柄设备事件...");

    let mut held_buttons: HashSet<Button> = HashSet::new();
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
                    held_buttons.insert(btn);

                    if ctx.is_recording.load(Ordering::SeqCst) {
                        if button_to_str(btn).is_some() {
                            recording_set.insert(btn);
                            recording_last_press = Some(Instant::now());
                            recording_all_released_time = None;
                            debug!("🎮 [GamepadEngine] 录制中捕获手柄按键: {:?} (当前集合: {:?})", btn, recording_set);
                        }
                    } else {
                        check_gamepad_trigger(&ctx, &held_buttons, btn, &mut combo_fired);
                    }
                }
                EventType::ButtonReleased(btn, _) => {
                    held_buttons.remove(&btn);

                    let target = { ctx.target_trigger.read().unwrap().clone() };
                    if is_button_in_target(&target, btn) {
                        combo_fired = false;
                    }

                    if ctx.is_recording.load(Ordering::SeqCst) && !recording_set.is_empty() && held_buttons.is_empty() {
                        recording_all_released_time = Some(Instant::now());
                    }
                }
                EventType::ButtonChanged(btn, val, _) => {
                    // 应对模拟扳机键 (LT/RT) 极低开度回弹
                    if val < 0.2 && held_buttons.contains(&btn) {
                        held_buttons.remove(&btn);
                        let target = { ctx.target_trigger.read().unwrap().clone() };
                        if is_button_in_target(&target, btn) {
                            combo_fired = false;
                        }
                        if ctx.is_recording.load(Ordering::SeqCst) && !recording_set.is_empty() && held_buttons.is_empty() {
                            recording_all_released_time = Some(Instant::now());
                        }
                    }
                }
                EventType::Connected => {
                    let dev_name = gilrs.gamepad(id).name().to_string();
                    info!("🎮 [GamepadEngine] 手柄设备已连接: {}", dev_name);
                    let _ = ctx.sender.send(InputEvent::DeviceStatusChanged {
                        connected: true,
                        device_name: dev_name,
                    });
                }
                EventType::Disconnected => {
                    info!("🎮 [GamepadEngine] 手柄设备已断开连接");
                    held_buttons.clear();
                    combo_fired = false;
                    let _ = ctx.sender.send(InputEvent::DeviceStatusChanged {
                        connected: false,
                        device_name: "未连接手柄".to_string(),
                    });
                }
                _ => {}
            }
        }

        // 录制结算逻辑：
        // 1. 所有按键释放且保持空闲 300ms，完成录制
        // 2. 或按住不放超过 800ms，自动完成录制
        if ctx.is_recording.load(Ordering::SeqCst) {
            let should_finalize_released = if let Some(rel_t) = recording_all_released_time {
                rel_t.elapsed() > Duration::from_millis(180) && !recording_set.is_empty()
            } else {
                false
            };

            let should_finalize_held = if let Some(last_t) = recording_last_press {
                last_t.elapsed() > Duration::from_millis(800) && !recording_set.is_empty()
            } else {
                false
            };

            if should_finalize_released || should_finalize_held {
                finalize_gamepad_recording(
                    &ctx,
                    &mut recording_set,
                    &mut recording_last_press,
                    &mut recording_all_released_time,
                );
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

    let mut names: Vec<&'static str> = recording_set.iter().filter_map(|b| button_to_str(*b)).collect();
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
    let target = { ctx.target_trigger.read().unwrap().clone() };

    // 核心安全校验 1: 当前刚按下的按键必须属于目标快捷键集合，否则绝不触发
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
            buttons.iter().all(|b_name| {
                if let Some(btn) = str_to_button(b_name) {
                    held_buttons.contains(&btn)
                } else {
                    false
                }
            })
        } else if byte_offset == 12 && bit_mask == 0x08 {
            // Xbox 物理 Share 键由 RawInput 专门捕获，此处忽略
            false
        } else if let Some(btn) = str_to_button(name) {
            held_buttons.contains(&btn)
        } else {
            false
        };

        // 核心安全校验 2: 目标集合全部满足，且当前轮次尚未触发过 (单次上升沿触发)
        if matched && !*combo_fired {
            let now = Instant::now();
            let mut last_trig = ctx.last_trigger_time.lock().unwrap();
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
