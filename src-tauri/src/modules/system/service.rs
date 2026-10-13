//! 系统级服务 (资源管理器交互、注册表自启动、Game Bar 引导与目录选择)

use std::path::Path;
use std::process::Command;
use tracing::info;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::EmptyWorkingSet;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_DWORD, REG_SZ,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_SET_QUOTA,
};

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const APP_NAME: PCWSTR = w!("GameShot");

const GAMEDVR_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR");
const GAMECONFIGSTORE_KEY: PCWSTR = w!("System\\GameConfigStore");
const APP_CAPTURE_ENABLED: PCWSTR = w!("AppCaptureEnabled");
const GAMEDVR_ENABLED: PCWSTR = w!("GameDVR_Enabled");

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

    /// 查询 Windows GameDVR / AppCaptureEnabled 状态
    /// 返回 true 表示已启用 (默认)，false 表示已禁用
    pub fn get_game_dvr_status(&self) -> Result<bool, String> {
        unsafe {
            let mut key = Default::default();
            let status = RegOpenKeyExW(HKEY_CURRENT_USER, GAMEDVR_KEY, Some(0), KEY_READ, &mut key);
            if status.is_err() {
                return Ok(true);
            }
            let mut val: u32 = 1;
            let mut data_size = std::mem::size_of::<u32>() as u32;
            let mut val_type = Default::default();
            let query = RegQueryValueExW(
                key,
                APP_CAPTURE_ENABLED,
                None,
                Some(&mut val_type),
                Some(&mut val as *mut u32 as *mut u8),
                Some(&mut data_size),
            );
            let _ = RegCloseKey(key);
            if query.is_err() {
                Ok(true)
            } else {
                Ok(val != 0)
            }
        }
    }

    /// 设置 Windows GameDVR (AppCaptureEnabled 和 GameDVR_Enabled)
    pub fn set_game_dvr_enabled(&self, enable: bool) -> Result<(), String> {
        let dword_val: u32 = if enable { 1 } else { 0 };
        unsafe {
            // 1. 设置 HKCU\Software\Microsoft\Windows\CurrentVersion\GameDVR\AppCaptureEnabled
            let mut key = Default::default();
            let status = RegCreateKeyW(
                HKEY_CURRENT_USER,
                GAMEDVR_KEY,
                &mut key,
            );
            if status.is_err() {
                return Err(format!("打开或创建 GameDVR 注册表项失败: {:?}", status));
            }
            let set_res = RegSetValueExW(
                key,
                APP_CAPTURE_ENABLED,
                Some(0),
                REG_DWORD,
                Some(&dword_val.to_ne_bytes()),
            );
            let _ = RegCloseKey(key);
            if set_res.is_err() {
                return Err(format!("写入 AppCaptureEnabled 失败: {:?}", set_res));
            }

            // 2. 设置 HKCU\System\GameConfigStore\GameDVR_Enabled
            let mut key2 = Default::default();
            let status2 = RegCreateKeyW(
                HKEY_CURRENT_USER,
                GAMECONFIGSTORE_KEY,
                &mut key2,
            );
            if status2.is_ok() {
                let _ = RegSetValueExW(
                    key2,
                    GAMEDVR_ENABLED,
                    Some(0),
                    REG_DWORD,
                    Some(&dword_val.to_ne_bytes()),
                );
                let _ = RegCloseKey(key2);
            }
        }
        info!("✅ [SystemService] 已将 Windows GameDVR 录屏/截图状态设置为: {}", enable);
        Ok(())
    }

    /// 立即重启计算机
    pub fn restart_computer(&self) -> Result<(), String> {
        info!("🔄 [SystemService] 正在执行系统重启...");
        Command::new("shutdown.exe")
            .args(["/r", "/t", "0"])
            .spawn()
            .map_err(|e| format!("调起系统重启失败: {:?}", e))?;
        Ok(())
    }

    /// 异步深度修剪宿主及所有关联 WebView2 子进程与孙进程的物理工作集内存 (轻量延迟等待 Chromium 静止)
    pub fn trim_memory_working_set_async(&self) {
        std::thread::spawn(|| {
            // 轻量等待 600ms，让 Chromium / WebView2 完成隐藏动画与离屏资源归拢
            std::thread::sleep(std::time::Duration::from_millis(600));
            Self::trim_memory_working_set();
        });
    }

    /// 执行 Windows 原生 EmptyWorkingSet，级联修剪宿主进程与所有 WebView2 后代进程 (Browser / GPU / Renderer / Utility)
    pub fn trim_memory_working_set() {
        unsafe {
            let current_pid = GetCurrentProcessId();

            // 1. 修剪主进程 (GameShot 宿主)
            let _ = EmptyWorkingSet(GetCurrentProcess());

            // 2. 递归级联收集所有后代子进程 (包括直接子进程 Browser 以及间接孙进程 Renderer/GPU/Network)
            let descendant_pids = collect_all_descendant_pids(current_pid);
            let mut trimmed_count = 0;

            for pid in descendant_pids {
                if let Ok(child_handle) = OpenProcess(
                    PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA,
                    false,
                    pid,
                ) {
                    if !child_handle.is_invalid() {
                        let _ = EmptyWorkingSet(child_handle);
                        let _ = CloseHandle(child_handle);
                        trimmed_count += 1;
                    }
                }
            }

            info!(
                "🧹 [MemoryTrimmer] 已深度清理主进程与 {} 个 WebView2 级联子进程 (含渲染器/GPU/实用工具) 的物理工作集内存",
                trimmed_count
            );
        }
    }
}

/// 递归级联收集以 root_pid 为根的所有后代子进程 PID (解决 Chromium 多进程架构下渲染进程等属于孙进程的问题)
fn collect_all_descendant_pids(root_pid: u32) -> Vec<u32> {
    use std::collections::HashSet;
    let mut family_pids = HashSet::new();
    family_pids.insert(root_pid);

    let mut all_descendants = Vec::new();

    // 多轮扫描直到没有新产生的后代进程 (一般 2~3 轮遍历即可完整覆盖子代、孙代进程)
    loop {
        let mut found_new = false;
        unsafe {
            if let Ok(handle) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
                if !handle.is_invalid() {
                    let mut entry = PROCESSENTRY32W {
                        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                        ..Default::default()
                    };

                    if Process32FirstW(handle, &mut entry).is_ok() {
                        loop {
                            if family_pids.contains(&entry.th32ParentProcessID)
                                && !family_pids.contains(&entry.th32ProcessID)
                            {
                                family_pids.insert(entry.th32ProcessID);
                                all_descendants.push(entry.th32ProcessID);
                                found_new = true;
                            }
                            if Process32NextW(handle, &mut entry).is_err() {
                                break;
                            }
                        }
                    }
                    let _ = CloseHandle(handle);
                }
            }
        }

        if !found_new {
            break;
        }
    }

    all_descendants
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trim_memory_working_set() {
        SystemService::trim_memory_working_set();
    }
}

