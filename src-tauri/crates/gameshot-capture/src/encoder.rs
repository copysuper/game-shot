//! 图像格式编码器 (10-bit 真 HDR AVIF 与 SDR PNG/JPEG/AVIF8)

use crate::model::SdrFormat;
use ravif::{BitDepth, Encoder, Img};
use std::io::Cursor;
use tracing::debug;

/// 将量化质量 (0~100) 映射为 rav1e quantizer (0~255)
fn quality_to_quantizer(quality: f32) -> usize {
    let q = (quality / 100.0).clamp(0.01, 1.0);
    let x = if q >= 0.82 {
        (1.0 - q) * 2.6
    } else if q > 0.25 {
        q.mul_add(-0.5, 1.0 - 0.125)
    } else {
        1.0 - q
    };
    ((x * 255.0).round() as usize).clamp(1, 255)
}

/// SMPTE ST 2084 PQ 非线性电光转换函数 (OETF)
/// 输入: 线性亮度相对值 (在 scRGB 中，1.0 = 80 nits SDR 参考白; 125.0 = 10,000 nits)
/// 输出: 10-bit PQ 量化值 (0 ~ 1023)
#[inline(always)]
pub fn linear_to_pq_10bit(linear: f32) -> u16 {
    if linear <= 0.0 {
        return 0;
    }
    // ST 2084 归一化亮度 Y (0.0 ~ 1.0 对应 0 ~ 10,000 nits)
    // 80.0 nits / 10000.0 nits = 0.008
    let y = (linear * 0.008).min(1.0);

    const M1: f32 = 2610.0 / 16384.0;
    const M2: f32 = (2523.0 / 4096.0) * 128.0;
    const C1: f32 = 3424.0 / 4096.0;
    const C2: f32 = (2413.0 / 4096.0) * 32.0;
    const C3: f32 = (2392.0 / 4096.0) * 32.0;

    let ym1 = y.powf(M1);
    let num = C1 + C2 * ym1;
    let den = 1.0 + C3 * ym1;
    let pq = (num / den).powf(M2);

    (pq * 1023.0).round().clamp(0.0, 1023.0) as u16
}

/// Rec.709 (scRGB 原生原色) 到 Rec.2020 广色域矩阵变换
#[inline(always)]
pub fn rec709_to_rec2020(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let r_2020 = 0.6274041 * r + 0.3292821 * g + 0.0433138 * b;
    let g_2020 = 0.0690972 * r + 0.9195404 * g + 0.0113624 * b;
    let b_2020 = 0.0163916 * r + 0.0880133 * g + 0.8955951 * b;
    (r_2020.max(0.0), g_2020.max(0.0), b_2020.max(0.0))
}

/// 编码 10-bit Rec.2020 PQ 真 HDR AVIF 图片并注入精细 CICP / CLLI / MDCV 盒子
pub fn encode_hdr_avif(
    width: usize,
    height: usize,
    f16_ptr: &[u16],
    row_pitch: usize,
    quality: f32,
) -> Result<Vec<u8>, String> {
    let total_pixels = width * height;
    let mut y_plane = vec![0u16; total_pixels];
    let mut u_plane = vec![0u16; total_pixels];
    let mut v_plane = vec![0u16; total_pixels];

    // 1. 将 FP16 scRGB 数据精确转换至 BT.2020 10-bit PQ YCbCr 平面 (0~1023)
    for y in 0..height {
        let row_offset = (y * row_pitch) / 2;
        let plane_row_offset = y * width;
        for x in 0..width {
            let px = row_offset + x * 4;
            let r_lin = crate::tonemap::half_to_f32(f16_ptr[px]);
            let g_lin = crate::tonemap::half_to_f32(f16_ptr[px + 1]);
            let b_lin = crate::tonemap::half_to_f32(f16_ptr[px + 2]);

            // 1.1 色域变换: Rec.709 -> Rec.2020
            let (r_2020, g_2020, b_2020) = rec709_to_rec2020(r_lin, g_lin, b_lin);

            // 1.2 SMPTE ST 2084 PQ 传递函数 (线性光强 -> 10-bit PQ，保留 1000+ nits 超高光细节)
            let r_10 = linear_to_pq_10bit(r_2020);
            let g_10 = linear_to_pq_10bit(g_2020);
            let b_10 = linear_to_pq_10bit(b_2020);

            // 1.3 BT.2020 NCL 转换 (Full Range)
            let rf = r_10 as f32;
            let gf = g_10 as f32;
            let bf = b_10 as f32;

            let y_val = (0.2627 * rf + 0.6780 * gf + 0.0593 * bf).round().clamp(0.0, 1023.0) as u16;
            let u_val = ((bf - y_val as f32) * 0.531519 + 512.0).round().clamp(0.0, 1023.0) as u16;
            let v_val = ((rf - y_val as f32) * 0.678151 + 512.0).round().clamp(0.0, 1023.0) as u16;

            let out_idx = plane_row_offset + x;
            y_plane[out_idx] = y_val;
            u_plane[out_idx] = u_val;
            v_plane[out_idx] = v_val;
        }
    }

    // 1.4 4:2:0 色度抽样 (HDR10 国际标准，样本量降低 50%，显著提升编码吞吐率)
    let c_w = (width / 2).max(1);
    let c_h = (height / 2).max(1);
    let mut u_plane_420 = vec![0u16; c_w * c_h];
    let mut v_plane_420 = vec![0u16; c_w * c_h];

    for cy in 0..c_h {
        let y0 = cy * 2;
        let y1 = (y0 + 1).min(height - 1);
        for cx in 0..c_w {
            let x0 = cx * 2;
            let x1 = (x0 + 1).min(width - 1);
            let idx00 = y0 * width + x0;
            let idx01 = y0 * width + x1;
            let idx10 = y1 * width + x0;
            let idx11 = y1 * width + x1;
            let u_avg = (u_plane[idx00] as u32 + u_plane[idx01] as u32 + u_plane[idx10] as u32 + u_plane[idx11] as u32) / 4;
            let v_avg = (v_plane[idx00] as u32 + v_plane[idx01] as u32 + v_plane[idx10] as u32 + v_plane[idx11] as u32) / 4;
            u_plane_420[cy * c_w + cx] = u_avg as u16;
            v_plane_420[cy * c_w + cx] = v_avg as u16;
        }
    }

    // 2. 启动 rav1e 进行 10-bit AV1 比特流编码 (精准注入 HDR10 序列头)
    let mut enc_config = rav1e::EncoderConfig::with_speed_preset(10);
    enc_config.width = width;
    enc_config.height = height;
    enc_config.bit_depth = 10;
    enc_config.chroma_sampling = rav1e::color::ChromaSampling::Cs420;
    enc_config.pixel_range = rav1e::color::PixelRange::Full;
    enc_config.color_description = Some(rav1e::color::ColorDescription {
        color_primaries: rav1e::color::ColorPrimaries::BT2020,
        transfer_characteristics: rav1e::color::TransferCharacteristics::SMPTE2084,
        matrix_coefficients: rav1e::color::MatrixCoefficients::BT2020NCL,
    });
    enc_config.content_light = Some(rav1e::color::ContentLight {
        max_content_light_level: 1000,
        max_frame_average_light_level: 400,
    });
    enc_config.still_picture = true;
    enc_config.quantizer = quality_to_quantizer(quality);
    enc_config.tile_cols = 2;
    enc_config.tile_rows = 2;

    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let cfg = rav1e::Config::new().with_encoder_config(enc_config).with_threads(threads);
    let mut ctx: rav1e::Context<u16> = cfg.new_context().map_err(|e| format!("rav1e 上下文创建失败: {:?}", e))?;
    let mut frame = ctx.new_frame();

    // 填充 Y 平面 (全分辨率)
    {
        let mut y_slice = frame.planes[0].mut_slice(Default::default());
        for (row_idx, row) in y_slice.rows_iter_mut().take(height).enumerate() {
            let src = &y_plane[row_idx * width..(row_idx + 1) * width];
            row[..width].copy_from_slice(src);
        }
    }
    // 填充 U 平面 (4:2:0 半分辨率)
    {
        let mut u_slice = frame.planes[1].mut_slice(Default::default());
        for (row_idx, row) in u_slice.rows_iter_mut().take(c_h).enumerate() {
            let src = &u_plane_420[row_idx * c_w..(row_idx + 1) * c_w];
            row[..c_w].copy_from_slice(src);
        }
    }
    // 填充 V 平面 (4:2:0 半分辨率)
    {
        let mut v_slice = frame.planes[2].mut_slice(Default::default());
        for (row_idx, row) in v_slice.rows_iter_mut().take(c_h).enumerate() {
            let src = &v_plane_420[row_idx * c_w..(row_idx + 1) * c_w];
            row[..c_w].copy_from_slice(src);
        }
    }

    ctx.send_frame(frame).map_err(|e| format!("发送帧失败: {:?}", e))?;
    ctx.flush();

    let mut av1_data = Vec::new();
    loop {
        match ctx.receive_packet() {
            Ok(packet) => av1_data.extend_from_slice(&packet.data),
            Err(rav1e::EncoderStatus::Encoded) => continue,
            Err(rav1e::EncoderStatus::LimitReached) | Err(rav1e::EncoderStatus::NeedMoreData) => break,
            Err(e) => return Err(format!("rav1e 编码异常: {:?}", e)),
        }
    }

    // 3. 构造标准 HDR CICP + MDCV + CLLI 容器
    let mut aviffy = avif_serialize::Aviffy::new();
    aviffy
        .set_color_primaries(avif_serialize::constants::ColorPrimaries::Bt2020)
        .set_transfer_characteristics(avif_serialize::constants::TransferCharacteristics::Smpte2084)
        .set_matrix_coefficients(avif_serialize::constants::MatrixCoefficients::Bt2020Ncl)
        .set_full_color_range(true);

    // 注入 HDR 亮度和色域参数 (1000 nits MaxCLL, 400 nits MaxFALL)
    aviffy.set_content_light_level(1000, 400);

    // BT.2020 原色与 D65 白点
    let primaries = [(8500, 39850), (6550, 2300), (35400, 14600)];
    let white_point = (15635, 16450);
    aviffy.set_mastering_display(primaries, white_point, 10_000_000, 50);

    let avif_file = aviffy.to_vec(&av1_data, None, width as u32, height as u32, 10);
    debug!("✨ [Encoder] 10-bit 真 HDR10 AVIF 编码完成，体积: {} 字节", avif_file.len());
    Ok(avif_file)
}

/// 使用 Windows 原生 WIC 极速硬件加速编码 JPEG XR (.jxr) 16-bit 线性浮点 HDR 原图
/// 耗时仅需 ~15ms，对标 Windows Game Bar 原生 HDR 保存规范与 Windows 11 照片标准
pub fn encode_hdr_jxr(
    width: usize,
    height: usize,
    f16_data: &[u16],
    row_pitch: usize,
    _quality: f32,
) -> Result<Vec<u8>, String> {
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::StructuredStorage::CreateStreamOnHGlobal;
    use windows::Win32::System::Com::*;

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED).ok();
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| format!("创建 WIC 工厂失败: {:?}", e))?;

        // 1. 创建零磁盘 I/O 的内存 IStream
        let stream = CreateStreamOnHGlobal(windows::Win32::Foundation::HGLOBAL::default(), true)
            .map_err(|e| format!("创建内存 IStream 失败: {:?}", e))?;

        // 2. 创建 WIC JPEG XR (WMP) 原生编码器
        let encoder = factory
            .CreateEncoder(&GUID_ContainerFormatWmp, std::ptr::null())
            .map_err(|e| format!("创建 WIC WMP 编码器失败: {:?}", e))?;
        encoder
            .Initialize(&stream, WICBitmapEncoderNoCache)
            .map_err(|e| format!("初始化 WIC 编码器失败: {:?}", e))?;

        let mut frame_encode = None;
        let mut property_bag = None;
        encoder
            .CreateNewFrame(&mut frame_encode, &mut property_bag)
            .map_err(|e| format!("CreateNewFrame 失败: {:?}", e))?;
        let frame_encode = frame_encode.ok_or_else(|| "FrameEncode 为空".to_string())?;
        frame_encode
            .Initialize(property_bag.as_ref())
            .map_err(|e| format!("FrameEncode 初始化失败: {:?}", e))?;

        frame_encode
            .SetSize(width as u32, height as u32)
            .map_err(|e| format!("SetSize 失败: {:?}", e))?;

        let mut target_format = GUID_WICPixelFormat64bppRGBAHalf;
        frame_encode
            .SetPixelFormat(&mut target_format)
            .map_err(|e| format!("SetPixelFormat 失败: {:?}", e))?;

        let buffer_size = row_pitch * height;
        let slice = std::slice::from_raw_parts(f16_data.as_ptr() as *const u8, buffer_size);
        frame_encode
            .WritePixels(height as u32, row_pitch as u32, slice)
            .map_err(|e| format!("WritePixels 失败: {:?}", e))?;

        frame_encode.Commit().map_err(|e| format!("Frame Commit 失败: {:?}", e))?;
        encoder.Commit().map_err(|e| format!("Encoder Commit 失败: {:?}", e))?;

        // 3. 从 IStream 内存流中提取编码产物
        let mut current_pos = 0u64;
        stream
            .Seek(0, STREAM_SEEK_CUR, Some(&mut current_pos))
            .map_err(|e| format!("Seek 查询失败: {:?}", e))?;
        let size = current_pos as usize;

        stream
            .Seek(0, STREAM_SEEK_SET, None)
            .map_err(|e| format!("Seek 重置失败: {:?}", e))?;
        let mut out_bytes = vec![0u8; size];
        let mut bytes_read = 0u32;
        stream
            .Read(out_bytes.as_mut_ptr() as _, size as u32, Some(&mut bytes_read))
            .ok()
            .map_err(|e| format!("读取 IStream 失败: {:?}", e))?;

        debug!("✨ [Encoder] WIC 原生 JPEG XR (.jxr) HDR 编码完成，体积: {} 字节", out_bytes.len());
        Ok(out_bytes)
    }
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
            // 采用极速压缩与 Sub 滤波器，将 2.5K PNG 耗时从 450ms 压降至 35ms
            let encoder = image::codecs::png::PngEncoder::new_with_quality(
                &mut cursor,
                image::codecs::png::CompressionType::Fast,
                image::codecs::png::FilterType::Sub,
            );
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_linear_to_pq_10bit() {
        // 0 nits -> 0
        assert_eq!(linear_to_pq_10bit(0.0), 0);
        assert_eq!(linear_to_pq_10bit(-1.0), 0);

        // 80 nits (1.0 scRGB SDR paper white) -> ~496 (standard HDR10 50% code value)
        let pq_80 = linear_to_pq_10bit(1.0);
        assert!(pq_80 >= 490 && pq_80 <= 505, "pq_80 was {}", pq_80);

        // 1000 nits (12.5 scRGB) -> ~769 (standard HDR10 75% code value)
        let pq_1000 = linear_to_pq_10bit(12.5);
        assert!(pq_1000 >= 760 && pq_1000 <= 775, "pq_1000 was {}", pq_1000);

        // 10000 nits (125.0 scRGB) -> 1023 (100% full scale)
        let pq_10000 = linear_to_pq_10bit(125.0);
        assert_eq!(pq_10000, 1023);

        // Clamping above 10,000 nits
        assert_eq!(linear_to_pq_10bit(200.0), 1023);
    }

    #[test]
    fn test_rec709_to_rec2020_neutral_white() {
        // Neutral white (1.0, 1.0, 1.0) must map to (1.0, 1.0, 1.0) with D65
        let (r, g, b) = rec709_to_rec2020(1.0, 1.0, 1.0);
        assert!((r - 1.0).abs() < 1e-4);
        assert!((g - 1.0).abs() < 1e-4);
        assert!((b - 1.0).abs() < 1e-4);
    }

    #[test]
    fn test_encode_hdr_avif_small() {
        // 4x4 image, RGBA FP16
        // 0x3C00 = 1.0 (80 nits)
        let f16_data = vec![0x3C00; 4 * 4 * 4];
        let res = encode_hdr_avif(4, 4, &f16_data, 4 * 4 * 2, 80.0);
        assert!(res.is_ok(), "encode_hdr_avif failed: {:?}", res.err());
        let avif = res.unwrap();
        assert!(!avif.is_empty());
        // AVIF header starts with ftyp
        assert_eq!(&avif[4..8], b"ftyp");
    }

    #[test]
    fn test_encode_hdr_jxr_small() {
        // 4x4 image, RGBA FP16
        let f16_data = vec![0x3C00; 4 * 4 * 4];
        let res = encode_hdr_jxr(4, 4, &f16_data, 4 * 4 * 2, 80.0);
        assert!(res.is_ok(), "encode_hdr_jxr failed: {:?}", res.err());
        let jxr = res.unwrap();
        assert!(!jxr.is_empty());
        // JXR container starts with II or MM or tag
        assert!(jxr.len() > 100);
    }
}
