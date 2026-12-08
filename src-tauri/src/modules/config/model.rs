//! 系统全局配置数据模型 (零硬编码架构基础)

use gameshot_capture::model::{HdrFormat, HdrMode, SdrFormat};
use gameshot_input::model::TriggerKey;
use serde::{Deserialize, Serialize};

fn default_sdr_format() -> SdrFormat {
    SdrFormat::Png
}

fn default_hdr_mode() -> HdrMode {
    HdrMode::DualTrack
}

fn default_hdr_format() -> HdrFormat {
    HdrFormat::UltraHdr
}

fn default_gallery_auto_refresh() -> bool {
    true
}

fn default_gallery_refresh_interval_secs() -> u32 {
    5
}

fn default_auto_check_update() -> bool {
    true
}

/// 应用自动更新通道
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum UpdateChannel {
    /// 稳定版通道 (仅追踪正式 Release)
    #[default]
    Stable,
    /// 测试版通道 (追踪含 beta / rc 的最新 Prerelease 或正式版)
    Prerelease,
}

/// 文件夹归档方式
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderOrganization {
    /// 平铺保存至截图根目录
    Flat,
    /// 按月份自动归档 (例如: "2026-09/")
    Month,
    /// 按前台游戏进程名自动归档 (例如: "Cyberpunk2077/")
    Game,
}

impl Default for FolderOrganization {
    fn default() -> Self {
        FolderOrganization::Flat
    }
}

/// 应用程序全局配置
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct AppConfig {
    /// 截图保存根目录路径
    pub save_directory: String,
    /// 子文件夹归档策略
    pub folder_organization: FolderOrganization,
    /// 文件名命名模版 (支持 {game}, {date}, {time}, {timestamp}, {seq}, {hdr})
    pub filename_template: String,

    /// SDR 基础图像输出格式 (Png, Jpeg; 别名支持平滑迁移老配置的 image_format)
    #[serde(default = "default_sdr_format", alias = "image_format")]
    pub sdr_format: SdrFormat,

    /// HDR 环境输出规则 (DualTrack 双轨, HdrOnly 仅原盘, SdrOnly 仅SDR)
    #[serde(default = "default_hdr_mode")]
    pub hdr_mode: HdrMode,

    /// HDR 原盘保存格式 (UltraHdr 单文件增益图, 预留 Avif, Jxr)
    #[serde(default = "default_hdr_format")]
    pub hdr_format: HdrFormat,

    /// 压缩质量 (1 ~ 100)
    pub quality: u8,

    /// 是否开启系统快门提示音
    pub feedback_sound: bool,
    /// 快门音量大小 (0 ~ 100)
    pub feedback_sound_volume: u8,
    /// 是否开启全屏零焦点微光闪烁反馈
    pub feedback_osd: bool,
    /// 微光 OSD 闪烁持续毫秒数 (如 40, 80, 120)
    pub feedback_osd_duration_ms: u64,

    /// 统一截图触发按键 (手柄物理按键 或 键盘全局按键)
    pub shortcut: TriggerKey,

    /// 主题标识符 ("dark", "light", "system", "cyberpunk", "nord")
    pub theme: String,
    /// 关闭主窗口时是否最小化到系统托盘
    pub close_to_tray: bool,
    /// 是否开机自启动
    pub autostart: bool,
    /// 开机自启动时是否静默常驻托盘 (不主动弹出主窗口)
    pub silent_autostart: bool,

    /// 相册图库是否开启定时自动刷新
    #[serde(default = "default_gallery_auto_refresh")]
    pub gallery_auto_refresh: bool,
    /// 相册自动刷新轮询间隔 (秒)
    #[serde(default = "default_gallery_refresh_interval_secs")]
    pub gallery_refresh_interval_secs: u32,

    /// 启动时是否自动检查应用更新
    #[serde(default = "default_auto_check_update")]
    pub auto_check_update: bool,
    /// 更新订阅通道 (Stable 稳定版 / Prerelease 测试版)
    #[serde(default)]
    pub update_channel: UpdateChannel,
    /// 用户主动选择跳过的版本号 (例如 "0.2.0")
    #[serde(default)]
    pub ignored_version: Option<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        let default_dir = dirs::picture_dir()
            .map(|p| p.join("GameShot").to_string_lossy().to_string())
            .unwrap_or_else(|| "C:\\GameShot_Captures".to_string());

        Self {
            save_directory: default_dir,
            folder_organization: FolderOrganization::Flat,
            filename_template: "{game}_{date}_{time}_{hdr}".to_string(),
            sdr_format: SdrFormat::Png,
            hdr_mode: HdrMode::DualTrack,
            hdr_format: HdrFormat::UltraHdr,
            quality: 90,
            feedback_sound: true,
            feedback_sound_volume: 100,
            feedback_osd: true,
            feedback_osd_duration_ms: 80,
            shortcut: TriggerKey::default(), // Xbox Share 键
            theme: "dark".to_string(),
            close_to_tray: true,
            autostart: false,
            silent_autostart: false,
            gallery_auto_refresh: true,
            gallery_refresh_interval_secs: 5,
            auto_check_update: true,
            update_channel: UpdateChannel::Stable,
            ignored_version: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_app_config_default() {
        let config = AppConfig::default();
        assert_eq!(config.folder_organization, FolderOrganization::Flat);
        assert_eq!(config.filename_template, "{game}_{date}_{time}_{hdr}");
        assert_eq!(config.sdr_format, SdrFormat::Png);
        assert_eq!(config.hdr_mode, HdrMode::DualTrack);
        assert_eq!(config.hdr_format, HdrFormat::UltraHdr);
        assert_eq!(config.quality, 90);
        assert!(config.feedback_sound);
        assert!(config.feedback_osd);
        assert_eq!(config.theme, "dark");
        assert!(config.close_to_tray);
        assert!(!config.autostart);
        assert!(config.gallery_auto_refresh);
        assert_eq!(config.gallery_refresh_interval_secs, 5);
        assert!(config.auto_check_update);
        assert_eq!(config.update_channel, UpdateChannel::Stable);
        assert_eq!(config.ignored_version, None);
    }

    #[test]
    fn test_app_config_serde_roundtrip() {
        let mut config = AppConfig::default();
        config.theme = "cyberpunk".to_string();
        config.folder_organization = FolderOrganization::Month;
        config.sdr_format = SdrFormat::Jpeg;
        config.hdr_mode = HdrMode::HdrOnly;
        config.hdr_format = HdrFormat::UltraHdr;
        config.quality = 95;
        config.shortcut = TriggerKey::f12();
        config.auto_check_update = false;
        config.update_channel = UpdateChannel::Prerelease;
        config.ignored_version = Some("0.2.0-beta.1".to_string());

        let json = serde_json::to_string_pretty(&config).unwrap();
        let deserialized: AppConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(config, deserialized);
    }

    #[test]
    fn test_app_config_backward_compatibility() {
        // 模拟升级前的老版本配置 (包含 image_format，缺少 sdr_format/hdr_mode/hdr_format)
        let legacy_json = r#"{
            "save_directory": "C:\\Captures",
            "folder_organization": "Flat",
            "filename_template": "{game}_{date}",
            "image_format": "Jpeg",
            "quality": 85,
            "feedback_sound": true,
            "feedback_sound_volume": 100,
            "feedback_osd": true,
            "feedback_osd_duration_ms": 80,
            "shortcut": {
                "type": "Keyboard",
                "value": "F12"
            },
            "theme": "dark",
            "close_to_tray": true,
            "autostart": false,
            "silent_autostart": false
        }"#;

        let cfg: AppConfig = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(cfg.sdr_format, SdrFormat::Jpeg);
        assert_eq!(cfg.hdr_mode, HdrMode::DualTrack);
        assert_eq!(cfg.hdr_format, HdrFormat::UltraHdr);
        assert!(cfg.gallery_auto_refresh);
        assert_eq!(cfg.gallery_refresh_interval_secs, 5);
        assert!(cfg.auto_check_update);
        assert_eq!(cfg.update_channel, UpdateChannel::Stable);
        assert_eq!(cfg.ignored_version, None);
    }
}
