//! 标准 JPEG 编码流水线

use super::convert::frame_to_rgba8;
use super::{EncodedFile, EncodedOutput, ImagePipeline};
use crate::model::RawCapturedFrame;
use image::codecs::jpeg::JpegEncoder;
use image::{ColorType, ImageEncoder};
use std::io::Cursor;

/// 高质量标准 JPEG 编码流水线
#[derive(Default)]
pub struct JpegPipeline;

impl ImagePipeline for JpegPipeline {
    fn format_id(&self) -> &'static str {
        "jpeg"
    }

    fn display_name(&self) -> &'static str {
        "JPEG (高压缩比)"
    }

    fn process(&self, frame: &RawCapturedFrame, quality: u8) -> Result<EncodedOutput, String> {
        let rgba = frame_to_rgba8(frame);
        // JPEG 不包含 Alpha 通道，转换为 RGB
        let mut rgb = Vec::with_capacity(frame.width * frame.height * 3);
        for chunk in rgba.chunks_exact(4) {
            rgb.push(chunk[0]);
            rgb.push(chunk[1]);
            rgb.push(chunk[2]);
        }

        let mut buffer = Cursor::new(Vec::with_capacity(rgb.len() / 4));
        let q = quality.clamp(1, 100);
        let encoder = JpegEncoder::new_with_quality(&mut buffer, q);

        encoder
            .write_image(
                &rgb,
                frame.width as u32,
                frame.height as u32,
                ColorType::Rgb8.into(),
            )
            .map_err(|e| format!("JPEG 编码失败: {:?}", e))?;

        let bytes = buffer.into_inner();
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
