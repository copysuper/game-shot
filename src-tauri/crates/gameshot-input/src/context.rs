//! 输入监听跨线程全局共享上下文

use crate::mapping::pack_keyboard_trigger;
use crate::model::{InputEvent, TriggerKey};
use crossbeam_channel::Sender;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;

/// 单个 HID 设备的隔离状态（按 Win32 `hDevice` 句柄区分）
#[derive(Default)]
pub struct HidDeviceState {
    pub last_payload: Vec<u8>,
    pub preparsed: Option<Vec<u8>>,
    pub last_consumer_usages: HashSet<u16>,
    pub last_button_usages: HashSet<u16>,
}

/// 内部全局上下文，供 Win32 回调函数与 Gilrs 循环线程协同访问
pub struct GlobalContext {
    pub sender: Sender<InputEvent>,
    pub target_trigger: Arc<RwLock<TriggerKey>>,
    /// 目标键盘快捷键的原子 bit-pack 缓存（供 WH_KEYBOARD_LL 零锁快速判定）
    pub cached_kb_trigger: AtomicU64,
    pub is_recording: Arc<AtomicBool>,
    pub last_trigger_time: Mutex<Option<Instant>>,
    pub hid_states: Mutex<HashMap<isize, HidDeviceState>>,
    pub device_status: Mutex<(bool, String)>,
}

impl GlobalContext {
    pub fn new(
        target_trigger: Arc<RwLock<TriggerKey>>,
        is_recording: Arc<AtomicBool>,
        sender: Sender<InputEvent>,
    ) -> Self {
        let packed = {
            let guard = target_trigger.read().unwrap_or_else(|e| e.into_inner());
            pack_keyboard_trigger(&guard)
        };
        Self {
            sender,
            target_trigger,
            cached_kb_trigger: AtomicU64::new(packed),
            is_recording,
            last_trigger_time: Mutex::new(None),
            hid_states: Mutex::new(HashMap::new()),
            device_status: Mutex::new((false, "未连接手柄".to_string())),
        }
    }
}
