use serde::{Deserialize, Serialize};

/// 触发截图的快捷键模型 (多态支持：键盘全局按键 或 手柄物理按键)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "type", content = "value")]
pub enum TriggerKey {
    /// 键盘按键 (如 "F12", "PrintScreen", "Ctrl+Shift+S")
    Keyboard(String),
    /// 手柄物理按键或组合键 (如 Xbox Share 键、LB+RB 组合键)
    Gamepad {
        /// 人类可读名称 (如 "Xbox Share", "LB + RB")
        name: String,
        /// HID 原始报文中的字节偏移 (兼容原有配置与底层物理 Share 键)
        #[serde(default)]
        byte_offset: usize,
        /// 触发该按键的电平掩码 (Bit mask)
        #[serde(default)]
        bit_mask: u8,
        /// 多按键联动列表 (如 ["LB", "RB"])
        #[serde(default)]
        buttons: Vec<String>,
    },
}

impl Default for TriggerKey {
    fn default() -> Self {
        // 默认首选物理 Xbox Share 键 (原始报文 Byte 12, Bit 0x08)
        TriggerKey::Gamepad {
            name: "Xbox Share".to_string(),
            byte_offset: 12,
            bit_mask: 0x08,
            buttons: Vec::new(),
        }
    }
}

impl TriggerKey {
    /// 转换为适合 UI 展示的用户友好字符串
    pub fn display_name(&self) -> String {
        match self {
            TriggerKey::Keyboard(k) => k.clone(),
            TriggerKey::Gamepad { name, .. } => format!("🎮 {}", name),
        }
    }

    /// 构造一个标准的 F12 键盘热键
    pub fn f12() -> Self {
        TriggerKey::Keyboard("F12".to_string())
    }

    /// 构造一个标准的 PrintScreen 键盘热键
    pub fn print_screen() -> Self {
        TriggerKey::Keyboard("PrintScreen".to_string())
    }

    /// 构造标准的 Xbox 物理 Share 键
    pub fn xbox_share() -> Self {
        TriggerKey::Gamepad {
            name: "Xbox Share".to_string(),
            byte_offset: 12,
            bit_mask: 0x08,
            buttons: Vec::new(),
        }
    }

    /// 构造标准手柄组合键 (如 LB + RB)
    pub fn gamepad_combo(name: &str, buttons: Vec<&str>) -> Self {
        TriggerKey::Gamepad {
            name: name.to_string(),
            byte_offset: 0,
            bit_mask: 0,
            buttons: buttons.into_iter().map(|s| s.to_string()).collect(),
        }
    }
}

/// 输入系统向外派发的事件
#[derive(Clone, Debug)]
pub enum InputEvent {
    /// 用户按下了配置的目标截图按键
    TriggerFired(TriggerKey),
    /// 录制模式下捕获到了用户按下的按键
    KeyRecorded(TriggerKey),
    /// 录制模式下用户按下 Esc 取消了录制
    RecordingCancelled,
    /// 手柄等输入设备连接状态变化
    DeviceStatusChanged {
        connected: bool,
        device_name: String,
    },
    /// Windows 系统显示模式 (HDR / 分辨率) 发生变动
    DisplayChanged,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trigger_key_default() {
        let default_key = TriggerKey::default();
        assert_eq!(default_key.display_name(), "🎮 Xbox Share");
        if let TriggerKey::Gamepad { byte_offset, bit_mask, .. } = default_key {
            assert_eq!(byte_offset, 12);
            assert_eq!(bit_mask, 0x08);
        } else {
            panic!("Expected Gamepad variant");
        }
    }

    #[test]
    fn test_trigger_key_display_name() {
        let kb = TriggerKey::f12();
        assert_eq!(kb.display_name(), "F12");

        let prt = TriggerKey::print_screen();
        assert_eq!(prt.display_name(), "PrintScreen");

        let gp = TriggerKey::xbox_share();
        assert_eq!(gp.display_name(), "🎮 Xbox Share");
    }

    #[test]
    fn test_trigger_key_serde() {
        let kb = TriggerKey::f12();
        let json_kb = serde_json::to_string(&kb).unwrap();
        let deserialized_kb: TriggerKey = serde_json::from_str(&json_kb).unwrap();
        assert_eq!(kb, deserialized_kb);

        let gp = TriggerKey::xbox_share();
        let json_gp = serde_json::to_string(&gp).unwrap();
        let deserialized_gp: TriggerKey = serde_json::from_str(&json_gp).unwrap();
        assert_eq!(gp, deserialized_gp);

        let combo = TriggerKey::gamepad_combo("LB + RB", vec!["LB", "RB"]);
        assert_eq!(combo.display_name(), "🎮 LB + RB");
        let json_combo = serde_json::to_string(&combo).unwrap();
        let deserialized_combo: TriggerKey = serde_json::from_str(&json_combo).unwrap();
        assert_eq!(combo, deserialized_combo);
    }
}

