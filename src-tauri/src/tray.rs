//! 系统托盘、静默自启控制与主窗口生命周期事件处理

use crate::modules::config::service::ConfigService;
use crate::modules::system::service::SystemService;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, Manager, Runtime, Window, WindowEvent};
use tracing::{debug, info};

/// 记录主窗口内嵌 WebView2 当前是否处于隐藏状态，避免常规窗口缩放时重复跨线程调用 Win32 状态查询
static MAIN_WEBVIEW_HIDDEN: AtomicBool = AtomicBool::new(false);

/// 同步切换窗口内所有 WebView2 视图的可见性（触发底层 `SetIsVisible`，使 `document.visibilityState` 准确切换并停止后台 GPU 合成）
fn set_window_webviews_visible<R: Runtime>(window: &Window<R>, visible: bool) {
    if visible {
        if MAIN_WEBVIEW_HIDDEN.swap(false, Ordering::SeqCst) {
            for webview in window.webviews() {
                let _ = webview.show();
            }
            debug!("👁️ [Tray] 已恢复 WebView2 视图可见性");
        }
    } else if !MAIN_WEBVIEW_HIDDEN.swap(true, Ordering::SeqCst) {
        for webview in window.webviews() {
            let _ = webview.hide();
        }
        debug!("💤 [Tray] 已隐藏 WebView2 视图以停止后台 GPU 合成");
    }
}

/// 恢复并置顶聚焦主窗口（供系统托盘交互与单实例二次启动唤起共用）
pub fn show_main_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_webview_window("main") {
        MAIN_WEBVIEW_HIDDEN.store(false, Ordering::SeqCst);
        let _ = w.as_ref().show();
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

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
            "show" => show_main_window(app),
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
                show_main_window(tray.app_handle());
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
            let _ = w.as_ref().hide();
            MAIN_WEBVIEW_HIDDEN.store(true, Ordering::SeqCst);
        }
        info!("🤫 [Startup] 检测到 --silent 启动模式，主窗口与 WebView2 已静默隐藏至托盘");
        app.state::<SystemService>().trim_memory_working_set_async();
    }

    Ok(())
}

/// 拦截主窗口生命周期事件：隐藏至托盘或最小化时同步隐藏 WebView2 以停止后台 GPU 合成，恢复时同步显示
pub fn handle_window_event<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    match event {
        WindowEvent::CloseRequested { api, .. } => {
            let config_service = window.state::<ConfigService>();
            if config_service.get_config().close_to_tray {
                api.prevent_close();
                let _ = window.hide();
                set_window_webviews_visible(window, false);
                info!("📥 [GameShot] 拦截窗口关闭事件，已隐藏至系统托盘");
                let system_service = window.state::<SystemService>();
                system_service.trim_memory_working_set_async();
            } else {
                info!("🚪 [GameShot] 用户触发窗口关闭，正在退出应用程序...");
                window.app_handle().exit(0);
            }
        }
        WindowEvent::Resized(size) => {
            if size.width == 0 && size.height == 0 {
                if !MAIN_WEBVIEW_HIDDEN.load(Ordering::Relaxed)
                    && window.is_minimized().unwrap_or(false)
                {
                    set_window_webviews_visible(window, false);
                }
            } else if MAIN_WEBVIEW_HIDDEN.load(Ordering::Relaxed)
                && window.is_visible().unwrap_or(false)
                && !window.is_minimized().unwrap_or(false)
            {
                set_window_webviews_visible(window, true);
            }
        }
        WindowEvent::Focused(true) => {
            if MAIN_WEBVIEW_HIDDEN.load(Ordering::Relaxed)
                && window.is_visible().unwrap_or(false)
                && !window.is_minimized().unwrap_or(false)
            {
                set_window_webviews_visible(window, true);
            }
        }
        _ => {}
    }
}
