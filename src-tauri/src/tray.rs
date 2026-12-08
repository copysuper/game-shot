//! 系统托盘、静默自启控制与主窗口生命周期事件处理

use crate::modules::config::service::ConfigService;
use crate::modules::system::service::SystemService;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, Manager, Runtime, Window, WindowEvent};
use tracing::info;

/// 初始化系统托盘并在 `--silent` + `silent_autostart` 时保持窗口隐藏常驻后台
pub fn setup_tray_and_startup<R: Runtime>(app: &mut App<R>) -> Result<(), Box<dyn std::error::Error>> {
    let show_item = MenuItem::with_id(app, "show", "显示主窗口", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "退出 GameShot", true, None::<&str>)?;
    let tray_menu = Menu::with_items(app, &[&show_item, &quit_item])?;

    let mut tray_builder = TrayIconBuilder::new()
        .menu(&tray_menu)
        .show_menu_on_left_click(false)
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
        });

    if let Some(icon) = app.default_window_icon() {
        tray_builder = tray_builder.icon(icon.clone());
    }
    tray_builder.build(app)?;

    // 若携带 --silent 启动参数且配置开启了静默自启，隐藏主窗口并修剪内存
    let is_silent_arg = std::env::args().any(|arg| arg == "--silent");
    let config = app.state::<ConfigService>().get_config();
    app.state::<SystemService>()
        .reconcile_autostart_on_startup(config.autostart, config.silent_autostart);
    if is_silent_arg && config.silent_autostart {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.hide();
            info!("🤫 [Startup] 检测到 --silent 启动模式，主窗口已静默隐藏至托盘");
        }
        app.state::<SystemService>().trim_memory_working_set_async();
    }

    Ok(())
}

/// 拦截主窗口关闭事件，按配置隐藏至系统托盘或退出应用程序
pub fn handle_window_event<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event {
        let config_service = window.state::<ConfigService>();
        if config_service.get_config().close_to_tray {
            api.prevent_close();
            let _ = window.hide();
            info!("📥 [GameShot] 拦截窗口关闭事件，已隐藏至系统托盘");
            let system_service = window.state::<SystemService>();
            system_service.trim_memory_working_set_async();
        } else {
            info!("🚪 [GameShot] 用户触发窗口关闭，正在退出应用程序...");
            window.app_handle().exit(0);
        }
    }
}
