//! GameShot 微内核装配中心 (<40行核心生命周期调度)

mod modules;

use modules::capture::service::CaptureService;
use modules::config::service::ConfigService;
use modules::system::service::SystemService;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, WindowEvent};
use tracing::info;
use tracing_subscriber::EnvFilter;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // 1. 初始化结构化日志追踪门面
    let _ = tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .try_init();

    info!("🚀 [GameShot] 正在启动微内核...");

    // 2. 构造跨领域核心业务服务
    let config_service = ConfigService::new();
    let capture_service = CaptureService::new(config_service.config_ref());
    let system_service = SystemService::new();

    let cfg_for_input = config_service.clone();
    let cap_for_input = capture_service.clone();

    // 3. 构建应用微内核与插件链
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(modules::config::init(config_service))
        .plugin(modules::capture::init(capture_service))
        .plugin(modules::system::init(system_service))
        .plugin(modules::input::init(cfg_for_input, cap_for_input))
        .invoke_handler(tauri::generate_handler![
            modules::config::commands::get_config,
            modules::config::commands::save_config,
            modules::config::commands::reset_config,
            modules::capture::commands::trigger_capture,
            modules::capture::commands::get_recent_captures,
            modules::input::commands::start_recording_shortcut,
            modules::input::commands::cancel_recording_shortcut,
            modules::input::commands::set_shortcut,
            modules::input::commands::get_current_shortcut,
            modules::input::commands::is_recording,
            modules::system::commands::open_capture_folder,
            modules::system::commands::open_file_in_viewer,
            modules::system::commands::open_game_bar_settings,
            modules::system::commands::select_directory,
            modules::system::commands::set_autostart,
            modules::system::commands::get_autostart,
            modules::system::commands::minimize_window,
            modules::system::commands::close_window,
        ])
        .setup(|app| {
            // 4. 构建系统托盘图标与上下文菜单
            let show_item = MenuItem::with_id(app, "show", "显示主窗口", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "退出 GameShot", true, None::<&str>)?;
            let tray_menu = Menu::with_items(app, &[&show_item, &quit_item])?;

            let _tray = TrayIconBuilder::new()
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("GameShot - 高保真游戏截图工具")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.unminimize();
                            let _ = w.set_focus();
                        }
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.unminimize();
                            let _ = w.set_focus();
                        }
                    }
                })
                .build(app)?;

            info!("✨ [GameShot] 微内核与各领域插件装配完成！");
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                // 读取当前配置，若开启最小化到托盘则隐藏窗口而不退出进程
                let config_service = window.state::<ConfigService>();
                if config_service.get_config().close_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                    info!("📥 [GameShot] 拦截窗口关闭事件，已隐藏至系统托盘");
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("运行 GameShot 桌面应用失败");
}
