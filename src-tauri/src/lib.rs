//! GameShot 微内核装配中心 (仅负责日志、服务、协议与领域插件装配)

mod logging;
mod modules;
mod protocol;
mod tray;

use modules::capture::service::CaptureService;
use modules::config::service::ConfigService;
use modules::system::service::SystemService;
use modules::updater::service::UpdaterService;
use tracing::info;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let log_path = logging::init_logging();
    info!("🚀 [GameShot] 正在启动微内核 (日志: {:?})...", log_path);

    let config_service = ConfigService::new();
    let capture_service = CaptureService::new(config_service.config_ref());
    let system_service = SystemService::new();
    let updater_service = UpdaterService::new();

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if args.iter().any(|arg| arg == "--silent") {
                info!("🤫 [SingleInstance] 检测到重复的 --silent 启动请求，保持静默常驻");
                return;
            }
            info!("🪟 [SingleInstance] 检测到重复启动，正在唤起主窗口");
            tray::show_main_window(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(modules::config::init(config_service.clone()))
        .plugin(modules::capture::init(capture_service.clone()))
        .plugin(modules::system::init(system_service))
        .plugin(modules::updater::init(updater_service))
        .plugin(modules::input::init(config_service.clone(), capture_service));

    protocol::register_media_protocols(builder, config_service.config_ref())
        .invoke_handler(tauri::generate_handler![
            modules::config::commands::get_config,
            modules::config::commands::save_config,
            modules::config::commands::reset_config,
            modules::capture::commands::trigger_capture,
            modules::capture::commands::get_recent_captures,
            modules::capture::commands::get_display_info,
            modules::input::commands::start_recording_shortcut,
            modules::input::commands::cancel_recording_shortcut,
            modules::input::commands::set_shortcut,
            modules::input::commands::get_current_shortcut,
            modules::input::commands::is_recording,
            modules::input::commands::get_device_status,
            modules::system::commands::open_capture_folder,
            modules::system::commands::open_log_folder,
            modules::system::commands::open_file_in_viewer,
            modules::system::commands::open_game_bar_settings,
            modules::system::commands::select_directory,
            modules::system::commands::set_autostart,
            modules::system::commands::get_autostart,
            modules::system::commands::minimize_window,
            modules::system::commands::close_window,
            modules::system::commands::get_game_dvr_status,
            modules::system::commands::set_game_dvr_enabled,
            modules::updater::commands::get_updater_runtime_info,
            modules::updater::commands::check_update,
            modules::updater::commands::download_and_install_update,
            modules::updater::commands::open_release_page,
        ])
        .setup(|app| {
            tray::setup_tray_and_startup(app)?;
            info!("✨ [GameShot] 微内核与各领域插件装配完成！");
            Ok(())
        })
        .on_window_event(|window, event| tray::handle_window_event(window, event))
        .run(tauri::generate_context!())
        .expect("运行 GameShot 桌面应用失败");
}
