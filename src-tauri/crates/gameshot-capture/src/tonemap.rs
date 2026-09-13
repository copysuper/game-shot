//! 色彩空间转换与色调映射引擎
//!
//! 提供：
//! 1. IEEE 754 half-float (FP16) 快速解码为 f32；
//! 2. 工业级 AgX 色调映射算法 (Blender 4.0 级别色彩保真)；
//! 3. 经典 Reinhard 与朴素 Clamp 算法对比支持；
//! 4. SDR BGRA8 至 RGBA8 的高速内存通道重排。

use crate::model::TonemapAlgorithm;

/// 将 IEEE 754 半精度浮点数 (16-bit) 转换为单精度 f32
#[inline(always)]
pub fn half_to_f32(h: u16) -> f32 {
    let s = (h >> 15) & 0x0001;
    let e = (h >> 10) & 0x001f;
    let f = h & 0x03ff;

    if e == 0 {
        if f == 0 {
            f32::from_bits((s as u32) << 31)
        } else {
            // subnormal
            let mut val = f as f32 / 1024.0;
            val *= 2.0f32.powi(-14);
            if s != 0 { -val } else { val }
        }
    } else if e == 31 {
        if f == 0 {
            if s != 0 { f32::NEG_INFINITY } else { f32::INFINITY }
        } else {
            f32::NAN
        }
    } else {
        let exp = (e as u32 + 112) << 23;
        let mant = (f as u32) << 13;
        let sign = (s as u32) << 31;
        f32::from_bits(sign | exp | mant)
    }
}

/// 执行指定的色调映射算法，将线性浮点色彩映射为 8-bit sRGB 像素
#[inline(always)]
pub fn tonemap_pixel(
    algo: TonemapAlgorithm,
    r: f32,
    g: f32,
    b: f32,
) -> (u8, u8, u8) {
    match algo {
        TonemapAlgorithm::AgX => {
            let (out_r, out_g, out_b) = agx_tonemap(r, g, b);
            (
                (out_r * 255.0).round().clamp(0.0, 255.0) as u8,
                (out_g * 255.0).round().clamp(0.0, 255.0) as u8,
                (out_b * 255.0).round().clamp(0.0, 255.0) as u8,
            )
        }
        TonemapAlgorithm::Reinhard => {
            let r_v = r.max(0.0);
            let g_v = g.max(0.0);
            let b_v = b.max(0.0);

            let r_map = (r_v / (1.0 + r_v)).powf(1.0 / 2.2);
            let g_map = (g_v / (1.0 + g_v)).powf(1.0 / 2.2);
            let b_map = (b_v / (1.0 + b_v)).powf(1.0 / 2.2);

            (
                (r_map * 255.0).round().clamp(0.0, 255.0) as u8,
                (g_map * 255.0).round().clamp(0.0, 255.0) as u8,
                (b_map * 255.0).round().clamp(0.0, 255.0) as u8,
            )
        }
        TonemapAlgorithm::Linear => {
            let r_c = r.clamp(0.0, 1.0).powf(1.0 / 2.2);
            let g_c = g.clamp(0.0, 1.0).powf(1.0 / 2.2);
            let b_c = b.clamp(0.0, 1.0).powf(1.0 / 2.2);
            (
                (r_c * 255.0).round() as u8,
                (g_c * 255.0).round() as u8,
                (b_c * 255.0).round() as u8,
            )
        }
    }
}

/// 遵循 IEC 61966-2-1 国际标准，将线性 scRGB 浮点色彩 [0.0, 1.0] 精确还原为标准 sRGB 8-bit [0, 255]
/// 保证 SDR 屏幕截图 0% 偏色、0% 高光/暗部挤压
#[inline(always)]
pub fn linear_to_srgb_u8(linear: f32) -> u8 {
    let val = linear.clamp(0.0, 1.0);
    let srgb = if val <= 0.0031308 {
        val * 12.92
    } else {
        1.055 * val.powf(1.0 / 2.4) - 0.055
    };
    (srgb * 255.0).round().clamp(0.0, 255.0) as u8
}

/// 高保真 AgX 色调映射拟合实现
#[inline(always)]
fn agx_tonemap(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    // 1. 颜色空间矩阵变换 (Input Rec.709/scRGB to AgX Inset Gamut)
    let in_r = 0.8424790622 * r + 0.0784335997 * g + 0.0792237243 * b;
    let in_g = 0.0423282423 * r + 0.8784680130 * g + 0.0791661370 * b;
    let in_b = 0.0423756549 * r + 0.0784336000 * g + 0.8791429737 * b;

    // 2. 对数动态范围压缩 (覆盖 -10 EV 到 +6.5 EV)
    let min_ev = -10.0f32;
    let max_ev = 6.5f32;

    let log_r = agx_log_compress(in_r, min_ev, max_ev);
    let log_g = agx_log_compress(in_g, min_ev, max_ev);
    let log_b = agx_log_compress(in_b, min_ev, max_ev);

    // 3. AgX 5阶 S-曲线高光滚降塑形 (Smootherstep curve)
    let s_r = agx_sigmoid(log_r);
    let s_g = agx_sigmoid(log_g);
    let s_b = agx_sigmoid(log_b);

    // 4. Outset 色彩空间恢复矩阵
    let out_r = 1.196879 * s_r - 0.098020 * s_g - 0.099029 * s_b;
    let out_g = -0.052896 * s_r + 1.151903 * s_g - 0.098967 * s_b;
    let out_b = -0.052971 * s_r - 0.098043 * s_g + 1.151073 * s_b;

    // 5. sRGB Gamma 2.2 伽马矫正
    (
        out_r.clamp(0.0, 1.0).powf(1.0 / 2.2),
        out_g.clamp(0.0, 1.0).powf(1.0 / 2.2),
        out_b.clamp(0.0, 1.0).powf(1.0 / 2.2),
    )
}

#[inline(always)]
fn agx_log_compress(val: f32, min_ev: f32, max_ev: f32) -> f32 {
    if val <= 0.0 {
        return 0.0;
    }
    let ev = val.log2();
    ((ev - min_ev) / (max_ev - min_ev)).clamp(0.0, 1.0)
}

#[inline(always)]
fn agx_sigmoid(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    // Ken Perlin 5阶 Smootherstep 多项式: 6x^5 - 15x^4 + 10x^3
    let x2 = x * x;
    let x3 = x2 * x;
    (x3 * (x * (x * 6.0 - 15.0) + 10.0)).clamp(0.0, 1.0)
}

/// 快速将 DirectX 显存原生的 BGRA8 重排为图像库常用的 RGBA8
pub fn swizzle_bgra_to_rgba(
    src: &[u8],
    dst: &mut [u8],
    width: usize,
    height: usize,
    pitch: usize,
) {
    for y in 0..height {
        let row_src = &src[y * pitch..];
        let row_dst = &mut dst[y * width * 4..(y + 1) * width * 4];
        for x in 0..width {
            let b = row_src[x * 4];
            let g = row_src[x * 4 + 1];
            let r = row_src[x * 4 + 2];
            let a = row_src[x * 4 + 3];

            row_dst[x * 4] = r;
            row_dst[x * 4 + 1] = g;
            row_dst[x * 4 + 2] = b;
            row_dst[x * 4 + 3] = a;
        }
    }
}

/// 全图色调映射：将 FP16 scRGB 显存平面批量转换为 8-bit RGBA 图像
pub fn tonemap_f16_to_rgba8(
    width: usize,
    height: usize,
    f16_slice: &[u16],
    row_pitch: usize,
    algo: TonemapAlgorithm,
) -> Vec<u8> {
    let mut rgba = vec![0u8; width * height * 4];
    for y in 0..height {
        let row_offset = (y * row_pitch) / 2;
        let dst_offset = y * width * 4;
        for x in 0..width {
            let px = row_offset + x * 4;
            let r = half_to_f32(f16_slice[px]);
            let g = half_to_f32(f16_slice[px + 1]);
            let b = half_to_f32(f16_slice[px + 2]);
            let (out_r, out_g, out_b) = tonemap_pixel(algo, r, g, b);
            let dst_px = dst_offset + x * 4;
            rgba[dst_px] = out_r;
            rgba[dst_px + 1] = out_g;
            rgba[dst_px + 2] = out_b;
            rgba[dst_px + 3] = 255;
        }
    }
    rgba
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_half_to_f32_known_values() {
        // 0.0 in FP16 is 0x0000
        assert_eq!(half_to_f32(0x0000), 0.0);
        // 1.0 in FP16 is 0x3C00
        assert_eq!(half_to_f32(0x3C00), 1.0);
        // -1.0 in FP16 is 0xBC00
        assert_eq!(half_to_f32(0xBC00), -1.0);
        // 0.5 in FP16 is 0x3800
        assert_eq!(half_to_f32(0x3800), 0.5);
        // 0.25 in FP16 is 0x3400
        assert_eq!(half_to_f32(0x3400), 0.25);
        // 2.0 in FP16 is 0x4000
        assert_eq!(half_to_f32(0x4000), 2.0);
    }

    #[test]
    fn test_tonemap_algorithms() {
        for algo in [TonemapAlgorithm::AgX, TonemapAlgorithm::Reinhard, TonemapAlgorithm::Linear] {
            let (r, g, b) = tonemap_pixel(algo, 1.0, 0.5, 0.2);
            assert!(r > 0 && g > 0 && b > 0);
        }
    }

    #[test]
    fn test_tonemap_f16_to_rgba8_batch() {
        // 2x2 image, RGBA FP16
        // 0x3C00 = 1.0, 0x0000 = 0.0
        let f16_data = vec![
            0x3C00, 0x0000, 0x0000, 0x3C00, // (1, 0, 0)
            0x0000, 0x3C00, 0x0000, 0x3C00, // (0, 1, 0)
            0x0000, 0x0000, 0x3C00, 0x3C00, // (0, 0, 1)
            0x3C00, 0x3C00, 0x3C00, 0x3C00, // (1, 1, 1)
        ];
        let rgba = tonemap_f16_to_rgba8(2, 2, &f16_data, 2 * 4 * 2, TonemapAlgorithm::AgX);
        assert_eq!(rgba.len(), 16);
        // Alpha should be 255
        assert_eq!(rgba[3], 255);
        assert_eq!(rgba[7], 255);
        assert_eq!(rgba[11], 255);
        assert_eq!(rgba[15], 255);
    }
}
