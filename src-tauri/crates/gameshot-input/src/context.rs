//! 输入监听跨线程全局共享上下文

use crate::model::{InputEvent, TriggerKey};
use crossbeam_channel::Sender;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;

/// 内部全局上下文，供 Win32 回调函数与 Gilrs 循环线程协同访问
pub struct GlobalContext {
    pub sender: Sender<InputEvent>,
    pub target_trigger: Arc<RwLock<TriggerKey>>,
    pub is_recording: Arc<AtomicBool>,
    pub last_trigger_time: Mutex<Option<Instant>>,
    pub last_hid_payload: Mutex<Vec<u8>>,
}

impl GlobalContext {
    pub fn new(target_trigger: Arc<RwLock<TriggerKey>>, is_recording: Arc<AtomicBool>, sender: Sender<InputEvent>) -> Self {
        Self {
            sender,
            target_trigger,
            is_recording,
            last_trigger_time: Mutex::new(None),
            last_hid_payload: Mutex::new(Vec::new()),
        }
    }
}
