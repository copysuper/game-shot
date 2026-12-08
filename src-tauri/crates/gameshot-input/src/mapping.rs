//! 按键名称映射、字符串标准化与组合键解析算法

use crate::model::TriggerKey;
use gilrs::Button;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
};

/// 将 gilrs::Button 转换为标准缩写名称
pub fn button_to_str(btn: Button) -> Option<&'static str> {
    match btn {
        Button::LeftTrigger => Some("LB"),
        Button::RightTrigger => Some("RB"),
        Button::LeftTrigger2 => Some("LT"),
        Button::RightTrigger2 => Some("RT"),
        Button::South => Some("A"),
        Button::East => Some("B"),
        Button::West => Some("X"),
        Button::North => Some("Y"),
        Button::Select => Some("Back"),
        Button::Start => Some("Start"),
        Button::Mode => Some("Guide"),
        Button::LeftThumb => Some("L3"),
        Button::RightThumb => Some("R3"),
        Button::DPadUp => Some("DPadUp"),
        Button::DPadDown => Some("DPadDown"),
        Button::DPadLeft => Some("DPadLeft"),
        Button::DPadRight => Some("DPadRight"),
        _ => None,
    }
}

/// 将名称反向映射为 gilrs::Button
pub fn str_to_button(s: &str) -> Option<Button> {
    match s.trim().to_uppercase().as_str() {
        "LB" | "L1" => Some(Button::LeftTrigger),
        "RB" | "R1" => Some(Button::RightTrigger),
        "LT" | "L2" => Some(Button::LeftTrigger2),
        "RT" | "R2" => Some(Button::RightTrigger2),
        "A" | "CROSS" => Some(Button::South),
        "B" | "CIRCLE" => Some(Button::East),
        "X" | "SQUARE" => Some(Button::West),
        "Y" | "TRIANGLE" => Some(Button::North),
        "BACK" | "SELECT" | "VIEW" => Some(Button::Select),
        "START" | "MENU" | "OPTIONS" => Some(Button::Start),
        "GUIDE" | "MODE" | "HOME" | "PS" => Some(Button::Mode),
        "L3" | "LS" => Some(Button::LeftThumb),
        "R3" | "RS" => Some(Button::RightThumb),
        "DPADUP" | "DPAD_UP" | "UP" => Some(Button::DPadUp),
        "DPADDOWN" | "DPAD_DOWN" | "DOWN" => Some(Button::DPadDown),
        "DPADLEFT" | "DPAD_LEFT" | "LEFT" => Some(Button::DPadLeft),
        "DPADRIGHT" | "DPAD_RIGHT" | "RIGHT" => Some(Button::DPadRight),
        _ => None,
    }
}

/// 手柄按键组装时的自然排序优先级 (肩键在前，常规按键在后)
pub fn button_sort_priority(name: &str) -> u32 {
    match name {
        "LB" => 1,
        "RB" => 2,
        "LT" => 3,
        "RT" => 4,
        "A" => 10,
        "B" => 11,
        "X" => 12,
        "Y" => 13,
        "Back" => 20,
        "Start" => 21,
        "Guide" => 22,
        "L3" => 30,
        "R3" => 31,
        "DPadUp" => 40,
        "DPadDown" => 41,
        "DPadLeft" => 42,
        "DPadRight" => 43,
        _ => 99,
    }
}

/// 检查给定物理手柄按键是否属于目标快捷键集合
pub fn is_button_in_target(target: &TriggerKey, btn: Button) -> bool {
    match target {
        TriggerKey::Gamepad {
            buttons,
            name,
            byte_offset,
            bit_mask,
        } => {
            if !buttons.is_empty() {
                buttons.iter().any(|b_name| str_to_button(b_name) == Some(btn))
            } else if *byte_offset == 12 && *bit_mask == 0x08 {
                false
            } else if let Some(target_btn) = str_to_button(name) {
                target_btn == btn
            } else {
                false
            }
        }
        _ => false,
    }
}

/// 将 Windows 虚拟键码转换为人类可读名称
pub fn vk_to_string(vk: u32) -> Option<String> {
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
        0x14 => "CapsLock",
        0x90 => "NumLock",
        0x5D => "Apps",
        0xE2 => "Oem102",
        0xA6 => "BrowserBack",
        0xA7 => "BrowserForward",
        0xA8 => "BrowserRefresh",
        0xA9 => "BrowserStop",
        0xAA => "BrowserSearch",
        0xAB => "BrowserFavorites",
        0xAC => "BrowserHome",
        0xAD => "VolumeMute",
        0xAE => "VolumeDown",
        0xAF => "VolumeUp",
        0xB0 => "MediaNext",
        0xB1 => "MediaPrev",
        0xB2 => "MediaStop",
        0xB3 => "MediaPlayPause",
        0xB4 => "LaunchMail",
        0xB5 => "LaunchMedia",
        0xB6 => "LaunchApp1",
        0xB7 => "LaunchApp2",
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

/// 将按键名称反向解析为 Windows 虚拟键码 (VK)
pub fn string_to_vk(name: &str) -> Option<u32> {
    match name.trim().to_uppercase().as_str() {
        "PRINTSCREEN" | "PRTSC" | "SNAPSHOT" => Some(0x2C),
        "PAUSE" => Some(0x13),
        "SCROLLLOCK" => Some(0x91),
        "INSERT" | "INS" => Some(0x2D),
        "DELETE" | "DEL" => Some(0x2E),
        "HOME" => Some(0x24),
        "END" => Some(0x23),
        "PAGEUP" | "PGUP" => Some(0x21),
        "PAGEDOWN" | "PGDN" => Some(0x22),
        "ARROWLEFT" | "LEFT" => Some(0x25),
        "ARROWUP" | "UP" => Some(0x26),
        "ARROWRIGHT" | "RIGHT" => Some(0x27),
        "ARROWDOWN" | "DOWN" => Some(0x28),
        "SPACE" => Some(0x20),
        "ENTER" | "RETURN" => Some(0x0D),
        "TAB" => Some(0x09),
        "ESCAPE" | "ESC" => Some(0x1B),
        "BACKSPACE" => Some(0x08),
        "CAPSLOCK" => Some(0x14),
        "NUMLOCK" => Some(0x90),
        "APPS" | "CONTEXTMENU" => Some(0x5D),
        "OEM102" => Some(0xE2),
        "BROWSERBACK" => Some(0xA6),
        "BROWSERFORWARD" => Some(0xA7),
        "BROWSERREFRESH" => Some(0xA8),
        "BROWSERSTOP" => Some(0xA9),
        "BROWSERSEARCH" => Some(0xAA),
        "BROWSERFAVORITES" => Some(0xAB),
        "BROWSERHOME" => Some(0xAC),
        "VOLUMEMUTE" => Some(0xAD),
        "VOLUMEDOWN" => Some(0xAE),
        "VOLUMEUP" => Some(0xAF),
        "MEDIANEXT" => Some(0xB0),
        "MEDIAPREV" => Some(0xB1),
        "MEDIASTOP" => Some(0xB2),
        "MEDIAPLAYPAUSE" => Some(0xB3),
        "LAUNCHMAIL" => Some(0xB4),
        "LAUNCHMEDIA" => Some(0xB5),
        "LAUNCHAPP1" => Some(0xB6),
        "LAUNCHAPP2" => Some(0xB7),
        "NUMMULTIPLY" => Some(0x6A),
        "NUMADD" => Some(0x6B),
        "NUMSUBTRACT" => Some(0x6D),
        "NUMDECIMAL" => Some(0x6E),
        "NUMDIVIDE" => Some(0x6F),
        s if s.starts_with('F') && s[1..].parse::<u32>().is_ok() => {
            let num: u32 = s[1..].parse().unwrap();
            if (1..=24).contains(&num) {
                Some(0x70 + num - 1)
            } else {
                None
            }
        }
        s if s.starts_with("NUM") && s[3..].parse::<u32>().is_ok() => {
            let num: u32 = s[3..].parse().unwrap();
            if num <= 9 {
                Some(0x60 + num)
            } else {
                None
            }
        }
        s if s.len() == 1 => {
            let c = s.chars().next().unwrap();
            if c.is_ascii_alphanumeric() {
                Some(c.to_ascii_uppercase() as u32)
            } else {
                match c {
                    ';' => Some(0xBA),
                    '=' => Some(0xBB),
                    ',' => Some(0xBC),
                    '-' => Some(0xBD),
                    '.' => Some(0xBE),
                    '/' => Some(0xBF),
                    '`' => Some(0xC0),
                    '[' => Some(0xDB),
                    '\\' => Some(0xDC),
                    ']' => Some(0xDD),
                    '\'' => Some(0xDE),
                    _ => None,
                }
            }
        }
        _ => None,
    }
}

/// 将组合键字符串 (如 "Ctrl+Insert", "Ctrl+PrintScreen", "F11") 解析为 Windows RegisterHotKey 参数
pub fn parse_combo_for_hotkey(combo: &str) -> Option<(HOT_KEY_MODIFIERS, u32)> {
    let parts: Vec<&str> = combo.split('+').map(|s| s.trim()).collect();
    let mut mods = HOT_KEY_MODIFIERS(0);
    let mut vk = None;

    for part in parts {
        match part.to_uppercase().as_str() {
            "CTRL" | "CONTROL" => mods |= MOD_CONTROL,
            "ALT" | "MENU" => mods |= MOD_ALT,
            "SHIFT" => mods |= MOD_SHIFT,
            "WIN" | "WINDOWS" | "SUPER" => mods |= MOD_WIN,
            other => {
                if let Some(v) = string_to_vk(other) {
                    vk = Some(v);
                }
            }
        }
    }

    vk.map(|v| (mods | MOD_NOREPEAT, v))
}

pub const MOD_BIT_CTRL: u8 = 1 << 0;
pub const MOD_BIT_ALT: u8 = 1 << 1;
pub const MOD_BIT_SHIFT: u8 = 1 << 2;
pub const MOD_BIT_WIN: u8 = 1 << 3;

/// 判断组合键是否包含修饰键（仅带修饰键的组合键才注册 RegisterHotKey，避免单键如 F12 吞掉游戏按键）
pub fn should_register_system_hotkey(combo: &str) -> bool {
    combo.split('+').any(|part| {
        matches!(
            part.trim().to_uppercase().as_str(),
            "CTRL" | "CONTROL" | "ALT" | "MENU" | "SHIFT" | "WIN" | "WINDOWS" | "SUPER"
        )
    })
}

/// 将键盘触发器紧凑编码为 64-bit 原子值（供 WH_KEYBOARD_LL 零锁 O(1) 快速判定）
///
/// 布局：bit 63 = 有效标志位；bits 32..36 = 修饰键掩码；bits 0..32 = 虚拟键码 (VK)
pub fn pack_keyboard_trigger(trigger: &TriggerKey) -> u64 {
    let TriggerKey::Keyboard(ref combo) = trigger else {
        return 0;
    };
    let mut mod_mask: u8 = 0;
    let mut vk: Option<u32> = None;
    for part in combo.split('+').map(|s| s.trim()) {
        match part.to_uppercase().as_str() {
            "CTRL" | "CONTROL" => mod_mask |= MOD_BIT_CTRL,
            "ALT" | "MENU" => mod_mask |= MOD_BIT_ALT,
            "SHIFT" => mod_mask |= MOD_BIT_SHIFT,
            "WIN" | "WINDOWS" | "SUPER" => mod_mask |= MOD_BIT_WIN,
            other => {
                if let Some(v) = string_to_vk(other) {
                    vk = Some(v);
                }
            }
        }
    }
    match vk {
        Some(v) => (1u64 << 63) | ((mod_mask as u64) << 32) | (v as u64),
        None => 0,
    }
}

/// 解包 64-bit 键盘触发器缓存为 `(mod_mask, vk)`
#[inline(always)]
pub fn unpack_keyboard_trigger(packed: u64) -> Option<(u8, u32)> {
    if (packed >> 63) == 0 {
        return None;
    }
    let mods = ((packed >> 32) & 0x0F) as u8;
    let vk = (packed & 0xFFFF_FFFF) as u32;
    Some((mods, vk))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_matches_keyboard_trigger() {
        assert!(matches_keyboard_trigger("F12", "F12"));
        assert!(matches_keyboard_trigger("f12", "F12"));
        assert!(matches_keyboard_trigger("PrintScreen", "PrintScreen"));
        assert!(matches_keyboard_trigger("Ctrl+Shift+S", "Shift+Ctrl+S"));
        assert!(matches_keyboard_trigger("ctrl+alt+a", "Ctrl+Alt+A"));
        assert!(!matches_keyboard_trigger("Ctrl+Shift+S", "Ctrl+S"));
    }

    #[test]
    fn test_build_combo_string() {
        assert_eq!(build_combo_string(true, false, true, false, "S"), "Ctrl+Shift+S");
        assert_eq!(build_combo_string(false, false, false, false, "F12"), "F12");
    }

    #[test]
    fn test_gamepad_button_mapping() {
        assert_eq!(button_to_str(Button::LeftTrigger), Some("LB"));
        assert_eq!(button_to_str(Button::RightTrigger), Some("RB"));
        assert_eq!(str_to_button("LB"), Some(Button::LeftTrigger));
        assert_eq!(str_to_button("rb"), Some(Button::RightTrigger));
    }

    #[test]
    fn test_parse_combo_for_hotkey() {
        let (mods, vk) = parse_combo_for_hotkey("Ctrl+PrintScreen").unwrap();
        assert_eq!(vk, 0x2C);
        assert!((mods.0 & MOD_CONTROL.0) != 0);

        let (_, vk_f11) = parse_combo_for_hotkey("F11").unwrap();
        assert_eq!(vk_f11, 0x7A);
    }

    #[test]
    fn test_numpad_and_packed_trigger() {
        assert_eq!(string_to_vk("NumMultiply"), Some(0x6A));
        assert_eq!(string_to_vk("NumDivide"), Some(0x6F));

        let kb = TriggerKey::Keyboard("Ctrl+Shift+S".to_string());
        let packed = pack_keyboard_trigger(&kb);
        let (mods, vk) = unpack_keyboard_trigger(packed).unwrap();
        assert_eq!(mods, MOD_BIT_CTRL | MOD_BIT_SHIFT);
        assert_eq!(vk, b'S' as u32);

        assert_eq!(unpack_keyboard_trigger(pack_keyboard_trigger(&TriggerKey::xbox_share())), None);
        assert!(!should_register_system_hotkey("F12"));
        assert!(should_register_system_hotkey("Ctrl+Shift+S"));
    }

    #[test]
    fn test_extended_vk_roundtrip() {
        let extended_vks = [
            0x14u32, 0x90, 0x5D, 0xE2, 0xA6, 0xA7, 0xA8, 0xA9, 0xAA, 0xAB, 0xAC, 0xAD, 0xAE, 0xAF,
            0xB0, 0xB1, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7,
        ];
        for vk in extended_vks {
            let name = vk_to_string(vk).expect("vk_to_string should map vk");
            assert_eq!(string_to_vk(&name), Some(vk), "roundtrip failed for {name}");
        }
        assert_eq!(string_to_vk("ContextMenu"), Some(0x5D));
    }
}
