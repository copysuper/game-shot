//! Ultra HDR (Google / ISO 21496-1) 单文件增益图编码流水线
//!
//! # 架构原理
//! Ultra HDR 是当今兼容性最佳的 HDR 图像格式（广泛支持于 Android 14+、Chrome、Windows 11 Edge 等）：
//! 1. **主图像 (Primary Image)**: 标准 SDR JPEG 图像，任何不支持 HDR 的软件均可正常显示；
//! 2. **增益图 (Gain Map)**: 记录从 SDR 亮度到 HDR 峰值亮度的对数增益比率矩阵；
//! 3. **元数据封装 (XMP GContainer)**: 嵌入 Adobe/Google HDR Gainmap XMP 元数据，并在文件末尾追加增益图 JPEG；
//! 4. **双模渲染**: HDR 屏幕下自动激活增益图重构绚丽高光，SDR 屏幕下直接显示基准 SDR，完美达成单文件双模兼容。

use super::convert::{half_to_f32, linear_to_srgb};
use super::{EncodedFile, EncodedOutput, ImagePipeline};
use crate::model::{RawCapturedFrame, ScreenColorFormat};
use image::codecs::jpeg::JpegEncoder;
use image::{ColorType, ImageEncoder};
use std::io::Cursor;

/// Adobe / Google HDR Gain Map XMP 命名空间标识
const XMP_NAMESPACE_IDENTIFIER: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";

/// 增益图最大高光增强倍率 (2^3.0 = 8.0x，完美覆盖 1600+ nits 峰值高动态范围)
const GAIN_MAP_MAX_BOOST: f32 = 3.0;
/// SDR 与 HDR 亮度微小偏移量 (防止除以零)
const OFFSET_SDR: f32 = 0.015625;
const OFFSET_HDR: f32 = 0.015625;

/// Ultra HDR 单文件增益图编码流水线
#[derive(Default, Debug, Clone, Copy)]
pub struct UltraHdrPipeline;

impl ImagePipeline for UltraHdrPipeline {
    fn format_id(&self) -> &'static str {
        "ultra_hdr"
    }

    fn display_name(&self) -> &'static str {
        "Ultra HDR (.jpg 单文件兼容增益图)"
    }

    fn is_hdr_capable(&self) -> bool {
        true
    }

    fn process(&self, frame: &RawCapturedFrame, quality: u8) -> Result<EncodedOutput, String> {
        let q = quality.clamp(1, 100);

        match frame.format {
            ScreenColorFormat::SdrBgra8 => {
                // 若显示器处于 SDR 状态，则直出高质量标准 JPEG
                let rgba = super::convert::frame_to_rgba8(frame);
                let mut rgb = Vec::with_capacity(frame.width * frame.height * 3);
                for chunk in rgba.chunks_exact(4) {
                    rgb.push(chunk[0]);
                    rgb.push(chunk[1]);
                    rgb.push(chunk[2]);
                }

                let mut buffer = Cursor::new(Vec::with_capacity(rgb.len() / 3));
                let encoder = JpegEncoder::new_with_quality(&mut buffer, q);
                encoder
                    .write_image(
                        &rgb,
                        frame.width as u32,
                        frame.height as u32,
                        ColorType::Rgb8.into(),
                    )
                    .map_err(|e| format!("UltraHdr (SDR 降级) 编码失败: {:?}", e))?;

                Ok(EncodedOutput {
                    primary: EncodedFile {
                        extension: "jpg",
                        data: buffer.into_inner(),
                        is_hdr: false,
                    },
                    secondary: None,
                })
            }
            ScreenColorFormat::HdrScRgbFp16 => {
                // HDR 状态：编码基准 SDR JPEG + 生成 Gainmap JPEG + 组装 Ultra HDR
                self.encode_ultra_hdr_sc_rgb(frame, q)
            }
        }
    }
}

impl UltraHdrPipeline {
    /// 核心算法：将 16-bit 线性 FP16 显存帧编码为 Ultra HDR 单文件
    fn encode_ultra_hdr_sc_rgb(
        &self,
        frame: &RawCapturedFrame,
        quality: u8,
    ) -> Result<EncodedOutput, String> {
        let width = frame.width;
        let height = frame.height;

        let f16_slice = unsafe {
            std::slice::from_raw_parts(
                frame.data.as_ptr() as *const u16,
                frame.data.len() / 2,
            )
        };
        let row_pitch_u16 = frame.row_pitch / 2;

        // 1. 生成基准 SDR RGB 图像
        let mut base_sdr_rgb = Vec::with_capacity(width * height * 3);
        for y in 0..height {
            let row_start = y * row_pitch_u16;
            for x in 0..width {
                let i = row_start + x * 4;
                if i + 2 < f16_slice.len() {
                    let r_lin = half_to_f32(f16_slice[i]);
                    let g_lin = half_to_f32(f16_slice[i + 1]);
                    let b_lin = half_to_f32(f16_slice[i + 2]);

                    let r = (linear_to_srgb(r_lin) * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
                    let g = (linear_to_srgb(g_lin) * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
                    let b = (linear_to_srgb(b_lin) * 255.0 + 0.5).clamp(0.0, 255.0) as u8;

                    base_sdr_rgb.push(r);
                    base_sdr_rgb.push(g);
                    base_sdr_rgb.push(b);
                } else {
                    base_sdr_rgb.extend_from_slice(&[0, 0, 0]);
                }
            }
        }

        // 2. 编码主图像基准 SDR JPEG
        let mut base_jpeg_buf = Cursor::new(Vec::with_capacity(base_sdr_rgb.len() / 3));
        let encoder = JpegEncoder::new_with_quality(&mut base_jpeg_buf, quality);
        encoder
            .write_image(
                &base_sdr_rgb,
                width as u32,
                height as u32,
                ColorType::Rgb8.into(),
            )
            .map_err(|e| format!("Base SDR JPEG 编码失败: {:?}", e))?;
        let base_jpeg_bytes = base_jpeg_buf.into_inner();

        // 3. 构造 1/2 分辨率 Gain Map 灰度图像 (符合 Ultra HDR 规范建议，平衡画质与极速编码)
        let gm_w = (width / 2).max(1);
        let gm_h = (height / 2).max(1);
        let mut gainmap_luma = Vec::with_capacity(gm_w * gm_h);

        for gy in 0..gm_h {
            let src_y = (gy * 2).min(height - 1);
            let row_start = src_y * row_pitch_u16;
            for gx in 0..gm_w {
                let src_x = (gx * 2).min(width - 1);
                let i = row_start + src_x * 4;

                let (r_lin, g_lin, b_lin) = if i + 2 < f16_slice.len() {
                    (
                        half_to_f32(f16_slice[i]),
                        half_to_f32(f16_slice[i + 1]),
                        half_to_f32(f16_slice[i + 2]),
                    )
                } else {
                    (0.0, 0.0, 0.0)
                };

                // 计算 HDR 线性亮度 (ITU-R BT.709/sRGB 权重)
                let y_hdr = (0.2126 * r_lin + 0.7152 * g_lin + 0.0722 * b_lin).max(0.0);

                // 对应基准 SDR 的亮度
                let sdr_idx = (src_y * width + src_x) * 3;
                let (r_sdr, g_sdr, b_sdr) = if sdr_idx + 2 < base_sdr_rgb.len() {
                    (
                        base_sdr_rgb[sdr_idx] as f32 / 255.0,
                        base_sdr_rgb[sdr_idx + 1] as f32 / 255.0,
                        base_sdr_rgb[sdr_idx + 2] as f32 / 255.0,
                    )
                } else {
                    (0.0, 0.0, 0.0)
                };
                let y_sdr = 0.2126 * r_sdr + 0.7152 * g_sdr + 0.0722 * b_sdr;

                // 计算对数增益比率
                let ratio = (y_hdr + OFFSET_HDR) / (y_sdr + OFFSET_SDR);
                let log_ratio = ratio.log2();
                let norm_gain = (log_ratio / GAIN_MAP_MAX_BOOST).clamp(0.0, 1.0);
                let gain_byte = (norm_gain * 255.0 + 0.5) as u8;

                gainmap_luma.push(gain_byte);
            }
        }

        // 4. 编码增益图 JPEG
        let mut gm_buf = Cursor::new(Vec::with_capacity(gainmap_luma.len() / 4));
        let gm_encoder = JpegEncoder::new_with_quality(&mut gm_buf, 80);
        gm_encoder
            .write_image(
                &gainmap_luma,
                gm_w as u32,
                gm_h as u32,
                ColorType::L8.into(),
            )
            .map_err(|e| format!("Gainmap JPEG 编码失败: {:?}", e))?;
        let gm_jpeg_bytes = gm_buf.into_inner();

        // 5. 组装 Ultra HDR 复合文件 (APP1 XMP GContainer + Base JPEG + Gainmap JPEG)
        let ultra_hdr_bytes = assemble_ultra_hdr_file(&base_jpeg_bytes, &gm_jpeg_bytes)?;

        Ok(EncodedOutput {
            primary: EncodedFile {
                extension: "jpg",
                data: ultra_hdr_bytes,
                is_hdr: true,
            },
            secondary: None,
        })
    }
}

/// 将基准 JPEG 与增益图 JPEG 封包为标准 Ultra HDR 容器格式
fn assemble_ultra_hdr_file(
    base_jpeg: &[u8],
    gainmap_jpeg: &[u8],
) -> Result<Vec<u8>, String> {
    if base_jpeg.len() < 2 || base_jpeg[0] != 0xFF || base_jpeg[1] != 0xD8 {
        return Err("基准 JPEG 缺少有效的 SOI 起始标记".to_string());
    }

    // 格式化 ISO 21496-1 / Google Ultra HDR XMP GContainer 元数据
    let xmp_xml = format!(
        r#"<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="Adobe XMP Core 5.1.2"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description rdf:about="" xmlns:hdrgm="http://ns.adobe.com/hdr-gain-map/1.0/" xmlns:Container="http://ns.google.com/photos/1.0/container/" xmlns:Item="http://ns.google.com/photos/1.0/container/item/" hdrgm:Version="1.0" hdrgm:GainMapMin="0.0" hdrgm:GainMapMax="{:.1}" hdrgm:Gamma="1.0" hdrgm:OffsetSdr="{:.6}" hdrgm:OffsetHdr="{:.6}" hdrgm:HDRCapacityMin="0.0" hdrgm:HDRCapacityMax="{:.1}" hdrgm:BaseRenditionIsHDR="False"><Container:Directory><rdf:Seq><rdf:li rdf:parseType="Resource"><Item:Item Semantic="Primary" Mime="image/jpeg"/></rdf:li><rdf:li rdf:parseType="Resource"><Item:Item Semantic="GainMap" Mime="image/jpeg" Length="{}"/></rdf:li></rdf:Seq></Container:Directory></rdf:Description></rdf:RDF></x:xmpmeta>"#,
        GAIN_MAP_MAX_BOOST, OFFSET_SDR, OFFSET_HDR, GAIN_MAP_MAX_BOOST, gainmap_jpeg.len()
    );

    let payload_len = XMP_NAMESPACE_IDENTIFIER.len() + xmp_xml.len();
    if payload_len > 65533 {
        return Err("XMP 元数据长度超出单个 JPEG APP1 段上限 (64KB)".to_string());
    }
    let marker_len = (payload_len + 2) as u16;

    let mut out = Vec::with_capacity(base_jpeg.len() + payload_len + gainmap_jpeg.len() + 16);

    // 1. 写入基准 JPEG 的 SOI
    out.extend_from_slice(&[0xFF, 0xD8]);

    // 2. 写入包含 GContainer 的 APP1 标记
    out.extend_from_slice(&[0xFF, 0xE1, (marker_len >> 8) as u8, (marker_len & 0xFF) as u8]);
    out.extend_from_slice(XMP_NAMESPACE_IDENTIFIER);
    out.extend_from_slice(xmp_xml.as_bytes());

    // 3. 追加基准 JPEG 的剩余数据 (从索引 2 开始，跳过原有 SOI)
    out.extend_from_slice(&base_jpeg[2..]);

    // 4. 追加增益图 JPEG 二进制流 (由末尾 Length 指定字节截取)
    out.extend_from_slice(gainmap_jpeg);

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ultra_hdr_sdr_fallback() {
        let frame = RawCapturedFrame {
            width: 4,
            height: 4,
            format: ScreenColorFormat::SdrBgra8,
            row_pitch: 16,
            data: vec![255, 0, 0, 255].repeat(16),
        };

        let pipeline = UltraHdrPipeline;
        let out = pipeline.process(&frame, 90).unwrap();
        assert_eq!(out.primary.extension, "jpg");
        assert!(!out.primary.is_hdr);
        assert!(out.secondary.is_none());
        assert_eq!(&out.primary.data[0..2], &[0xFF, 0xD8]);
    }

    #[test]
    fn test_ultra_hdr_fp16_encoding() {
        // 构造一个具有高亮 (2.0 线性亮度 = 超过 1.0 的 HDR 高光) 的 FP16 虚拟帧
        let mut fp16_data = Vec::new();
        // 1.0 in f16 is 0x3C00, 2.0 in f16 is 0x4000
        let val_1_0 = 0x3C00u16;
        let val_2_0 = 0x4000u16;

        for _ in 0..16 {
            fp16_data.extend_from_slice(&val_2_0.to_le_bytes()); // R
            fp16_data.extend_from_slice(&val_1_0.to_le_bytes()); // G
            fp16_data.extend_from_slice(&val_1_0.to_le_bytes()); // B
            fp16_data.extend_from_slice(&val_1_0.to_le_bytes()); // A
        }

        let frame = RawCapturedFrame {
            width: 4,
            height: 4,
            format: ScreenColorFormat::HdrScRgbFp16,
            row_pitch: 32,
            data: fp16_data,
        };

        let pipeline = UltraHdrPipeline;
        let out = pipeline.process(&frame, 85).unwrap();
        assert_eq!(out.primary.extension, "jpg");
        assert!(out.primary.is_hdr);
        assert!(out.secondary.is_none());

        // 验证 JPEG 头部与 XMP 标记
        assert_eq!(&out.primary.data[0..2], &[0xFF, 0xD8]);
        assert_eq!(&out.primary.data[2..4], &[0xFF, 0xE1]);

        let s = String::from_utf8_lossy(&out.primary.data);
        assert!(s.contains("http://ns.adobe.com/hdr-gain-map/1.0/"));
        assert!(s.contains("Semantic=\"GainMap\""));

        // 验证标准解码器能够解码该图像基底
        let decoded = image::load_from_memory(&out.primary.data);
        assert!(decoded.is_ok());
    }
}
