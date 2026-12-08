//! # gameshot-capture
//!
//! 专为高帧率游戏设计的 DXGI 显存直取、色彩空间转换与流水线编码基础设施库。

pub mod dxgi;
pub mod feedback;
pub mod model;
pub mod pipeline;

pub use dxgi::{capture_via_gdi, probe_display_info, DxgiCapturer};
pub use feedback::{play_shutter_sound, show_shutter_overlay};
pub use model::{
    DisplayInfo, HdrFormat, HdrMode, ImageFormat, RawCapturedFrame, ScreenColorFormat, SdrFormat,
};
pub use pipeline::{
    encode_rgb8_to_jpeg, encode_rgb8_to_png, frame_to_rgb8, frame_to_rgba8,
    frame_to_thumbnail_rgb8, get_hdr_pipeline, get_pipeline, get_sdr_pipeline, EncodedFile,
    EncodedOutput, ImagePipeline, JpegPipeline, PngPipeline, UltraHdrPipeline,
};
