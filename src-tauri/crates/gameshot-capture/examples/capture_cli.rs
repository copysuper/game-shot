//! gameshot-capture 独立终端测试 CLI 工具
//!
//! 用于在命令行中独立调用 DXGI DDA 显存直取、格式检测、Pipeline 编码以及微光反馈

use gameshot_capture::dxgi::DxgiCapturer;
use gameshot_capture::feedback::{play_shutter_sound, show_shutter_overlay};
use gameshot_capture::model::ImageFormat;
use gameshot_capture::pipeline::get_pipeline;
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
    println!("📸 GameShot Capture CLI (DXGI DDA 直取 + Pipeline 编码 + 快门反馈)");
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

    info!("4. 执行 Pipeline 编码 (PNG)...");
    let pipeline = get_pipeline(ImageFormat::Png);
    let output = pipeline.process(&frame, 90)?;

    let png_path = out_dir.join(format!("cli_capture_test.{}", output.primary.extension));
    let mut file = File::create(&png_path)?;
    file.write_all(&output.primary.data)?;
    info!("🎉 截图保存成功: {:?} ({} KB)", png_path, output.primary.data.len() / 1024);

    println!("\n✅ CLI 测试执行完毕！");
    Ok(())
}
