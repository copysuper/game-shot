//! 系统级服务 (资源管理器交互、注册表自启动、Game Bar 引导与目录选择)

use std::path::Path;
use std::process::Command;
use tracing::info;
use windows::core::{w, PCWSTR};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
};

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const APP_NAME: PCWSTR = w!("GameShot");

/// 系统服务
#[derive(Clone, Default)]
pub struct SystemService;

impl SystemService {
    pub fn new() -> Self {
        Self
    }

    /// 在 Windows 资源管理器中打开指定目录
    pub fn open_folder(&self, folder_path: &str) -> Result<(), String> {
        let path = Path::new(folder_path);
        if !path.exists() {
            let _ = std::fs::create_dir_all(path);
        }

        info!("📂 [SystemService] 正在资源管理器中打开目录: {}", folder_path);
        Command::new("explorer.exe")
            .arg(folder_path)
            .spawn()
            .map_err(|e| format!("启动资源管理器失败: {:?}", e))?;
        Ok(())
    }

    /// 在资源管理器中直接定位日志文件夹
    pub fn open_log_folder(&self) -> Result<(), String> {
        let log_dir = dirs::data_local_dir()
            .map(|d| d.join("GameShot").join("logs"))
            .unwrap_or_else(|| std::path::PathBuf::from("logs"));
        if !log_dir.exists() {
            let _ = std::fs::create_dir_all(&log_dir);
        }
        self.open_folder(&log_dir.to_string_lossy())
    }

    /// 在默认看图软件中打开指定图片文件
    pub fn open_file(&self, file_path: &str) -> Result<(), String> {
        info!("🖼️ [SystemService] 正在打开图片文件: {}", file_path);
        Command::new("explorer.exe")
            .arg(file_path)
            .spawn()
            .map_err(|e| format!("打开文件失败: {:?}", e))?;
        Ok(())
    }

    /// 一键唤起 Windows 系统 Game Bar 捕获设置 (`ms-settings:gaming-gamedvr`)
    pub fn open_game_bar_settings(&self) -> Result<(), String> {
        info!("⚙️ [SystemService] 正在唤起 Windows 游戏捕获设置面板...");
        Command::new("explorer.exe")
            .arg("ms-settings:gaming-gamedvr")
            .spawn()
            .map_err(|e| format!("唤起系统设置面板失败: {:?}", e))?;
        Ok(())
    }

    /// 调起系统原生文件夹选择弹窗
    pub fn select_directory(&self) -> Result<Option<String>, String> {
        info!("📁 [SystemService] 正在调起系统文件夹选择器...");
        let script = "Add-Type -AssemblyName System.Windows.Forms; $f = New-Object System.Windows.Forms.FolderBrowserDialog; $f.Description = '选择 GameShot 截图保存主目录'; if($f.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK){ Write-Output $f.SelectedPath }";
        let output = Command::new("powershell")
            .args(["-NoProfile", "-Command", script])
            .output()
            .map_err(|e| format!("调起文件夹选择器失败: {:?}", e))?;

        let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if path.is_empty() {
            Ok(None)
        } else {
            info!("✅ [SystemService] 用户已选择新存储路径: {}", path);
            Ok(Some(path))
        }
    }

    /// 设置开机自启动 (注册表 HKCU\Software\Microsoft\Windows\CurrentVersion\Run)
    pub fn set_autostart(&self, enable: bool) -> Result<(), String> {
        unsafe {
            let mut key = Default::default();
            if enable {
                let current_exe = std::env::current_exe()
                    .map_err(|e| format!("获取当前可执行文件路径失败: {:?}", e))?;
                let exe_str = format!("\"{}\" --silent", current_exe.to_string_lossy());
                let exe_utf16: Vec<u16> = exe_str.encode_utf16().chain(std::iter::once(0)).collect();

                let status = RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, Some(0), KEY_WRITE, &mut key);
                if status.is_err() {
                    return Err(format!("打开注册表 Run 键失败: {:?}", status));
                }

                let _ = RegSetValueExW(
                    key,
                    APP_NAME,
                    Some(0),
                    REG_SZ,
                    Some(std::slice::from_raw_parts(
                        exe_utf16.as_ptr() as *const u8,
                        exe_utf16.len() * 2,
                    )),
                );
                let _ = RegCloseKey(key);
                info!("✅ [SystemService] 已成功添加 Windows 登录启动项");
            } else {
                let status = RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, Some(0), KEY_WRITE, &mut key);
                if status.is_ok() {
                    let _ = RegDeleteValueW(key, APP_NAME);
                    let _ = RegCloseKey(key);
                }
                info!("⚪ [SystemService] 已移除 Windows 登录启动项");
            }
        }
        Ok(())
    }

    /// 查询开机自启动状态
    pub fn get_autostart(&self) -> bool {
        unsafe {
            let mut key = Default::default();
            let status = RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, Some(0), KEY_READ, &mut key);
            if status.is_err() {
                return false;
            }
            let mut data_size = 0u32;
            let query = RegQueryValueExW(key, APP_NAME, None, None, None, Some(&mut data_size));
            let _ = RegCloseKey(key);
            query.is_ok() && data_size > 0
        }
    }
}
