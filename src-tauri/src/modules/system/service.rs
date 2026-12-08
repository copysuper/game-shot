//! 系统级服务 (Opener 跨进程调起、Win32 原生 COM 目录选择、注册表自启动与内存工作集修剪)

use std::path::Path;
use tauri::{AppHandle, Runtime};
use tauri_plugin_opener::OpenerExt;
use tracing::info;
use windows::core::{w, HRESULT, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, RPC_E_CHANGED_MODE, S_FALSE, S_OK};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::EmptyWorkingSet;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_DWORD, REG_SZ,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, OpenProcess, PROCESS_QUERY_INFORMATION,
    PROCESS_SET_QUOTA,
};
use windows::Win32::UI::Shell::{
    FileOpenDialog, IFileOpenDialog, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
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

    /// 在系统文件管理器中打开指定目录
    pub fn open_folder<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        folder_path: &str,
    ) -> Result<(), String> {
        let path = Path::new(folder_path);
        if !path.exists() {
            let _ = std::fs::create_dir_all(path);
        }

        info!("📂 [SystemService] 正在打开目录: {}", folder_path);
        app.opener()
            .open_path(folder_path, None::<&str>)
            .map_err(|e| format!("打开文件夹失败: {:?}", e))
    }

    /// 在系统文件管理器中打开运行日志目录
    pub fn open_log_folder<R: Runtime>(&self, app: &AppHandle<R>) -> Result<(), String> {
        let log_dir = dirs::data_local_dir()
            .map(|d| d.join("GameShot").join("logs"))
            .unwrap_or_else(|| std::path::PathBuf::from("logs"));
        if !log_dir.exists() {
            let _ = std::fs::create_dir_all(&log_dir);
        }
        self.open_folder(app, &log_dir.to_string_lossy())
    }

    /// 在默认看图软件中打开指定图片文件
    pub fn open_file<R: Runtime>(&self, app: &AppHandle<R>, file_path: &str) -> Result<(), String> {
        info!("🖼️ [SystemService] 正在打开图片文件: {}", file_path);
        app.opener()
            .open_path(file_path, None::<&str>)
            .map_err(|e| format!("打开文件失败: {:?}", e))
    }

    /// 一键唤起 Windows 系统 Game Bar 捕获设置 (`ms-settings:gaming-gamedvr`)
    pub fn open_game_bar_settings<R: Runtime>(&self, app: &AppHandle<R>) -> Result<(), String> {
        info!("⚙️ [SystemService] 正在唤起 Windows 游戏捕获设置面板...");
        app.opener()
            .open_url("ms-settings:gaming-gamedvr", None::<&str>)
            .map_err(|e| format!("唤起系统设置面板失败: {:?}", e))
    }

    /// 调起 Win11 原生 COM `IFileOpenDialog` 文件夹选择器（零 PowerShell 进程开销与闪烁）
    pub fn select_directory(&self) -> Result<Option<String>, String> {
        info!("📁 [SystemService] 正在调起原生 COM 文件夹选择器...");
        unsafe {
            let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let should_uninit = hr == S_OK || hr == S_FALSE;
            if !should_uninit && hr != RPC_E_CHANGED_MODE {
                return Err(format!("COM 初始化失败: {:?}", hr));
            }

            struct ComGuard(bool);
            impl Drop for ComGuard {
                fn drop(&mut self) {
                    if self.0 {
                        unsafe { CoUninitialize() };
                    }
                }
            }
            let _guard = ComGuard(should_uninit);

            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)
                .map_err(|e| format!("创建 FileOpenDialog 失败: {:?}", e))?;

            let opts = dialog
                .GetOptions()
                .map_err(|e| format!("GetOptions 失败: {:?}", e))?;
            dialog
                .SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)
                .map_err(|e| format!("SetOptions 失败: {:?}", e))?;
            dialog
                .SetTitle(w!("选择 GameShot 截图保存主目录"))
                .map_err(|e| format!("SetTitle 失败: {:?}", e))?;

            match dialog.Show(None) {
                Ok(()) => {
                    let item = dialog
                        .GetResult()
                        .map_err(|e| format!("GetResult 失败: {:?}", e))?;
                    let pwstr = item
                        .GetDisplayName(SIGDN_FILESYSPATH)
                        .map_err(|e| format!("GetDisplayName 失败: {:?}", e))?;
                    let path_str = pwstr.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(pwstr.0 as *const _));

                    if path_str.is_empty() {
                        Ok(None)
                    } else {
                        info!("✅ [SystemService] 用户已选择新存储路径: {}", path_str);
                        Ok(Some(path_str))
                    }
                }
                Err(e) if e.code() == HRESULT::from(ERROR_CANCELLED) => Ok(None),
                Err(e) => Err(format!("显示文件夹选择器失败: {:?}", e)),
            }
        }
    }

    /// 设置开机自启动 (仅当 silent=true 时附带 --silent 启动参数)
    pub fn set_autostart(&self, enable: bool, silent: bool) -> Result<(), String> {
        unsafe {
            let mut key = Default::default();
            if enable {
                let current_exe = std::env::current_exe()
                    .map_err(|e| format!("获取当前可执行文件路径失败: {:?}", e))?;
                let exe_str = if silent {
                    format!("\"{}\" --silent", current_exe.to_string_lossy())
                } else {
                    format!("\"{}\"", current_exe.to_string_lossy())
                };
                let exe_utf16: Vec<u16> =
                    exe_str.encode_utf16().chain(std::iter::once(0)).collect();

                let status =
                    RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, Some(0), KEY_WRITE, &mut key);
                if status.is_err() {
                    return Err(format!("打开注册表 Run 键失败: {:?}", status));
                }

                let set_res = RegSetValueExW(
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
                if set_res.is_err() {
                    return Err(format!("写入自启动注册表项失败: {:?}", set_res));
                }
                info!("✅ [SystemService] 已设置开机自启动 (silent={})", silent);
            } else {
                let status =
                    RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, Some(0), KEY_WRITE, &mut key);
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

    /// 经用户显式点击授权后设置 HKCU GameDVR (AppCaptureEnabled 与 GameDVR_Enabled)
    pub fn set_game_dvr_enabled(&self, enable: bool) -> Result<(), String> {
        let dword_val: u32 = if enable { 1 } else { 0 };
        unsafe {
            let mut key = Default::default();
            let status = RegCreateKeyW(HKEY_CURRENT_USER, GAMEDVR_KEY, &mut key);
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

            let mut key2 = Default::default();
            if RegCreateKeyW(HKEY_CURRENT_USER, GAMECONFIGSTORE_KEY, &mut key2).is_ok() {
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
        info!("✅ [SystemService] 用户授权修改 HKCU GameDVR 状态为: {}", enable);
        Ok(())
    }

    /// 异步修剪宿主及所有关联 WebView2 后代进程的物理工作集内存
    pub fn trim_memory_working_set_async(&self) {
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(600));
            Self::trim_memory_working_set();
        });
    }

    /// 执行 Windows 原生 EmptyWorkingSet 修剪宿主与所有 WebView2 后代进程工作集
    pub fn trim_memory_working_set() {
        unsafe {
            let current_pid = GetCurrentProcessId();
            let _ = EmptyWorkingSet(GetCurrentProcess());

            let descendant_pids = collect_all_descendant_pids(current_pid);
            let mut trimmed_count = 0;

            for pid in descendant_pids {
                if let Ok(child_handle) =
                    OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA, false, pid)
                {
                    if !child_handle.is_invalid() {
                        let _ = EmptyWorkingSet(child_handle);
                        let _ = CloseHandle(child_handle);
                        trimmed_count += 1;
                    }
                }
            }

            info!(
                "🧹 [MemoryTrimmer] 已清理主进程与 {} 个 WebView2 后代进程的工作集内存",
                trimmed_count
            );
        }
    }
}

/// 单次系统进程快照 + 内存 BFS 收集所有后代子进程 PID
fn collect_all_descendant_pids(root_pid: u32) -> Vec<u32> {
    use std::collections::{HashMap, HashSet, VecDeque};

    let mut children_map: HashMap<u32, Vec<u32>> = HashMap::new();
    unsafe {
        if let Ok(handle) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            if !handle.is_invalid() {
                let mut entry = PROCESSENTRY32W {
                    dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                    ..Default::default()
                };
                if Process32FirstW(handle, &mut entry).is_ok() {
                    loop {
                        children_map
                            .entry(entry.th32ParentProcessID)
                            .or_default()
                            .push(entry.th32ProcessID);
                        if Process32NextW(handle, &mut entry).is_err() {
                            break;
                        }
                    }
                }
                let _ = CloseHandle(handle);
            }
        }
    }

    let mut visited = HashSet::new();
    visited.insert(root_pid);
    let mut queue = VecDeque::from([root_pid]);
    let mut descendants = Vec::new();

    while let Some(pid) = queue.pop_front() {
        if let Some(kids) = children_map.get(&pid) {
            for &kid in kids {
                if visited.insert(kid) {
                    descendants.push(kid);
                    queue.push_back(kid);
                }
            }
        }
    }

    descendants
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trim_memory_working_set() {
        SystemService::trim_memory_working_set();
    }
}
