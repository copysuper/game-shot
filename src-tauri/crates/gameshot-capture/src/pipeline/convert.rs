//! 图像像素与色彩格式转换辅助工具（含 AgX 色调映射与 Rayon 并行加速）

use crate::model::{RawCapturedFrame, ScreenColorFormat};
use rayon::prelude::*;

/// 将半精度浮点 (IEEE 754 binary16 / FP16) 快速转换为 f32
#[inline(always)]
pub fn half_to_f32(h: u16) -> f32 {
    let s = (h >> 15) & 0x0001;
    let e = (h >> 10) & 0x001f;
    let f = h & 0x03ff;

    if e == 0 {
        if f == 0 {
            f32::from_bits((s as u32) << 31)
        } else {
            let mut val = (f as f32) / 1024.0 * (2.0f32).powi(-14);
            if s != 0 {
                val = -val;
            }
            val
        }
    } else if e == 31 {
        if f == 0 {
            if s == 0 {
                f32::INFINITY
            } else {
                f32::NEG_INFINITY
            }
        } else {
            f32::NAN
        }
    } else {
        let sign = (s as u32) << 31;
        let exp = ((e as i32 - 15 + 127) as u32) << 23;
        let mant = (f as u32) << 13;
        f32::from_bits(sign | exp | mant)
    }
}

/// 标准线性光强到 sRGB 伽马曲线转换 (IEC 61966-2-1)
#[inline(always)]
pub fn linear_to_srgb(linear: f32) -> f32 {
    let x = linear.clamp(0.0, 1.0);
    if x <= 0.0031308 {
        12.92 * x
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    }
}

/// 标准 sRGB 伽马到线性光强反变换 (IEC 61966-2-1)
#[inline(always)]
pub fn srgb_to_linear(srgb: f32) -> f32 {
    let x = srgb.clamp(0.0, 1.0);
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

/// C1 连续高光柔和滚降肩膀曲线 (0.75 以下 1:1 保持，以上有理渐近平滑压缩至 1.0，在 1000+ nits 下仍保留单调梯度)
#[inline(always)]
fn agx_shoulder(x: f32) -> f32 {
    const KNEE: f32 = 0.75;
    const SPAN: f32 = 1.0 - KNEE;
    if x <= KNEE {
        x
    } else {
        let dx = x - KNEE;
        KNEE + SPAN * (dx / (SPAN + dx))
    }
}

/// 工业级 AgX 色调映射内核 (输入需为经 SDR 白点归一化后的线性 scRGB，输出线性 SDR [0, 1])
///
/// 采用 Troy Sobotka AgX 的 Inset / Outset 矩阵配合 C1 有理高光肩膀压缩：
/// - 0..0.75 区间保持近乎 1:1 的色彩与桌面对比度；
/// - 1.0+ 极端 HDR 高光在 Inset 略微去饱和后压缩再 Outset 还原，避免高光死白与 Abney 色相漂移。
#[inline(always)]
pub fn agx_tonemap_rgb(r: f32, g: f32, b: f32) -> [f32; 3] {
    let r = if r.is_finite() { r.max(0.0) } else { 0.0 };
    let g = if g.is_finite() { g.max(0.0) } else { 0.0 };
    let b = if b.is_finite() { b.max(0.0) } else { 0.0 };

    // AgX Inset 矩阵 (行主序，轻微向消色点收敛以保护高光色相)
    let ir = 0.84247906 * r + 0.07843360 * g + 0.07922375 * b;
    let ig = 0.04232824 * r + 0.87846864 * g + 0.07916613 * b;
    let ib = 0.04237565 * r + 0.07843360 * g + 0.87914297 * b;

    // 逐通道高光肩膀压缩
    let sr = agx_shoulder(ir.max(0.0));
    let sg = agx_shoulder(ig.max(0.0));
    let sb = agx_shoulder(ib.max(0.0));

    // AgX Outset 逆矩阵还原纯正饱和度
    let or = 1.19687900 * sr - 0.09802088 * sg - 0.09902974 * sb;
    let og = -0.05289685 * sr + 1.15190313 * sg - 0.09896118 * sb;
    let ob = -0.05297163 * sr - 0.09804345 * sg + 1.15107368 * sb;

    [or.clamp(0.0, 1.0), og.clamp(0.0, 1.0), ob.clamp(0.0, 1.0)]
}

/// 安全从原始字节行按小端读取单像素 FP16 RGB (零未对齐强转 UB)
#[inline(always)]
pub fn read_fp16_rgb(row: &[u8], x: usize) -> (f32, f32, f32) {
    let base = x * 8;
    if base + 5 < row.len() {
        let r = half_to_f32(u16::from_le_bytes([row[base], row[base + 1]]));
        let g = half_to_f32(u16::from_le_bytes([row[base + 2], row[base + 3]]));
        let b = half_to_f32(u16::from_le_bytes([row[base + 4], row[base + 5]]));
        (r, g, b)
    } else {
        (0.0, 0.0, 0.0)
    }
}

/// 将单像素归一化 FP16 线性 scRGB 色调映射为 8-bit sRGB (R, G, B)
#[inline(always)]
fn fp16_pixel_to_srgb_u8(r_raw: f32, g_raw: f32, b_raw: f32, inv_white: f32) -> [u8; 3] {
    let [lr, lg, lb] = agx_tonemap_rgb(r_raw * inv_white, g_raw * inv_white, b_raw * inv_white);
    [
        (linear_to_srgb(lr) * 255.0 + 0.5).clamp(0.0, 255.0) as u8,
        (linear_to_srgb(lg) * 255.0 + 0.5).clamp(0.0, 255.0) as u8,
        (linear_to_srgb(lb) * 255.0 + 0.5).clamp(0.0, 255.0) as u8,
    ]
}

/// 将 RawCapturedFrame 并行转换为紧凑的 8-bit RGBA 像素缓冲
pub fn frame_to_rgba8(frame: &RawCapturedFrame) -> Vec<u8> {
    let width = frame.width;
    let height = frame.height;
    let mut out_rgba = vec![0u8; width * height * 4];
    let inv_white = 1.0 / frame.sdr_white_scale.max(0.1);

    out_rgba
        .par_chunks_mut(width * 4)
        .enumerate()
        .for_each(|(y, dst_row)| {
            let row_start = y * frame.row_pitch;
            match frame.format {
                ScreenColorFormat::SdrBgra8 => {
                    let row_end = row_start + width * 4;
                    if row_end <= frame.data.len() {
                        let src_row = &frame.data[row_start..row_end];
                        for (src, dst) in src_row.chunks_exact(4).zip(dst_row.chunks_exact_mut(4)) {
                            dst[0] = src[2];
                            dst[1] = src[1];
                            dst[2] = src[0];
                            dst[3] = src[3];
                        }
                    }
                }
                ScreenColorFormat::HdrScRgbFp16 => {
                    let row_end = (row_start + width * 8).min(frame.data.len());
                    if row_start < row_end {
                        let src_row = &frame.data[row_start..row_end];
                        for x in 0..width {
                            let (r_raw, g_raw, b_raw) = read_fp16_rgb(src_row, x);
                            let [r, g, b] = fp16_pixel_to_srgb_u8(r_raw, g_raw, b_raw, inv_white);
                            let di = x * 4;
                            dst_row[di] = r;
                            dst_row[di + 1] = g;
                            dst_row[di + 2] = b;
                            dst_row[di + 3] = 255;
                        }
                    }
                }
            }
        });

    out_rgba
}

/// 将 RawCapturedFrame 并行转换为紧凑的 8-bit RGB 像素缓冲 (供 JPEG / Ultra HDR 基底直用，省去多余 RGBA 拷贝)
pub fn frame_to_rgb8(frame: &RawCapturedFrame) -> Vec<u8> {
    let width = frame.width;
    let height = frame.height;
    let mut out_rgb = vec![0u8; width * height * 3];
    let inv_white = 1.0 / frame.sdr_white_scale.max(0.1);

    out_rgb
        .par_chunks_mut(width * 3)
        .enumerate()
        .for_each(|(y, dst_row)| {
            let row_start = y * frame.row_pitch;
            match frame.format {
                ScreenColorFormat::SdrBgra8 => {
                    let row_end = row_start + width * 4;
                    if row_end <= frame.data.len() {
                        let src_row = &frame.data[row_start..row_end];
                        for (src, dst) in src_row.chunks_exact(4).zip(dst_row.chunks_exact_mut(3)) {
                            dst[0] = src[2];
                            dst[1] = src[1];
                            dst[2] = src[0];
                        }
                    }
                }
                ScreenColorFormat::HdrScRgbFp16 => {
                    let row_end = (row_start + width * 8).min(frame.data.len());
                    if row_start < row_end {
                        let src_row = &frame.data[row_start..row_end];
                        for x in 0..width {
                            let (r_raw, g_raw, b_raw) = read_fp16_rgb(src_row, x);
                            let [r, g, b] = fp16_pixel_to_srgb_u8(r_raw, g_raw, b_raw, inv_white);
                            let di = x * 3;
                            dst_row[di] = r;
                            dst_row[di + 1] = g;
                            dst_row[di + 2] = b;
                        }
                    }
                }
            }
        });

    out_rgb
}

/// 对原始显存帧执行 Rayon 并行二维区域盒式滤波采样，生成抗锯齿高清缩略图 RGB8
pub fn frame_to_thumbnail_rgb8(frame: &RawCapturedFrame, max_width: usize) -> (usize, usize, Vec<u8>) {
    if frame.width == 0 || frame.height == 0 {
        return (1, 1, vec![0, 0, 0]);
    }
    let thumb_w = max_width.max(1).min(frame.width);
    let thumb_h = ((frame.height * thumb_w) / frame.width).max(1);
    let mut thumb_rgb = vec![0u8; thumb_w * thumb_h * 3];
    let inv_white = 1.0 / frame.sdr_white_scale.max(0.1);

    thumb_rgb
        .par_chunks_mut(thumb_w * 3)
        .enumerate()
        .for_each(|(ty, dst_row)| {
            let sy0 = (ty * frame.height) / thumb_h;
            let sy1 = (((ty + 1) * frame.height) / thumb_h)
                .max(sy0 + 1)
                .min(frame.height);
            let step_y = ((sy1 - sy0) / 4).max(1);

            for tx in 0..thumb_w {
                let sx0 = (tx * frame.width) / thumb_w;
                let sx1 = (((tx + 1) * frame.width) / thumb_w)
                    .max(sx0 + 1)
                    .min(frame.width);
                let step_x = ((sx1 - sx0) / 4).max(1);

                let rgb = sample_box_average_rgb8(
                    frame, inv_white, sx0, sx1, step_x, sy0, sy1, step_y,
                );
                let di = tx * 3;
                dst_row[di] = rgb[0];
                dst_row[di + 1] = rgb[1];
                dst_row[di + 2] = rgb[2];
            }
        });

    (thumb_w, thumb_h, thumb_rgb)
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn sample_box_average_rgb8(
    frame: &RawCapturedFrame,
    inv_white: f32,
    sx0: usize,
    sx1: usize,
    step_x: usize,
    sy0: usize,
    sy1: usize,
    step_y: usize,
) -> [u8; 3] {
    match frame.format {
        ScreenColorFormat::SdrBgra8 => {
            let mut r_sum = 0u32;
            let mut g_sum = 0u32;
            let mut b_sum = 0u32;
            let mut cnt = 0u32;

            for sy in (sy0..sy1).step_by(step_y) {
                let row_start = sy * frame.row_pitch;
                let row_end = row_start + frame.width * 4;
                if row_end > frame.data.len() {
                    continue;
                }
                let row = &frame.data[row_start..row_end];
                for sx in (sx0..sx1).step_by(step_x) {
                    let idx = sx * 4;
                    r_sum += row[idx + 2] as u32;
                    g_sum += row[idx + 1] as u32;
                    b_sum += row[idx] as u32;
                    cnt += 1;
                }
            }

            if cnt == 0 {
                [0, 0, 0]
            } else {
                [
                    ((r_sum + cnt / 2) / cnt) as u8,
                    ((g_sum + cnt / 2) / cnt) as u8,
                    ((b_sum + cnt / 2) / cnt) as u8,
                ]
            }
        }
        ScreenColorFormat::HdrScRgbFp16 => {
            let mut r_sum = 0.0f32;
            let mut g_sum = 0.0f32;
            let mut b_sum = 0.0f32;
            let mut cnt = 0u32;

            for sy in (sy0..sy1).step_by(step_y) {
                let row_start = sy * frame.row_pitch;
                let row_end = (row_start + frame.width * 8).min(frame.data.len());
                if row_start >= row_end {
                    continue;
                }
                let row = &frame.data[row_start..row_end];
                for sx in (sx0..sx1).step_by(step_x) {
                    let (r_raw, g_raw, b_raw) = read_fp16_rgb(row, sx);
                    if r_raw.is_finite() {
                        r_sum += r_raw;
                    }
                    if g_raw.is_finite() {
                        g_sum += g_raw;
                    }
                    if b_raw.is_finite() {
                        b_sum += b_raw;
                    }
                    cnt += 1;
                }
            }

            if cnt == 0 {
                [0, 0, 0]
            } else {
                let inv = 1.0 / cnt as f32;
                fp16_pixel_to_srgb_u8(r_sum * inv, g_sum * inv, b_sum * inv, inv_white)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_srgb_linear_roundtrip() {
        for i in 0..=255 {
            let srgb = i as f32 / 255.0;
            let lin = srgb_to_linear(srgb);
            let back = linear_to_srgb(lin);
            assert!((srgb - back).abs() < 1e-4, "roundtrip mismatch at {i}");
        }
    }

    #[test]
    fn test_agx_tonemap_neutral_and_monotonic() {
        let [r0, g0, b0] = agx_tonemap_rgb(0.5, 0.5, 0.5);
        assert!((r0 - g0).abs() < 1e-4 && (g0 - b0).abs() < 1e-4);
        assert!((r0 - 0.5).abs() < 1e-3);

        let low = agx_tonemap_rgb(1.0, 1.0, 1.0)[0];
        let mid = agx_tonemap_rgb(3.0, 3.0, 3.0)[0];
        let high = agx_tonemap_rgb(12.0, 12.0, 12.0)[0];
        assert!(low < mid && mid < high);
        assert!(high <= 1.0);
    }

    #[test]
    fn test_agx_highlight_preserves_dominant_channel() {
        // 极端高光纯蓝/赛博霓虹，不能发生通道反转偏紫
        let [r, g, b] = agx_tonemap_rgb(0.5, 1.0, 8.0);
        assert!(b > g && b > r, "dominant blue inverted: {r}, {g}, {b}");
    }

    #[test]
    fn test_frame_to_thumbnail_rgb8() {
        let frame = RawCapturedFrame {
            width: 8,
            height: 4,
            format: ScreenColorFormat::SdrBgra8,
            row_pitch: 32,
            sdr_white_scale: 1.0,
            data: vec![10, 20, 200, 255].repeat(32),
        };
        let (tw, th, rgb) = frame_to_thumbnail_rgb8(&frame, 4);
        assert_eq!((tw, th), (4, 2));
        assert_eq!(rgb.len(), 4 * 2 * 3);
        assert_eq!(&rgb[0..3], &[200, 20, 10]);

        // 2x2 黑白棋盘格盒式滤波均值抗锯齿验证：(0 + 200) / 2 = 100
        let mut checker_data = Vec::with_capacity(4 * 4 * 4);
        for _y in 0..4 {
            for x in 0..4 {
                if x % 2 == 0 {
                    checker_data.extend_from_slice(&[0, 0, 0, 255]);
                } else {
                    checker_data.extend_from_slice(&[0, 0, 200, 255]);
                }
            }
        }
        let checker = RawCapturedFrame {
            width: 4,
            height: 4,
            format: ScreenColorFormat::SdrBgra8,
            row_pitch: 16,
            sdr_white_scale: 1.0,
            data: checker_data,
        };
        let (cw, ch, crgb) = frame_to_thumbnail_rgb8(&checker, 2);
        assert_eq!((cw, ch), (2, 2));
        assert_eq!(&crgb[0..3], &[100, 0, 0]);
    }
}
