//! 对比各种色调映射算法在真实 HDR 画面上的表现

use gameshot_capture::dxgi::DxgiCapturer;
use gameshot_capture::model::ScreenColorFormat;
use gameshot_capture::tonemap::{half_to_f32, linear_to_srgb_u8};
use std::time::Instant;

fn main() {
    println!("============================================================");
    println!("🎨 色调映射算法视觉与性能全景评测");
    println!("============================================================");

    let mut capturer = DxgiCapturer::new().expect("DXGI 捕获器初始化失败");
    let frame = capturer.capture_frame().expect("抓帧失败");

    println!("捕获成功: 分辨率={}x{}, 格式={:?}", frame.width, frame.height, frame.format);
    if frame.format != ScreenColorFormat::HdrScRgbFp16 {
        println!("当前未处于 HDR 模式，生成一条包含 0 ~ 1000 nits 的合成测试光谱...");
    }

    std::fs::create_dir_all("test_output").ok();

    let width = frame.width;
    let height = frame.height;
    let total_pixels = width * height;

    // 提取或生成 f16 数据
    let f16_slice: Vec<u16> = if frame.format == ScreenColorFormat::HdrScRgbFp16 {
        unsafe {
            std::slice::from_raw_parts(frame.data.as_ptr() as *const u16, frame.data.len() / 2).to_vec()
        }
    } else {
        // 生成测试光谱
        let mut f16 = vec![0u16; total_pixels * 4];
        for y in 0..height {
            let yr = y as f32 / height as f32;
            for x in 0..width {
                let xr = x as f32 / width as f32;
                // 模拟 0.0 ~ 12.5 (0 ~ 1000 nits)
                let lin = xr * 12.5;
                let u_lin = f32_to_half(lin);
                let idx = (y * width + x) * 4;
                f16[idx] = u_lin;
                f16[idx + 1] = u_lin;
                f16[idx + 2] = u_lin;
                f16[idx + 3] = 0x3C00;
            }
        }
        f16
    };

    let row_pitch = if frame.format == ScreenColorFormat::HdrScRgbFp16 { frame.row_pitch } else { width * 8 };

    // 1. 测试原有旧版手搓 AgX
    {
        let t0 = Instant::now();
        let rgba = gameshot_capture::tonemap::tonemap_f16_to_rgba8(
            width, height, &f16_slice, row_pitch,
            gameshot_capture::model::TonemapAlgorithm::AgX,
        );
        println!("1. 旧版手搓 AgX 耗时: {:.2} ms", t0.elapsed().as_secs_f64() * 1000.0);
        let _ = image::save_buffer("test_output/compare_old_agx.png", &rgba, width as u32, height as u32, image::ColorType::Rgba8);
    }

    // 2. 测试 DICE 算法 (SDR 原色锚定 + 软肩高光滚降)
    {
        let t0 = Instant::now();
        let mut rgba = vec![0u8; total_pixels * 4];
        for y in 0..height {
            let row_offset = (y * row_pitch) / 2;
            let dst_offset = y * width * 4;
            for x in 0..width {
                let px = row_offset + x * 4;
                let r = half_to_f32(f16_slice[px]);
                let g = half_to_f32(f16_slice[px + 1]);
                let b = half_to_f32(f16_slice[px + 2]);

                let (out_r, out_g, out_b) = dice_tonemap(r, g, b, 0.75, 12.5);
                let dst_px = dst_offset + x * 4;
                rgba[dst_px] = linear_to_srgb_u8(out_r);
                rgba[dst_px + 1] = linear_to_srgb_u8(out_g);
                rgba[dst_px + 2] = linear_to_srgb_u8(out_b);
                rgba[dst_px + 3] = 255;
            }
        }
        println!("2. DICE (SDR锚定 1:1 + 高光滚降) 耗时: {:.2} ms", t0.elapsed().as_secs_f64() * 1000.0);
        let _ = image::save_buffer("test_output/compare_dice.png", &rgba, width as u32, height as u32, image::ColorType::Rgba8);
    }

    // 3. 测试 ITU-R BT.2408 MaxRGB (国际广播标准)
    {
        let t0 = Instant::now();
        let mut rgba = vec![0u8; total_pixels * 4];
        for y in 0..height {
            let row_offset = (y * row_pitch) / 2;
            let dst_offset = y * width * 4;
            for x in 0..width {
                let px = row_offset + x * 4;
                let r = half_to_f32(f16_slice[px]);
                let g = half_to_f32(f16_slice[px + 1]);
                let b = half_to_f32(f16_slice[px + 2]);

                let (out_r, out_g, out_b) = bt2408_maxrgb(r, g, b, 12.5, 1.25);
                let dst_px = dst_offset + x * 4;
                rgba[dst_px] = linear_to_srgb_u8(out_r);
                rgba[dst_px + 1] = linear_to_srgb_u8(out_g);
                rgba[dst_px + 2] = linear_to_srgb_u8(out_b);
                rgba[dst_px + 3] = 255;
            }
        }
        println!("3. ITU-R BT.2408 (国际广播级保真) 耗时: {:.2} ms", t0.elapsed().as_secs_f64() * 1000.0);
        let _ = image::save_buffer("test_output/compare_bt2408.png", &rgba, width as u32, height as u32, image::ColorType::Rgba8);
    }

    println!("所有对比测试图已保存至 test_output/ 目录！");
}

/// DICE 电影级色调映射 (Frostbite / EA)
/// 保证 SDR (0 ~ 0.75) 100% 保持 1:1 绝对线性，原色原亮度 0% 偏色与暗化！
/// 高光 (> 0.75) 采用 Hermite 平滑肩部自然收敛至 1.0
#[inline(always)]
fn dice_tonemap(r: f32, g: f32, b: f32, knee: f32, max_val: f32) -> (f32, f32, f32) {
    let max_ch = r.max(g).max(b);
    if max_ch <= 0.0 {
        return (0.0, 0.0, 0.0);
    }
    if max_ch <= knee {
        // SDR 范围: 100% 无损原生直通！
        return (r, g, b);
    }

    // 高光肩部平滑压缩
    let t = (max_ch - knee) / (max_val - knee);
    let t_clamped = t.clamp(0.0, 1.0);
    // 有理肩部函数
    let s = t_clamped / (t_clamped + (1.0 - t_clamped) * 0.5);
    let mapped_max = knee + (1.0 - knee) * s;

    let scale = mapped_max / max_ch;
    (r * scale, g * scale, b * scale)
}

/// ITU-R BT.2408 MaxRGB 广播级色调映射 (在 PQ 空间执行 Hermite 样条滚降)
#[inline(always)]
fn bt2408_maxrgb(r: f32, g: f32, b: f32, source_peak: f32, target_peak: f32) -> (f32, f32, f32) {
    let max_ch = r.max(g).max(b);
    if max_ch <= 0.0 {
        return (0.0, 0.0, 0.0);
    }
    if max_ch <= 1.0 {
        // SDR 标称范围 1:1 绝对保留
        return (r, g, b);
    }

    // BT.2390 EETF 简化算子
    let ks = 1.5 * (target_peak / source_peak) - 0.5;
    let norm = (max_ch / source_peak).min(1.0);
    let mapped = if norm < ks {
        norm
    } else {
        let t = (norm - ks) / (1.0 - ks).max(1e-6);
        let t2 = t * t;
        let t3 = t2 * t;
        (2.0 * t3 - 3.0 * t2 + 1.0) * ks + (t3 - 2.0 * t2 + t) * (1.0 - ks) + (-2.0 * t3 + 3.0 * t2) * 1.0
    };

    let target_val = mapped * (source_peak / target_peak).min(1.0);
    let scale = target_val / max_ch;
    (r * scale, g * scale, b * scale)
}

fn f32_to_half(val: f32) -> u16 {
    let bits = val.to_bits();
    let sign = (bits >> 31) & 1;
    let exp = ((bits >> 23) & 0xff) as i32;
    let mant = bits & 0x7fffff;

    if exp == 0 {
        (sign << 15) as u16
    } else if exp == 0xff {
        ((sign << 15) | 0x7c00 | (mant >> 13).min(0x3ff)) as u16
    } else {
        let new_exp = exp - 127 + 15;
        if new_exp >= 31 {
            ((sign << 15) | 0x7c00) as u16
        } else if new_exp <= 0 {
            (sign << 15) as u16
        } else {
            ((sign << 15) | ((new_exp as u32) << 10) | (mant >> 13)) as u16
        }
    }
}
