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
    /// 映射得到的原始字节缓冲区 (SDR 为 BGRA8，HDR 为 FP16 半精度浮点)
    pub data: Vec<u8>,
}

/// 图像输出目标格式 (可扩展架构)
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageFormat {
    /// 标准无损 PNG (默认首选)
    #[serde(rename = "Png", alias = "PNG")]
    Png,
    /// 高质量 JPEG (紧凑体积)
    #[serde(rename = "Jpeg", alias = "JPEG", alias = "Jpg", alias = "JPG")]
    Jpeg,
    // 🌟 预留未来扩展格式 (扩展时仅需在此增加枚举并在 pipeline 注册实现):
    // UltraHdr,    // Google/ISO 标准 Ultra HDR (.jpg + Gainmap)
    // HdrDualTrack // 10-bit HDR (AVIF/JXR) + SDR 预览图双轨
}

impl Default for ImageFormat {
    fn default() -> Self {
        ImageFormat::Png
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
}
