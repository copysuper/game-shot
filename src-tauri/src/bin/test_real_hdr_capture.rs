//! 实时抓取真实屏幕画面并验证 HDR AVIF 与 SDR PNG 双轨输出

use gameshot_capture::dxgi::DxgiCapturer;
use gameshot_capture::encoder::{encode_hdr_avif, encode_sdr_image};
use gameshot_capture::model::{ScreenColorFormat, SdrFormat, TonemapAlgorithm};
use gameshot_capture::tonemap::tonemap_f16_to_rgba8;
use std::time::Instant;

fn main() {
    println!("============================================================");
    println!("📸 GameShot - 真实屏幕 HDR/SDR 双轨全管线基准测试");
    println!("============================================================");

    // 1. 初始化 DXGI 捕获器
    let mut capturer = DxgiCapturer::new().expect("DXGI 捕获器初始化失败");

    // 2. 抓取真实屏幕当前帧
    let t_cap = Instant::now();
    let frame = capturer.capture_frame().expect("抓取屏幕帧失败");
    let cap_cost = t_cap.elapsed();

    println!("  ⚡ 显存抓帧耗时: {:.2} ms", cap_cost.as_secs_f64() * 1000.0);
    println!("     - 分辨率: {}x{}", frame.width, frame.height);
    println!("     - 色彩格式: {:?}", frame.format);

    std::fs::create_dir_all("test_output").ok();

    match frame.format {
        ScreenColorFormat::HdrScRgbFp16 => {
            let f16_slice = unsafe {
                std::slice::from_raw_parts(frame.data.as_ptr() as *const u16, frame.data.len() / 2)
            };

            // 3. AgX 色调映射 SDR 预览图
            let t_tm = Instant::now();
            let sdr_rgba = tonemap_f16_to_rgba8(
                frame.width,
                frame.height,
                f16_slice,
                frame.row_pitch,
                TonemapAlgorithm::AgX,
            );
            println!("  🎨 AgX 色调映射耗时: {:.2} ms", t_tm.elapsed().as_secs_f64() * 1000.0);

            // 4. 编码 SDR PNG
            let t_sdr = Instant::now();
            let sdr_bytes = encode_sdr_image(
                frame.width,
                frame.height,
                &sdr_rgba,
                SdrFormat::Png,
                90,
            ).expect("SDR PNG 编码失败");
            std::fs::write("test_output/live_hdr_sdr_preview.png", &sdr_bytes).unwrap();
            println!(
                "  🖼️ SDR PNG 预览图已保存: test_output/live_hdr_sdr_preview.png (耗时: {:.2} ms, 体积: {} KB)",
                t_sdr.elapsed().as_secs_f64() * 1000.0,
                sdr_bytes.len() / 1024
            );

            // 5. 编码 10-bit HDR AVIF
            let t_hdr = Instant::now();
            let avif_bytes = encode_hdr_avif(
                frame.width,
                frame.height,
                f16_slice,
                frame.row_pitch,
                90.0,
            ).expect("10-bit HDR AVIF 编码失败");
            let hdr_cost = t_hdr.elapsed();
            std::fs::write("test_output/live_hdr_sample.avif", &avif_bytes).unwrap();
            println!(
                "  🌈 10-bit 真 HDR10 AVIF 已保存: test_output/live_hdr_sample.avif (耗时: {:.2} ms, 体积: {} KB)",
                hdr_cost.as_secs_f64() * 1000.0,
                avif_bytes.len() / 1024
            );
        }
        ScreenColorFormat::SdrBgra8 => {
            println!("  ℹ️ 当前显示器处于 SDR 模式");
            let mut rgba = vec![0u8; frame.width * frame.height * 4];
            gameshot_capture::swizzle_bgra_to_rgba(
                &frame.data,
                &mut rgba,
                frame.width,
                frame.height,
                frame.row_pitch,
            );
            let sdr_bytes = encode_sdr_image(
                frame.width,
                frame.height,
                &rgba,
                SdrFormat::Png,
                90,
            ).expect("SDR PNG 编码失败");
            std::fs::write("test_output/live_sdr_sample.png", &sdr_bytes).unwrap();
            println!("  🖼️ SDR PNG 已保存至 test_output/live_sdr_sample.png (体积: {} KB)", sdr_bytes.len() / 1024);
        }
    }

    println!("============================================================");
    println!("🎉 全管线基准测试执行成功！");
    println!("============================================================");
}
