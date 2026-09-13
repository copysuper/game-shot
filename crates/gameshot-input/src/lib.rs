//! # gameshot-input
//!
//! 专为游戏设计的底层硬件输入嗅探库。
//!
//! ## 核心能力
//! 1. 基于 Win32 RawInput (`RIDEV_INPUTSINK`) 监听 USB/蓝牙手柄原始 HID 报文；
//! 2. 毫秒级锁定 Xbox Series / 原生手柄物理 Share（分享）键与自定义背键；
//! 3. 挂载全局底层键盘钩子，支持键盘快捷键拦截；
//! 4. 提供统一的手柄/键盘快捷键多态录制与触发机制。

pub mod model;
pub mod sniffer;

pub use model::{InputEvent, TriggerKey};
pub use sniffer::InputSniffer;
