//! 系统级服务 (Opener 跨进程调起、Win32 原生 COM 目录选择、注册表自启动与内存工作集修剪)

use std::path::Path;
use tauri::{AppHandle, Runtime};
use tauri_plugin_opener::OpenerExt;
use tracing::{error, info, warn};
use windows::core::{w, HRESULT, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_CANCELLED, ERROR_FILE_NOT_FOUND, RPC_E_CHANGED_MODE, S_FALSE, S_OK,
};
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
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_BINARY, REG_DWORD, REG_SZ, REG_VALUE_TYPE,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, OpenProcess, PROCESS_QUERY_INFORMATION,
    PROCESS_SET_QUOTA,
};
use windows::Win32::UI::Shell::{
    FileOpenDialog, IFileOpenDialog, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
};

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const STARTUP_APPROVED_RUN_KEY: PCWSTR =
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
const APP_NAME: PCWSTR = w!("GameShot");
/// Windows StartupApproved 启用状态字节序列 (首字节 0x02 表示允许开机启动)
const STARTUP_APPROVED_ENABLED: [u8; 12] = [0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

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
                let current_exe = std::env::current_exe().map_err(|e| {
                    let msg = format!("获取当前可执行文件路径失败: {:?}", e);
                    error!("❌ [SystemService] {}", msg);
                    msg
                })?;
                let exe_str = build_autostart_command(&current_exe, silent);
                let exe_utf16: Vec<u16> =
                    exe_str.encode_utf16().chain(std::iter::once(0)).collect();

                // 安全保证: RUN_KEY 与 APP_NAME 均为以 NUL 结尾的静态 UTF-16 常量；key 由当前函数独占关闭
                let mut status =
                    RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, Some(0), KEY_WRITE, &mut key);
                if status == ERROR_FILE_NOT_FOUND {
                    status = RegCreateKeyW(HKEY_CURRENT_USER, RUN_KEY, &mut key);
                }
                if status.is_err() {
                    let msg = format!("打开或创建注册表 Run 键失败: {:?}", status);
                    error!("❌ [SystemService] {}", msg);
                    return Err(msg);
                }

                // 安全保证: exe_utf16 含结尾 NUL，字节长度为 len * 2，对齐 u8 切片安全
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
                    let msg = format!("写入自启动注册表项失败: {:?}", set_res);
                    error!("❌ [SystemService] {}", msg);
                    return Err(msg);
                }

                self.ensure_startup_approved_enabled();
                info!(
                    "✅ [SystemService] 已设置开机自启动: cmd={}, silent={}",
                    exe_str, silent
                );
            } else {
                let status =
                    RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, Some(0), KEY_WRITE, &mut key);
                if status == ERROR_FILE_NOT_FOUND {
                    info!("⚪ [SystemService] Run 注册表键不存在，无需移除自启动项");
                    return Ok(());
                }
                if status.is_err() {
                    let msg = format!("打开注册表 Run 键失败: {:?}", status);
                    error!("❌ [SystemService] {}", msg);
                    return Err(msg);
                }

                let del_res = RegDeleteValueW(key, APP_NAME);
                let _ = RegCloseKey(key);
                if del_res.is_err() && del_res != ERROR_FILE_NOT_FOUND {
                    let msg = format!("移除自启动注册表项失败: {:?}", del_res);
                    error!("❌ [SystemService] {}", msg);
                    return Err(msg);
                }
                info!("⚪ [SystemService] 已移除 Windows 登录启动项");
            }
        }
        Ok(())
    }

    /// 查询开机自启动是否真实有效（包含路径存在性、可执行文件一致性与 StartupApproved 状态检查）
    pub fn get_autostart(&self) -> bool {
        let Some(cmd) = self.read_autostart_command() else {
            return false;
        };
        let Some((reg_exe, _)) = parse_autostart_command(&cmd) else {
            warn!("⚠️ [SystemService] 无法解析开机自启注册表命令: {}", cmd);
            return false;
        };

        if self.is_disabled_in_startup_approved() {
            warn!("⚠️ [SystemService] 开机自启项已在 Windows 启动应用设置中被禁用");
            return false;
        }

        if !Path::new(&reg_exe).exists() {
            warn!(
                "⚠️ [SystemService] 开机自启注册表指向的可执行文件不存在（路径已失效）: {}",
                reg_exe
            );
            return false;
        }

        // Release 模式下校验注册表路径是否指向当前安装程序，防止旧目录残留导致误判
        if !cfg!(debug_assertions) {
            if let Ok(current_exe) = std::env::current_exe() {
                let current_norm = normalize_windows_exe_path(&current_exe);
                if !is_same_windows_path(&reg_exe, &current_norm) {
                    warn!(
                        "⚠️ [SystemService] 开机自启注册表路径与当前程序不一致: reg={}, current={}",
                        reg_exe, current_norm
                    );
                    return false;
                }
            }
        }

        true
    }

    /// 应用启动时自动修复陈旧或路径漂移的自启动注册表项（仅 Release 模式且用户未在任务管理器禁用时触发）
    pub fn reconcile_autostart_on_startup(&self, config_autostart: bool, silent: bool) {
        if cfg!(debug_assertions) || !config_autostart {
            return;
        }
        if self.is_disabled_in_startup_approved() {
            warn!("⚠️ [SystemService] 检测到用户在 Windows 启动管理中禁用了 GameShot，跳过启动项自动修复");
            return;
        }
        let Some(cmd) = self.read_autostart_command() else {
            return;
        };
        let Some((reg_exe, reg_silent)) = parse_autostart_command(&cmd) else {
            return;
        };
        let Ok(current_exe) = std::env::current_exe() else {
            return;
        };

        let current_norm = normalize_windows_exe_path(&current_exe);
        let path_missing = !Path::new(&reg_exe).exists();
        let path_mismatch = !is_same_windows_path(&reg_exe, &current_norm);
        if path_missing || path_mismatch || reg_silent != silent {
            info!(
                "🔄 [SystemService] 检测到陈旧开机自启项 ({} -> {}, silent: {} -> {})，正在自动校准...",
                reg_exe, current_norm, reg_silent, silent
            );
            if let Err(err) = self.set_autostart(true, silent) {
                warn!("⚠️ [SystemService] 启动时自动校准开机自启项失败: {}", err);
            }
        }
    }

    /// 读取 `HKCU\...\Run\GameShot` 命令行字符串
    fn read_autostart_command(&self) -> Option<String> {
        unsafe {
            let mut key = Default::default();
            let status = RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, Some(0), KEY_READ, &mut key);
            if status.is_err() {
                return None;
            }

            let mut data_size = 0u32;
            let mut val_type = REG_VALUE_TYPE::default();
            let query_len = RegQueryValueExW(
                key,
                APP_NAME,
                None,
                Some(&mut val_type),
                None,
                Some(&mut data_size),
            );
            if query_len.is_err() || data_size == 0 {
                let _ = RegCloseKey(key);
                return None;
            }

            let mut buf = vec![0u16; (data_size as usize + 1) / 2];
            let query_data = RegQueryValueExW(
                key,
                APP_NAME,
                None,
                Some(&mut val_type),
                Some(buf.as_mut_ptr() as *mut u8),
                Some(&mut data_size),
            );
            let _ = RegCloseKey(key);
            if query_data.is_err() {
                return None;
            }

            let actual_u16_len = (data_size as usize / 2).min(buf.len());
            let trimmed = match buf[..actual_u16_len].iter().position(|&c| c == 0) {
                Some(nul_idx) => &buf[..nul_idx],
                None => &buf[..actual_u16_len],
            };
            let cmd = String::from_utf16_lossy(trimmed).trim().to_string();
            if cmd.is_empty() {
                None
            } else {
                Some(cmd)
            }
        }
    }

    /// 检查 `StartupApproved\Run\GameShot` 是否被 Windows 任务管理器/系统设置禁用
    fn is_disabled_in_startup_approved(&self) -> bool {
        unsafe {
            let mut key = Default::default();
            let status = RegOpenKeyExW(
                HKEY_CURRENT_USER,
                STARTUP_APPROVED_RUN_KEY,
                Some(0),
                KEY_READ,
                &mut key,
            );
            if status.is_err() {
                return false;
            }

            let mut buf = [0u8; 12];
            let mut data_size = buf.len() as u32;
            let mut val_type = REG_VALUE_TYPE::default();
            let query = RegQueryValueExW(
                key,
                APP_NAME,
                None,
                Some(&mut val_type),
                Some(buf.as_mut_ptr()),
                Some(&mut data_size),
            );
            let _ = RegCloseKey(key);
            if query.is_err() {
                return false;
            }

            let len = (data_size as usize).min(buf.len());
            is_startup_approved_disabled(&buf[..len])
        }
    }

    /// 当用户主动开启自启动时，若 `StartupApproved\Run\GameShot` 存在且为禁用态则重置为启用态
    fn ensure_startup_approved_enabled(&self) {
        unsafe {
            let mut key = Default::default();
            let status = RegOpenKeyExW(
                HKEY_CURRENT_USER,
                STARTUP_APPROVED_RUN_KEY,
                Some(0),
                KEY_READ | KEY_WRITE,
                &mut key,
            );
            if status.is_err() {
                return;
            }

            let mut buf = [0u8; 12];
            let mut data_size = buf.len() as u32;
            let mut val_type = REG_VALUE_TYPE::default();
            let query = RegQueryValueExW(
                key,
                APP_NAME,
                None,
                Some(&mut val_type),
                Some(buf.as_mut_ptr()),
                Some(&mut data_size),
            );
            if query.is_ok() {
                let len = (data_size as usize).min(buf.len());
                if is_startup_approved_disabled(&buf[..len]) {
                    let set_res = RegSetValueExW(
                        key,
                        APP_NAME,
                        Some(0),
                        REG_BINARY,
                        Some(&STARTUP_APPROVED_ENABLED),
                    );
                    if set_res.is_ok() {
                        info!("🔓 [SystemService] 已重置 StartupApproved\\Run\\GameShot 为启用状态");
                    } else {
                        warn!(
                            "⚠️ [SystemService] 重置 StartupApproved\\Run\\GameShot 失败: {:?}",
                            set_res
                        );
                    }
                }
            }
            let _ = RegCloseKey(key);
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

/// 去除 Windows 逐字路径前缀 (`\\?\` / `\\?\UNC\`)
fn strip_verbatim_prefix(raw: &str) -> String {
    if let Some(unc_rest) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{}", unc_rest)
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        raw.to_string()
    }
}

/// 规范化可执行文件路径，避免写入带 `\\?\` 前缀的注册表命令行
fn normalize_windows_exe_path(path: &Path) -> String {
    strip_verbatim_prefix(&path.to_string_lossy())
}

/// 构造写入 Windows `Run` 注册表键的启动命令行
fn build_autostart_command(exe_path: &Path, silent: bool) -> String {
    let normalized = normalize_windows_exe_path(exe_path);
    if silent {
        format!("\"{}\" --silent", normalized)
    } else {
        format!("\"{}\"", normalized)
    }
}

/// 解析 Windows `Run` 注册表命令行，返回 `(可执行文件路径, 是否包含 --silent 参数)`
fn parse_autostart_command(cmd: &str) -> Option<(String, bool)> {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return None;
    }

    let (exe, rest) = if let Some(after_quote) = trimmed.strip_prefix('"') {
        let end_quote = after_quote.find('"')?;
        (
            after_quote[..end_quote].trim().to_string(),
            &after_quote[end_quote + 1..],
        )
    } else {
        let mut parts = trimmed.splitn(2, char::is_whitespace);
        let exe = parts.next()?.trim().to_string();
        let rest = parts.next().unwrap_or("");
        (exe, rest)
    };

    if exe.is_empty() {
        return None;
    }

    let silent = rest.split_whitespace().any(|arg| arg == "--silent");
    Some((strip_verbatim_prefix(&exe), silent))
}

/// 比较两个 Windows 文件路径是否等价（忽略大小写、斜杠方向与 `\\?\` 前缀）
fn is_same_windows_path(a: &str, b: &str) -> bool {
    let norm = |s: &str| -> String {
        strip_verbatim_prefix(s.trim())
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_string()
    };
    norm(a).eq_ignore_ascii_case(&norm(b))
}

/// 判断 Windows `StartupApproved\Run` 二进制首字节是否标记为禁用（奇数如 0x03/0x07 表示禁用）
fn is_startup_approved_disabled(data: &[u8]) -> bool {
    data.first().map(|&b| (b & 0x01) != 0).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trim_memory_working_set() {
        SystemService::trim_memory_working_set();
    }

    #[test]
    fn test_build_and_parse_autostart_command() {
        let p = Path::new(r"\\?\C:\Users\Demo\App\game-shot\game-shot.exe");
        let cmd_silent = build_autostart_command(p, true);
        assert_eq!(
            cmd_silent,
            r#""C:\Users\Demo\App\game-shot\game-shot.exe" --silent"#
        );
        assert_eq!(
            parse_autostart_command(&cmd_silent),
            Some((r"C:\Users\Demo\App\game-shot\game-shot.exe".to_string(), true))
        );

        let p_spaces = Path::new(r"C:\Program Files\GameShot\game-shot.exe");
        let cmd_normal = build_autostart_command(p_spaces, false);
        assert_eq!(cmd_normal, r#""C:\Program Files\GameShot\game-shot.exe""#);
        assert_eq!(
            parse_autostart_command(&cmd_normal),
            Some((r"C:\Program Files\GameShot\game-shot.exe".to_string(), false))
        );

        assert_eq!(
            parse_autostart_command(r"C:\GameShot\game-shot.exe --silent"),
            Some((r"C:\GameShot\game-shot.exe".to_string(), true))
        );
        assert_eq!(parse_autostart_command("   "), None);
    }

    #[test]
    fn test_is_same_windows_path() {
        assert!(is_same_windows_path(
            r"C:\Users\Demo\App\game-shot\game-shot.exe",
            r"c:/Users/Demo/App/game-shot/game-shot.exe"
        ));
        assert!(is_same_windows_path(
            r"\\?\C:\Users\Demo\App\game-shot\game-shot.exe",
            r"C:\Users\Demo\App\game-shot\game-shot.exe"
        ));
        assert!(!is_same_windows_path(
            r"C:\Users\Demo\App\GameShot\game-shot.exe",
            r"C:\Users\Demo\App\game-shot\game-shot.exe"
        ));
    }

    #[test]
    fn test_is_startup_approved_disabled() {
        assert!(!is_startup_approved_disabled(&[]));
        assert!(!is_startup_approved_disabled(&[0x02, 0, 0, 0]));
        assert!(!is_startup_approved_disabled(&[0x06, 0, 0, 0]));
        assert!(is_startup_approved_disabled(&[0x03, 0, 0, 0]));
        assert!(is_startup_approved_disabled(&[0x07, 0, 0, 0]));
    }
}
