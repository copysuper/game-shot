//! 标准 PNG 编码流水线

use super::convert::frame_to_rgba8;
use super::{EncodedFile, EncodedOutput, ImagePipeline};
use crate::model::RawCapturedFrame;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ColorType, ImageEncoder};
use std::io::Cursor;

/// 标准无损 PNG 图像处理流水线
#[derive(Default)]
pub struct PngPipeline;

/// 直接将已色调映射的 RGB8 像素快速编码为 PNG (供 HDR 双轨伴随预览复用)
pub fn encode_rgb8_to_png(rgb: &[u8], width: usize, height: usize) -> Result<Vec<u8>, String> {
    let mut buffer = Cursor::new(Vec::with_capacity(width * height));
    let encoder = PngEncoder::new_with_quality(&mut buffer, CompressionType::Fast, FilterType::Sub);
    encoder
        .write_image(rgb, width as u32, height as u32, ColorType::Rgb8.into())
        .map_err(|e| format!("PNG 编码失败: {:?}", e))?;
    Ok(buffer.into_inner())
}

impl ImagePipeline for PngPipeline {
    fn format_id(&self) -> &'static str {
        "png"
    }

    fn display_name(&self) -> &'static str {
        "PNG (无损标清/极速直出)"
    }

    fn process(&self, frame: &RawCapturedFrame, _quality: u8) -> Result<EncodedOutput, String> {
        let rgba = frame_to_rgba8(frame);
        let mut buffer = Cursor::new(Vec::with_capacity(frame.width * frame.height));

        let encoder =
            PngEncoder::new_with_quality(&mut buffer, CompressionType::Fast, FilterType::Sub);
        encoder
            .write_image(
                &rgba,
                frame.width as u32,
                frame.height as u32,
                ColorType::Rgba8.into(),
            )
            .map_err(|e| format!("PNG 编码失败: {:?}", e))?;

        let bytes = buffer.into_inner();
        Ok(EncodedOutput {
            primary: EncodedFile {
                extension: "png",
                data: bytes,
                is_hdr: false,
            },
            secondary: None,
        })
    }
}
