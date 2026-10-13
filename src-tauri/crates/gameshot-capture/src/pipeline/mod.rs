//! 图像输出管线架构 (Pipeline Pattern)
//!
//! 采用策略模式与流水线架构解耦图像格式。
//! 任何新图像格式（如 Ultra HDR 单文件增益图、HDR 双轨、WebP、AVIF、JXR 等）
//! 只需实现 `ImagePipeline` 特质，即可无缝注册接入，无需修改核心截屏业务逻辑。

pub mod convert;
pub mod jpeg;
pub mod png;
pub mod ultra_hdr;

use crate::model::{HdrFormat, RawCapturedFrame, SdrFormat};
pub use convert::frame_to_rgba8;
pub use jpeg::JpegPipeline;
pub use png::PngPipeline;
pub use ultra_hdr::UltraHdrPipeline;

/// 单个编码生成的文件产物
#[derive(Clone, Debug)]
pub struct EncodedFile {
    /// 文件后缀名 (不含点，例如 "png", "jpg", "avif", "jxr")
    pub extension: &'static str,
    /// 编码后的二进制数据
    pub data: Vec<u8>,
    /// 是否为 HDR 图像
    pub is_hdr: bool,
}

/// 图像编码流水线输出结果 (支持单文件输出 或 主次双轨输出)
#[derive(Clone, Debug)]
pub struct EncodedOutput {
    /// 主输出文件 (例如 .png 或 Ultra HDR .jpg)
    pub primary: EncodedFile,
    /// 可选的伴随文件 (例如双轨模式下的伴随 SDR 预览图)
    pub secondary: Option<EncodedFile>,
}

/// 核心图像输出管线特质
pub trait ImagePipeline: Send + Sync {
    /// 格式唯一标识符 (例如 "png", "jpeg", "ultra_hdr")
    fn format_id(&self) -> &'static str;

    /// 人类友好显示名称
    fn display_name(&self) -> &'static str;

    /// 是否具备 HDR 编码能力
    fn is_hdr_capable(&self) -> bool {
        false
    }

    /// 执行帧编码流水线
    ///
    /// # 参数
    /// * `frame` - 抓屏获取的原始显存帧 (支持 SDR BGRA8 或 HDR FP16)
    /// * `quality` - 压缩质量 (1 ~ 100)
    fn process(&self, frame: &RawCapturedFrame, quality: u8) -> Result<EncodedOutput, String>;
}

/// 获取 SDR 环境下的图像处理流水线
pub fn get_sdr_pipeline(format: SdrFormat) -> Box<dyn ImagePipeline> {
    match format {
        SdrFormat::Png => Box::new(PngPipeline),
        SdrFormat::Jpeg => Box::new(JpegPipeline),
    }
}

/// 获取 HDR 环境下的原盘处理流水线
pub fn get_hdr_pipeline(format: HdrFormat) -> Box<dyn ImagePipeline> {
    match format {
        HdrFormat::UltraHdr => Box::new(UltraHdrPipeline),
        HdrFormat::Avif => {
            // 预留 AVIF 扩展槽位：目前平滑降级至 Ultra HDR 单文件，未来接入原生 10-bit AVIF 编码器
            tracing::warn!("⚠️ AVIF 正在演进中，当前平滑回退至 Ultra HDR 编码输出");
            Box::new(UltraHdrPipeline)
        }
        HdrFormat::Jxr => {
            // 预留 JXR 扩展槽位：目前平滑降级至 Ultra HDR 单文件，未来接入 Windows 原生 WIC JXR 编码器
            tracing::warn!("⚠️ JXR 正在演进中，当前平滑回退至 Ultra HDR 编码输出");
            Box::new(UltraHdrPipeline)
        }
    }
}

/// 向后兼容的快速获取流水线接口 (默认走 SDR)
pub fn get_pipeline(format: SdrFormat) -> Box<dyn ImagePipeline> {
    get_sdr_pipeline(format)
}
