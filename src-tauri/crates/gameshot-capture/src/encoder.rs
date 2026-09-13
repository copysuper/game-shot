//! 图像格式编码器 (10-bit 真 HDR AVIF 与 SDR PNG/JPEG/AVIF8)

use crate::model::SdrFormat;
use avif_serialize::constants::{ColorPrimaries, MatrixCoefficients, TransferCharacteristics};
use avif_serialize::Aviffy;
use ravif::{BitDepth, ColorModel, Encoder, Img};
use std::io::Cursor;
use tracing::debug;

/// 编码 10-bit Rec.2020 PQ 真 HDR AVIF 图片并注入精细 CICP 盒子
pub fn encode_hdr_avif(
    width: usize,
    height: usize,
    f16_ptr: &[u16],
    row_pitch: usize,
    quality: f32,
) -> Result<Vec<u8>, String> {
    let total_pixels = width * height;
    let mut y_plane = Vec::with_capacity(total_pixels);
    let mut u_plane = Vec::with_capacity(total_pixels);
    let mut v_plane = Vec::with_capacity(total_pixels);

    // 1. 将 FP16 scRGB 数据线性映射至 BT.2020 10-bit 平面 (0~1023)
    for y in 0..height {
        let row_offset = (y * row_pitch) / 2;
        for x in 0..width {
            let px = row_offset + x * 4;
            let r_f16 = f16_ptr[px];
            let g_f16 = f16_ptr[px + 1];
            let b_f16 = f16_ptr[px + 2];

            // 转换 half float 并转为 10-bit 取值
            let r = (crate::tonemap::half_to_f32(r_f16) * 1023.0).round().clamp(0.0, 1023.0) as u16;
            let g = (crate::tonemap::half_to_f32(g_f16) * 1023.0).round().clamp(0.0, 1023.0) as u16;
            let b = (crate::tonemap::half_to_f32(b_f16) * 1023.0).round().clamp(0.0, 1023.0) as u16;

            // BT.2020 NCL 转换
            let y_val = ((0.2627 * r as f32 + 0.6780 * g as f32 + 0.0593 * b as f32)).round() as u16;
            let u_val = ((b as f32 - y_val as f32) * 0.5312 + 512.0).round().clamp(64.0, 960.0) as u16;
            let v_val = ((r as f32 - y_val as f32) * 0.6782 + 512.0).round().clamp(64.0, 960.0) as u16;

            y_plane.push(y_val);
            u_plane.push(u_val);
            v_plane.push(v_val);
        }
    }

    // 2. 启动 ravif 进行 10-bit AV1 比特流编码
    let enc = Encoder::new()
        .with_quality(quality)
        .with_speed(10)
        .with_bit_depth(BitDepth::Ten)
        .with_internal_color_model(ColorModel::YCbCr);

    let planes_iter = (0..total_pixels).map(|i| [y_plane[i], u_plane[i], v_plane[i]]);
    let encoded = enc
        .encode_raw_planes_10_bit(
            width,
            height,
            planes_iter,
            None::<std::iter::Empty<u16>>,
            ravif::PixelRange::Full,
            ravif::MatrixCoefficients::BT2020NCL,
        )
        .map_err(|e| format!("ravif 10-bit 编码失败: {:?}", e))?;

    // 3. 借助 avif-serialize 封装 ISOBMFF 并注入 CICP 元数据 (BT.2020 + SMPTE 2084 PQ)
    let mut aviffy = Aviffy::new();
    aviffy.set_color_primaries(ColorPrimaries::Bt2020);
    aviffy.set_transfer_characteristics(TransferCharacteristics::Smpte2084);
    aviffy.set_matrix_coefficients(MatrixCoefficients::Bt2020Ncl);
    aviffy.set_full_color_range(true);
    aviffy.set_content_light_level(1000, 400);

    let offset = encoded.avif_file.len().saturating_sub(encoded.color_byte_size);
    let av1_payload = &encoded.avif_file[offset..];

    let mut out_bytes = Vec::new();
    aviffy
        .write(&mut out_bytes, av1_payload, None, width as u32, height as u32, 10)
        .map_err(|e| format!("avif-serialize 写入失败: {:?}", e))?;

    debug!("✨ [Encoder] 10-bit HDR AVIF 编码完成，体积: {} 字节", out_bytes.len());
    Ok(out_bytes)
}

/// 编码 SDR 图像 (PNG / JPEG / AVIF 8-bit)
pub fn encode_sdr_image(
    width: usize,
    height: usize,
    rgba_data: &[u8],
    format: SdrFormat,
    quality: u8,
) -> Result<Vec<u8>, String> {
    match format {
        SdrFormat::Png => {
            let mut out = Vec::new();
            let mut cursor = Cursor::new(&mut out);
            let encoder = image::codecs::png::PngEncoder::new(&mut cursor);
            image::ImageEncoder::write_image(
                encoder,
                rgba_data,
                width as u32,
                height as u32,
                image::ExtendedColorType::Rgba8,
            )
            .map_err(|e| format!("PNG 编码失败: {:?}", e))?;
            Ok(out)
        }
        SdrFormat::Jpeg => {
            let mut out = Vec::new();
            let mut cursor = Cursor::new(&mut out);
            let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut cursor, quality.clamp(1, 100));
            // JPEG 不支持 Alpha 通道，转为 RGB8
            let mut rgb_data = Vec::with_capacity(width * height * 3);
            for chunk in rgba_data.chunks_exact(4) {
                rgb_data.push(chunk[0]);
                rgb_data.push(chunk[1]);
                rgb_data.push(chunk[2]);
            }
            image::ImageEncoder::write_image(
                encoder,
                &rgb_data,
                width as u32,
                height as u32,
                image::ExtendedColorType::Rgb8,
            )
            .map_err(|e| format!("JPEG 编码失败: {:?}", e))?;
            Ok(out)
        }
        SdrFormat::Avif8 => {
            let enc = Encoder::new()
                .with_quality(quality as f32)
                .with_speed(8)
                .with_bit_depth(BitDepth::Eight);

            let img = Img::new(
                rgba_data
                    .chunks_exact(4)
                    .map(|c| ravif::RGBA8::new(c[0], c[1], c[2], c[3]))
                    .collect::<Vec<_>>(),
                width,
                height,
            );

            let encoded = enc
                .encode_rgba(img.as_ref())
                .map_err(|e| format!("AVIF 8-bit 编码失败: {:?}", e))?;

            Ok(encoded.avif_file)
        }
    }
}
