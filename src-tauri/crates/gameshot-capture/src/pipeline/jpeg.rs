//! 标准 JPEG 编码流水线

use super::convert::frame_to_rgb8;
use super::{EncodedFile, EncodedOutput, ImagePipeline};
use crate::model::RawCapturedFrame;
use image::codecs::jpeg::JpegEncoder;
use image::{ColorType, ImageEncoder};
use std::io::Cursor;

/// 高质量标准 JPEG 编码流水线
#[derive(Default)]
pub struct JpegPipeline;

/// 直接将 RGB8 像素编码为指定质量的 JPEG 字节流
pub fn encode_rgb8_to_jpeg(
    rgb: &[u8],
    width: usize,
    height: usize,
    quality: u8,
) -> Result<Vec<u8>, String> {
    let mut buffer = Cursor::new(Vec::with_capacity(rgb.len() / 4));
    let q = quality.clamp(1, 100);
    let encoder = JpegEncoder::new_with_quality(&mut buffer, q);

    encoder
        .write_image(rgb, width as u32, height as u32, ColorType::Rgb8.into())
        .map_err(|e| format!("JPEG 编码失败: {:?}", e))?;

    Ok(buffer.into_inner())
}

impl ImagePipeline for JpegPipeline {
    fn format_id(&self) -> &'static str {
        "jpeg"
    }

    fn display_name(&self) -> &'static str {
        "JPEG (高压缩比)"
    }

    fn process(&self, frame: &RawCapturedFrame, quality: u8) -> Result<EncodedOutput, String> {
        let rgb = frame_to_rgb8(frame);
        let bytes = encode_rgb8_to_jpeg(&rgb, frame.width, frame.height, quality)?;
        Ok(EncodedOutput {
            primary: EncodedFile {
                extension: "jpg",
                data: bytes,
                is_hdr: false,
            },
            secondary: None,
        })
    }
}
