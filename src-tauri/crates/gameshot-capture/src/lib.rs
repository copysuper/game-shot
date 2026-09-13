//! # gameshot-capture
//!
//! 专为高帧率游戏设计的 DXGI 显存直取、色彩科学与图像编码基础设施库。
//!
//! ## 核心能力
//! 1. 基于 DXGI Desktop Duplication API (DDA) 显存直取 (延迟 < 0.4ms)；
//! 2. 自动识别 SDR (BGRA8) 与 HDR (FP16 scRGB) 色彩空间；
//! 3. 纯 Rust 内联实现的工业级 AgX 色调映射算法；
//! 4. 10-bit 真 HDR AVIF 编码器 (带 CICP 9/16/9 与 1000 nits 元数据注入)；
//! 5. 零焦点前台微光 OSD 闪烁窗口与异步快门声音反馈。

pub mod dxgi;
pub mod encoder;
pub mod feedback;
pub mod model;
pub mod tonemap;

pub use dxgi::{capture_via_gdi, probe_display_info, DxgiCapturer};
pub use encoder::{encode_hdr_avif, encode_hdr_jxr, encode_sdr_image};
pub use feedback::{play_shutter_sound, show_shutter_overlay};
pub use model::{
    DisplayInfo, HdrFormat, HdrSaveStrategy, RawCapturedFrame, ScreenColorFormat, SdrFormat,
    TonemapAlgorithm,
};
pub use tonemap::{half_to_f32, swizzle_bgra_to_rgba, tonemap_pixel};
