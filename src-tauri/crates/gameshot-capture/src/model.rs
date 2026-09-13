use serde::{Deserialize, Serialize};

/// 屏幕色彩格式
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
    /// 映射得到的原始字节缓冲区 (SDR 为 BGRA8，HDR 为 FP16 u16 半精度浮点)
    pub data: Vec<u8>,
}

/// HDR 原图存储格式
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum HdrFormat {
    /// Windows 原生 JPEG XR (.jxr 极速硬件 SIMD 编码，< 15ms，Windows 11 HDR 原生支持，对标 Game Bar，推荐)
    #[serde(rename = "Jxr", alias = "JXR")]
    Jxr,
    /// 10-bit 真 HDR10 AVIF (现代跨平台 Web 容器)
    #[serde(rename = "Avif", alias = "AVIF")]
    Avif,
}

impl Default for HdrFormat {
    fn default() -> Self {
        HdrFormat::Jxr
    }
}

/// SDR 图像存储格式
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum SdrFormat {
    Png,
    Jpeg,
    Avif8,
}

impl Default for SdrFormat {
    fn default() -> Self {
        SdrFormat::Png
    }
}

/// HDR 截图留存策略
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum HdrSaveStrategy {
    /// 双轨保存 (10-bit HDR AVIF 原图 + AgX 色调映射 SDR 预览图)
    DualTrack,
    /// 仅保存 10-bit HDR AVIF 原图
    HdrOnly,
    /// 仅保存 AgX 色调映射 SDR 预览图
    SdrOnly,
}

impl Default for HdrSaveStrategy {
    fn default() -> Self {
        HdrSaveStrategy::DualTrack
    }
}

/// 色调映射算法
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum TonemapAlgorithm {
    /// 微软 Windows Game Bar 原生摄影色调映射 (100% 对标系统原生截图，零过曝，深邃暗部与自然高光) - 强烈推荐
    #[serde(rename = "GameBar", alias = "GAMEBAR")]
    GameBar,
    /// 现代 3A 工业级 DICE (Frostbite 寒霜引擎标准，SDR 1:1 无损纸白直通 + 软肩高光保真)
    #[serde(rename = "Dice", alias = "DICE")]
    Dice,
    /// 国际电信联盟广播级 ITU-R BT.2408 MaxRGB
    #[serde(rename = "Bt2408", alias = "BT2408")]
    Bt2408,
    /// 影视级 ACES Filmic (Narkowicz 胶片曲线)
    #[serde(rename = "Aces", alias = "ACES")]
    Aces,
    /// 现代工业级 AgX
    #[serde(rename = "AgX")]
    AgX,
    /// 经典 Reinhard
    #[serde(rename = "Reinhard")]
    Reinhard,
    /// 朴素线性截断 (Clamp)
    #[serde(rename = "Linear")]
    Linear,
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

impl Default for TonemapAlgorithm {
    fn default() -> Self {
        TonemapAlgorithm::GameBar
    }
}

