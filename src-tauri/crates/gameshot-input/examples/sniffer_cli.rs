//! gameshot-input 独立终端测试 CLI 工具
//!
//! 用于在命令行中实时监听手柄与键盘按键输入，验证底层 RawInput HID 与键盘低级钩子

use crossbeam_channel::unbounded;
use gameshot_input::model::{InputEvent, TriggerKey};
use gameshot_input::sniffer::InputSniffer;
use std::thread::sleep;
use std::time::Duration;
use tracing::{info, Level};
use tracing_subscriber::FmtSubscriber;

fn main() {
    // 初始化格式化日志追踪
    let subscriber = FmtSubscriber::builder()
        .with_max_level(Level::DEBUG)
        .finish();
    tracing::subscriber::set_global_default(subscriber).expect("设置全局日志追踪失败");

    println!("============================================================");
    println!("🎮 GameShot Input Sniffer CLI (按 Ctrl+C 退出)");
    println!("支持测试：Xbox 物理 Share 键、键盘 F12/PrintScreen、录制多态热键");
    println!("============================================================\n");

    let (sender, receiver) = unbounded::<InputEvent>();

    // 默认监听 Xbox Share 键
    let initial_trigger = TriggerKey::xbox_share();

    let sniffer = InputSniffer::start(initial_trigger, sender);

    println!("正在后台监听输入事件... (5秒后将自动开启按键录制演示)");

    // 另起一个线程在 5 秒后演示开启录制模式
    let recording_trigger = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let rt_clone = recording_trigger.clone();
    std::thread::spawn(move || {
        sleep(Duration::from_secs(5));
        rt_clone.store(true, std::sync::atomic::Ordering::SeqCst);
    });

    let mut recorded_mode_started = false;

    loop {
        if recording_trigger.load(std::sync::atomic::Ordering::SeqCst) && !recorded_mode_started {
            recorded_mode_started = true;
            println!("\n🔴 [CLI] 开启热键录制模式！请按下键盘任意按键或手柄任意按键...");
            sniffer.start_recording();
        }

        if let Ok(event) = receiver.recv_timeout(Duration::from_millis(100)) {
            match event {
                InputEvent::TriggerFired(key) => {
                    info!("🚀 [CLI] 收到截图触发信号: {:?}", key);
                }
                InputEvent::KeyRecorded(key) => {
                    info!("🎯 [CLI] 录制成功获取新快捷键: {:?}", key);
                    println!("✅ 快捷键已重定向为: {:?}，退出录制模式恢复监听", key);
                    sniffer.set_target_trigger(key);
                }
                InputEvent::RecordingCancelled => {
                    info!("⚪ [CLI] 用户按下 Esc 取消了录制");
                }
                InputEvent::DeviceStatusChanged { connected, device_name } => {
                    info!("🔌 [CLI] 设备状态变动: 设备={}, 已连接={}", device_name, connected);
                }
                InputEvent::DisplayChanged => {
                    info!("🖥️ [CLI] 收到系统显示模式变更事件 (WM_DISPLAYCHANGE)");
                }
            }
        }
    }
}
