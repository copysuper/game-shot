//! 抓屏与图像核心数据模型

use serde::{Deserialize, Serialize};

/// 屏幕色彩格式 (GPU 物理显存格式)
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenColorFormat {
    /// 标准 8-bit SDR (BGRA8)
    SdrBgra8,
    /// 16-bit 线性浮点 HDR scRGB (FP16)
    HdrScRgbFp16,
}

/// 抓屏得到的原始显存映射数据
#[derive(Clone)]
pub struct RawCapturedFrame {
    pub width: usize,
    pub height: usize,
    pub format: ScreenColorFormat,
    pub row_pitch: usize,
    /// Windows HDR 模式下相对于 80 nits 基准的 SDR 白点倍率 (SDR 模式下恒为 1.0)
    pub sdr_white_scale: f32,
    /// 映射得到的原始字节缓冲区 (SDR 为 BGRA8，HDR 为 FP16 半精度浮点)
    pub data: Vec<u8>,
}

/// SDR 基础图像输出格式
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum SdrFormat {
    /// 标准无损 PNG (默认首选)
    #[serde(rename = "Png", alias = "PNG", alias = "png")]
    Png,
    /// 高质量 JPEG (紧凑体积)
    #[serde(rename = "Jpeg", alias = "JPEG", alias = "Jpg", alias = "JPG", alias = "jpg", alias = "jpeg")]
    Jpeg,
}

impl SdrFormat {
    /// 文件后缀名 (不含点)
    pub fn extension(&self) -> &'static str {
        match self {
            SdrFormat::Png => "png",
            SdrFormat::Jpeg => "jpg",
        }
    }

    /// 人类友好显示名称
    pub fn display_name(&self) -> &'static str {
        match self {
            SdrFormat::Png => "PNG (无损原生)",
            SdrFormat::Jpeg => "JPEG (紧凑体积)",
        }
    }
}

impl Default for SdrFormat {
    fn default() -> Self {
        SdrFormat::Png
    }
}

/// 向后兼容的别名 (旧代码中的 ImageFormat 等价于 SdrFormat)
pub type ImageFormat = SdrFormat;

/// HDR 环境输出规则 (Mode)
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum HdrMode {
    /// 双轨保存: HDR 原盘 + SDR 伴随预览图 (推荐)
    #[serde(rename = "DualTrack", alias = "dual_track")]
    DualTrack,
    /// 仅保留 HDR 原盘
    #[serde(rename = "HdrOnly", alias = "hdr_only")]
    HdrOnly,
    /// 仅转换为普通 SDR (忽略 HDR，按 SDR 格式降级导出)
    #[serde(rename = "SdrOnly", alias = "sdr_only")]
    SdrOnly,
}

impl Default for HdrMode {
    fn default() -> Self {
        HdrMode::DualTrack
    }
}

impl HdrMode {
    pub fn display_name(&self) -> &'static str {
        match self {
            HdrMode::DualTrack => "双轨保存 (HDR原盘 + SDR预览)",
            HdrMode::HdrOnly => "仅保留 HDR 原盘",
            HdrMode::SdrOnly => "仅转换为普通 SDR",
        }
    }
}

/// HDR 图像原盘保存格式 (Format)
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum HdrFormat {
    /// Ultra HDR 单文件增益图 (.jpg 格式，普通屏幕与 HDR 屏幕双模兼容)
    #[serde(rename = "UltraHdr", alias = "ultra_hdr", alias = "UltraHdrJpg")]
    UltraHdr,
    /// 10-bit AVIF 原盘 (预留扩展)
    #[serde(rename = "Avif", alias = "avif")]
    Avif,
    /// Windows 原生 16-bit float / 10-bit JPEG XR 原盘 (预留扩展)
    #[serde(rename = "Jxr", alias = "jxr")]
    Jxr,
}

impl Default for HdrFormat {
    fn default() -> Self {
        HdrFormat::UltraHdr
    }
}

impl HdrFormat {
    /// 文件后缀名 (不含点)
    pub fn extension(&self) -> &'static str {
        match self {
            HdrFormat::UltraHdr => "jpg",
            HdrFormat::Avif => "avif",
            HdrFormat::Jxr => "jxr",
        }
    }

    /// 人类友好显示名称
    pub fn display_name(&self) -> &'static str {
        match self {
            HdrFormat::UltraHdr => "Ultra HDR (.jpg 单文件兼容增益图)",
            HdrFormat::Avif => "AVIF (10-bit 高保真 - 预留)",
            HdrFormat::Jxr => "JPEG XR (Windows 原生标准 - 预留)",
        }
    }
}

/// 物理显示器实时硬件状态
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct DisplayInfo {
    pub is_hdr: bool,
    pub color_space: u32,
    pub color_space_name: String,
    pub bits_per_color: u32,
    pub width: u32,
    pub height: u32,
    pub monitor_name: String,
    /// Windows 系统设置的 SDR 白点亮度 (nits)，SDR 模式下默认 80
    pub sdr_white_nits: u32,
}
