//! # gameshot-capture
//!
//! 专为高帧率游戏设计的 DXGI 显存直取、色彩空间转换与流水线编码基础设施库。
//!
//! ## 核心设计原则
//! 1. 显存直取与图像编码彻底解耦；
//! 2. 采用 Pipeline 模式，任意新图像格式（如 Ultra HDR、WebP、HDR 双轨、AVIF、JXR）均可按需实现并独立接入；
//! 3. 极速无损 PNG 直出作为高稳定性基准。

pub mod dxgi;
pub mod feedback;
pub mod model;
pub mod pipeline;

pub use dxgi::{capture_via_gdi, probe_display_info, DxgiCapturer};
pub use feedback::{play_shutter_sound, show_shutter_overlay};
pub use model::{DisplayInfo, HdrFormat, HdrMode, ImageFormat, RawCapturedFrame, ScreenColorFormat, SdrFormat};
pub use pipeline::{
    frame_to_rgba8, get_hdr_pipeline, get_pipeline, get_sdr_pipeline, EncodedFile, EncodedOutput,
    ImagePipeline, JpegPipeline, PngPipeline, UltraHdrPipeline,
};
