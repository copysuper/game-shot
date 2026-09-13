//! 系统全局配置数据模型 (零硬编码架构基础)

use gameshot_capture::model::{HdrFormat, HdrSaveStrategy, SdrFormat, TonemapAlgorithm};
use gameshot_input::model::TriggerKey;
use serde::{Deserialize, Serialize};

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

    /// SDR 截图文件格式 (PNG, JPEG, AVIF8)
    pub sdr_format: SdrFormat,
    /// HDR 原图存储格式 (JXR 原生极速对标 Game Bar, AVIF Web 跨平台)
    #[serde(default)]
    pub hdr_format: HdrFormat,
    /// JPEG / AVIF 压缩质量 (1 ~ 100)
    pub quality: u8,
    /// HDR 截图留存策略 (双轨保存, 仅 HDR, 仅 SDR)
    pub hdr_strategy: HdrSaveStrategy,
    /// 色调映射算法 (Dice, Bt2408, Aces, AgX, Reinhard, Linear)
    pub tonemap_algorithm: TonemapAlgorithm,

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
}

impl Default for AppConfig {
    fn default() -> Self {
        // 智能获取系统“图片”或“视频”目录作为默认保存路径
        let default_dir = dirs::picture_dir()
            .map(|p| p.join("GameShot").to_string_lossy().to_string())
            .unwrap_or_else(|| "C:\\GameShot_Captures".to_string());

        Self {
            save_directory: default_dir,
            folder_organization: FolderOrganization::Flat,
            filename_template: "{game}_{date}_{time}{hdr}".to_string(),
            sdr_format: SdrFormat::Png,
            hdr_format: HdrFormat::Jxr,
            quality: 90,
            hdr_strategy: HdrSaveStrategy::DualTrack,
            tonemap_algorithm: TonemapAlgorithm::GameBar,
            feedback_sound: true,
            feedback_sound_volume: 100,
            feedback_osd: true,
            feedback_osd_duration_ms: 80,
            shortcut: TriggerKey::default(), // Xbox Share 键
            theme: "dark".to_string(),
            close_to_tray: true,
            autostart: false,
            silent_autostart: false,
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
        assert_eq!(config.filename_template, "{game}_{date}_{time}{hdr}");
        assert_eq!(config.sdr_format, SdrFormat::Png);
        assert_eq!(config.hdr_format, HdrFormat::Jxr);
        assert_eq!(config.quality, 90);
        assert_eq!(config.hdr_strategy, HdrSaveStrategy::DualTrack);
        assert_eq!(config.tonemap_algorithm, TonemapAlgorithm::GameBar);
        assert!(config.feedback_sound);
        assert!(config.feedback_osd);
        assert_eq!(config.theme, "dark");
        assert!(config.close_to_tray);
        assert!(!config.autostart);
    }

    #[test]
    fn test_app_config_serde_roundtrip() {
        let mut config = AppConfig::default();
        config.theme = "cyberpunk".to_string();
        config.folder_organization = FolderOrganization::Month;
        config.sdr_format = SdrFormat::Jpeg;
        config.quality = 95;
        config.shortcut = TriggerKey::f12();

        let json = serde_json::to_string_pretty(&config).unwrap();
        let deserialized: AppConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(config, deserialized);
    }
}

