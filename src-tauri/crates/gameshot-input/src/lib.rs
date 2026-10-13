//! # gameshot-input
//!
//! 专为游戏设计的底层硬件输入嗅探库。
//!
//! ## 核心架构设计
//! 1. `raw_input`: Win32 RawInput (`RIDEV_INPUTSINK`) 监听 USB/蓝牙手柄原始 HID 报文，锁定 Xbox Share 等物理专属键；
//! 2. `keyboard`: Win32 全局底层键盘钩子 (`WH_KEYBOARD_LL`) 与 Windows 内核热键 (`RegisterHotKey`) 双轨监听；
//! 3. `gamepad`: 基于 Gilrs 的通用手柄多按键联动（如 LB+RB 组合键）状态机；
//! 4. `mapping`: 统一键位名称归一化、虚拟键码 (VK) 映射与组合键解析；
//! 5. `win32_window`: 隐藏后台消息窗口与消息泵；
//! 6. `sniffer`: 高内聚主协调器，暴露统一的 `InputSniffer` 接口。

pub mod context;
pub mod gamepad;
pub mod keyboard;
pub mod mapping;
pub mod model;
pub mod raw_input;
pub mod sniffer;
pub mod win32_window;

pub use mapping::{
    build_combo_string, button_to_str, is_modifier_vk, matches_keyboard_trigger,
    parse_combo_for_hotkey, str_to_button, string_to_vk, vk_to_string,
};
pub use model::{InputEvent, TriggerKey};
pub use sniffer::InputSniffer;
