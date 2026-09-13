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
pub struct RawCapturedFrame {
    pub width: usize,
    pub height: usize,
    pub format: ScreenColorFormat,
    pub row_pitch: usize,
    /// 映射得到的原始字节缓冲区 (SDR 为 BGRA8，HDR 为 FP16 u16 半精度浮点)
    pub data: Vec<u8>,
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
    /// 现代工业级 AgX (保持纯正色彩，高光平滑滚降不偏色)
    AgX,
    /// 经典 Reinhard
    Reinhard,
    /// 朴素线性截断 (Clamp)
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
        TonemapAlgorithm::AgX
    }
}
