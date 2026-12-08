//! gameshot-capture 独立终端测试 CLI 工具

use gameshot_capture::dxgi::DxgiCapturer;
use gameshot_capture::feedback::{play_shutter_sound, show_shutter_overlay};
use gameshot_capture::model::{HdrFormat, ScreenColorFormat, SdrFormat};
use gameshot_capture::pipeline::{get_hdr_pipeline, get_sdr_pipeline};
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
    println!("📸 GameShot Capture CLI (DXGI DDA 直取 + AgX + Ultra HDR v1)");
    println!("============================================================\n");

    let out_dir = Path::new("test_output");
    if !out_dir.exists() {
        std::fs::create_dir_all(out_dir)?;
    }

    info!("0. 探测主显示器实时硬件状态...");
    match gameshot_capture::probe_display_info() {
        Ok(info) => info!("📺 [Display Probe] 检测结果: {:?}", info),
        Err(e) => info!("⚠️ [Display Probe] 探测失败: {}", e),
    }

    info!("1. 触发快门音与微光反馈...");
    play_shutter_sound(80);
    show_shutter_overlay(80);

    info!("2. 初始化 DXGI DDA 捕获器并抓帧...");
    let mut capturer = DxgiCapturer::new()?;
    let frame = capturer.capture_frame()?;

    info!(
        "✅ 抓帧成功: {}x{}, 格式={:?}, SDR白点倍率={:.2}x",
        frame.width, frame.height, frame.format, frame.sdr_white_scale
    );

    let sdr_out = get_sdr_pipeline(SdrFormat::Png).process(&frame, 90)?;
    let png_path = out_dir.join(format!("cli_capture_test.{}", sdr_out.primary.extension));
    File::create(&png_path)?.write_all(&sdr_out.primary.data)?;
    info!("🎉 SDR PNG 保存成功: {:?} ({} KB)", png_path, sdr_out.primary.data.len() / 1024);

    if frame.format == ScreenColorFormat::HdrScRgbFp16 {
        let hdr_out = get_hdr_pipeline(HdrFormat::UltraHdr).process(&frame, 92)?;
        let uhdr_path = out_dir.join("cli_capture_ultrahdr.jpg");
        File::create(&uhdr_path)?.write_all(&hdr_out.primary.data)?;
        info!(
            "🌈 Ultra HDR v1 保存成功: {:?} ({} KB)",
            uhdr_path,
            hdr_out.primary.data.len() / 1024
        );
    }

    Ok(())
}
