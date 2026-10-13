//! 图像像素与色彩格式转换辅助工具

use crate::model::{RawCapturedFrame, ScreenColorFormat};

/// 将半精度浮点 (IEEE 754 half-precision float 16) 快速转换为 f32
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

/// 标准线性到 sRGB 的 Gamma 转换 (保证 HDR 模式下截取为标准 PNG 时画面通透自然)
#[inline(always)]
pub fn linear_to_srgb(linear: f32) -> f32 {
    let x = linear.clamp(0.0, 1.0);
    if x <= 0.0031308 {
        12.92 * x
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    }
}

/// 将 RawCapturedFrame 统一转换为紧凑的 8-bit RGBA 像素缓冲
pub fn frame_to_rgba8(frame: &RawCapturedFrame) -> Vec<u8> {
    let width = frame.width;
    let height = frame.height;
    let mut out_rgba = vec![0u8; width * height * 4];

    match frame.format {
        ScreenColorFormat::SdrBgra8 => {
            // SDR: 逐行从 BGRA 转换为 RGBA
            for y in 0..height {
                let row_start = y * frame.row_pitch;
                let row_end = row_start + width * 4;
                if row_end <= frame.data.len() {
                    let src_row = &frame.data[row_start..row_end];
                    let dst_row = &mut out_rgba[y * width * 4..(y + 1) * width * 4];
                    for x in 0..width {
                        let i = x * 4;
                        let b = src_row[i];
                        let g = src_row[i + 1];
                        let r = src_row[i + 2];
                        let a = src_row[i + 3];
                        dst_row[i] = r;
                        dst_row[i + 1] = g;
                        dst_row[i + 2] = b;
                        dst_row[i + 3] = a;
                    }
                }
            }
        }
        ScreenColorFormat::HdrScRgbFp16 => {
            // HDR: 快速线性转换至标准 sRGB RGBA8
            let f16_slice = unsafe {
                std::slice::from_raw_parts(
                    frame.data.as_ptr() as *const u16,
                    frame.data.len() / 2,
                )
            };
            let row_pitch_u16 = frame.row_pitch / 2;

            for y in 0..height {
                let row_start = y * row_pitch_u16;
                let dst_row = &mut out_rgba[y * width * 4..(y + 1) * width * 4];
                for x in 0..width {
                    let i = row_start + x * 4;
                    if i + 3 < f16_slice.len() {
                        let r_lin = half_to_f32(f16_slice[i]);
                        let g_lin = half_to_f32(f16_slice[i + 1]);
                        let b_lin = half_to_f32(f16_slice[i + 2]);

                        let r = (linear_to_srgb(r_lin) * 255.0 + 0.5) as u8;
                        let g = (linear_to_srgb(g_lin) * 255.0 + 0.5) as u8;
                        let b = (linear_to_srgb(b_lin) * 255.0 + 0.5) as u8;

                        let di = x * 4;
                        dst_row[di] = r;
                        dst_row[di + 1] = g;
                        dst_row[di + 2] = b;
                        dst_row[di + 3] = 255;
                    }
                }
            }
        }
    }

    out_rgba
}
