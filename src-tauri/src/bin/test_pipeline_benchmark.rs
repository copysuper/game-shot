//! 全链路流水线性能与正确性基准测试 (JXR 原生编码 + DICE 色调映射 + 极速 PNG)

use gameshot_capture::encoder::{encode_hdr_jxr, encode_sdr_image};
use gameshot_capture::model::{SdrFormat, TonemapAlgorithm};
use gameshot_capture::tonemap::tonemap_f16_to_rgba8;
use std::path::Path;
use std::time::Instant;
use windows::core::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;

#[inline]
fn f32_to_half(val: f32) -> u16 {
    let bits = val.to_bits();
    let sign = (bits >> 16) & 0x8000;
    let exp = ((bits >> 23) & 0xff) as i32;
    let mant = bits & 0x7fffff;

    if exp == 255 {
        (sign | 0x7c00 | (mant >> 13).min(0x3ff)) as u16
    } else if exp > 142 {
        (sign | 0x7c00) as u16
    } else if exp < 113 {
        0
    } else {
        let new_exp = (exp - 112) << 10;
        let new_mant = mant >> 13;
        (sign | (new_exp as u32) | new_mant) as u16
    }
}

fn main() -> Result<()> {
    println!("============================================================");
    println!("🚀 GameShot 全链路 HDR 管线性能基准测试 (JXR vs AVIF & DICE)");
    println!("============================================================");

    let width = 2560usize;
    let height = 1440usize;
    let row_pitch = width * 8; // 4 * 2 bytes = 8 bytes per pixel
    let mut fp16_data = vec![0u16; width * height * 4];

    // 构造极具代表性的 HDR 测试场景 (包含 0.0 暗部, 1.0 参考白, 3.0~12.5 浪花/太阳强高光)
    for y in 0..height {
        let yr = y as f32 / height as f32;
        for x in 0..width {
            let xr = x as f32 / width as f32;
            let idx = (y * width + x) * 4;

            let (r, g, b) = if yr < 0.25 {
                // UI 文本区: 标准 1.0 (80 nits 满血纸白纯白)
                (1.0, 1.0, 1.0)
            } else if yr < 0.6 {
                // 游戏 SDR 场景: 0.1 ~ 0.8
                let lum = xr * 0.8 + 0.1;
                (lum * 0.9, lum * 0.85, lum)
            } else if yr < 0.85 {
                // 水面与浪花过渡区: 0.9 ~ 3.5 (测试高光去饱和 Path-to-White)
                let lum = 0.9 + xr * 2.6;
                (lum * (0.8 + 0.2 * xr), lum * 0.95, lum * 1.0)
            } else {
                // 太阳与极端高光: 3.5 ~ 12.5 (1000 nits)
                let lum = 3.5 + xr * 9.0;
                (lum * 1.0, lum * 0.98, lum * 0.9)
            };

            fp16_data[idx] = f32_to_half(r);
            fp16_data[idx + 1] = f32_to_half(g);
            fp16_data[idx + 2] = f32_to_half(b);
            fp16_data[idx + 3] = f32_to_half(1.0);
        }
    }

    std::fs::create_dir_all("test_output").ok();

    // 1. 测试 WIC JPEG XR (.jxr) 编码性能
    println!("\n📸 [1/3] 测试 WIC JPEG XR (.jxr) 硬件极速编码...");
    let t_jxr = Instant::now();
    let jxr_bytes = encode_hdr_jxr(width, height, &fp16_data, row_pitch, 100.0)
        .expect("JXR 编码失败");
    let jxr_time = t_jxr.elapsed().as_secs_f64() * 1000.0;
    std::fs::write("test_output/benchmark_hdr.jxr", &jxr_bytes).unwrap();
    println!("  ✅ WIC JXR 耗时: {:.2} ms | 体积: {} KB", jxr_time, jxr_bytes.len() / 1024);

    // 2. 验证生成的 .jxr 文件是否能被 WIC 正常解码
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED).ok();
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let h_path = HSTRING::from(Path::new("test_output/benchmark_hdr.jxr").canonicalize().unwrap().as_os_str());
        let decoder = factory.CreateDecoderFromFilename(
            &h_path,
            None,
            windows::Win32::Foundation::GENERIC_READ,
            WICDecodeMetadataCacheOnDemand,
        )?;
        let frame = decoder.GetFrame(0)?;
        let mut dec_w = 0u32;
        let mut dec_h = 0u32;
        frame.GetSize(&mut dec_w, &mut dec_h)?;
        println!("  ✅ WIC JXR 解码验证成功！解析分辨率: {}x{}", dec_w, dec_h);
        assert_eq!(dec_w as usize, width);
        assert_eq!(dec_h as usize, height);
    }

    // 3. 测试 DICE 色调映射性能
    println!("\n🎨 [2/3] 测试 DICE 寒霜色调映射算法 (含 Path-to-White 高光去饱和)...");
    let t_tm = Instant::now();
    let sdr_rgba = tonemap_f16_to_rgba8(width, height, &fp16_data, row_pitch, TonemapAlgorithm::Dice);
    let tm_time = t_tm.elapsed().as_secs_f64() * 1000.0;
    println!("  ✅ DICE 色调映射耗时: {:.2} ms", tm_time);

    // 验证 UI 文本区是否达到 255 纯白直通
    let text_r = sdr_rgba[0];
    let text_g = sdr_rgba[1];
    let text_b = sdr_rgba[2];
    println!("  ✅ 1.0 参考白映射结果: R={}, G={}, B={} (应接近 255 无损纸白)", text_r, text_g, text_b);
    assert!(text_r >= 250 && text_g >= 250 && text_b >= 250, "1.0 参考白映射不正确");

    // 4. 测试极速 PNG 编码性能
    println!("\n🖼️ [3/3] 测试极速 PNG 编码 (Fast Compression + Sub Filter)...");
    let t_png = Instant::now();
    let png_bytes = encode_sdr_image(width, height, &sdr_rgba, SdrFormat::Png, 100)
        .expect("PNG 编码失败");
    let png_time = t_png.elapsed().as_secs_f64() * 1000.0;
    std::fs::write("test_output/benchmark_sdr.png", &png_bytes).unwrap();
    println!("  ✅ 极速 PNG 耗时: {:.2} ms | 体积: {} KB", png_time, png_bytes.len() / 1024);

    let total_jxr_pipeline = jxr_time + tm_time + png_time;
    println!("\n============================================================");
    println!("🎯 双轨流水线总耗时 (JXR 原图 + DICE SDR PNG): {:.2} ms", total_jxr_pipeline);
    println!("   - JXR 耗时:  {:.2} ms ({:.1}%)", jxr_time, jxr_time / total_jxr_pipeline * 100.0);
    println!("   - DICE 耗时: {:.2} ms ({:.1}%)", tm_time, tm_time / total_jxr_pipeline * 100.0);
    println!("   - PNG 耗时:  {:.2} ms ({:.1}%)", png_time, png_time / total_jxr_pipeline * 100.0);
    println!("============================================================");

    Ok(())
}
