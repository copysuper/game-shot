//! gameshot-capture 独立终端测试 CLI 工具
//!
//! 用于在命令行中独立调用 DXGI DDA 显存直取、格式检测、编码以及微光反馈

use gameshot_capture::dxgi::DxgiCapturer;
use gameshot_capture::encoder::{encode_hdr_avif, encode_sdr_image};
use gameshot_capture::feedback::{play_shutter_sound, show_shutter_overlay};
use gameshot_capture::model::{ScreenColorFormat, SdrFormat};
use std::fs::File;
use std::io::Write;
use std::path::Path;
use tracing::{info, Level};
use tracing_subscriber::FmtSubscriber;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let subscriber = FmtSubscriber::builder()
        .with_max_level(Level::DEBUG)
        .finish();
    tracing::subscriber::set_global_default(subscriber).expect("设置全局日志追踪失败");

    println!("============================================================");
    println!("📸 GameShot Capture CLI (DXGI DDA 直取 + 编码 + 快门反馈)");
    println!("============================================================\n");

    let out_dir = Path::new("test_output");
    if !out_dir.exists() {
        std::fs::create_dir_all(out_dir)?;
    }

    info!("0. 探测当前主桌面物理硬件显示器实时状态...");
    match gameshot_capture::probe_display_info() {
        Ok(info) => info!("📺 [Display Probe] 检测结果: {:?}", info),
        Err(e) => info!("⚠️ [Display Probe] 探测失败: {}", e),
    }

    info!("1. 触发零激活全屏微光 OSD 与快门提示音...");
    play_shutter_sound(100);
    show_shutter_overlay(80);

    info!("2. 初始化 DXGI DDA 显存直取捕获器...");
    let mut capturer = DxgiCapturer::new().map_err(|e| format!("初始化失败: {}", e))?;

    info!("3. 执行捕获并提取原始帧数据...");
    let frame = capturer.capture_frame().map_err(|e| format!("抓帧失败: {}", e))?;

    info!(
        "✅ 抓帧成功: 分辨率={}x{}, 色彩模式={:?}, 数据体积={} 字节",
        frame.width, frame.height, frame.format, frame.data.len()
    );

    match frame.format {
        ScreenColorFormat::HdrScRgbFp16 => {
            info!("4. 检测到 HDR 桌面，正在编码 10-bit HDR AVIF...");
            let f16_data = unsafe {
                std::slice::from_raw_parts(frame.data.as_ptr() as *const u16, frame.data.len() / 2)
            };
            let avif_bytes = encode_hdr_avif(
                frame.width,
                frame.height,
                f16_data,
                frame.row_pitch,
                90.0,
            )?;
            let avif_path = out_dir.join("cli_hdr_test.avif");
            let mut file = File::create(&avif_path)?;
            file.write_all(&avif_bytes)?;
            info!("🎉 HDR 截图保存成功: {:?} ({} KB)", avif_path, avif_bytes.len() / 1024);

            info!("5. 同时生成 AgX SDR 预览图用于直观比对...");
            let sdr_rgba = gameshot_capture::tonemap::tonemap_f16_to_rgba8(
                frame.width,
                frame.height,
                f16_data,
                frame.row_pitch,
                gameshot_capture::model::TonemapAlgorithm::AgX,
            );
            let png_bytes = encode_sdr_image(
                frame.width,
                frame.height,
                &sdr_rgba,
                SdrFormat::Png,
                90,
            )?;
            let png_path = out_dir.join("cli_hdr_tonemapped.png");
            let mut file = File::create(&png_path)?;
            file.write_all(&png_bytes)?;
            info!("🎉 AgX SDR 预览图保存成功: {:?} ({} KB)", png_path, png_bytes.len() / 1024);
        }
        ScreenColorFormat::SdrBgra8 => {
            info!("4. 检测到 SDR 桌面，正在转换为 PNG...");
            let mut rgba = vec![0u8; frame.width * frame.height * 4];
            gameshot_capture::swizzle_bgra_to_rgba(
                &frame.data,
                &mut rgba,
                frame.width,
                frame.height,
                frame.row_pitch,
            );
            let png_bytes = encode_sdr_image(
                frame.width,
                frame.height,
                &rgba,
                SdrFormat::Png,
                90,
            )?;
            let png_path = out_dir.join("cli_sdr_test.png");
            let mut file = File::create(&png_path)?;
            file.write_all(&png_bytes)?;
            info!("🎉 SDR 截图保存成功: {:?} ({} KB)", png_path, png_bytes.len() / 1024);
        }
    }

    println!("\n✅ CLI 测试执行完毕！");
    Ok(())
}
