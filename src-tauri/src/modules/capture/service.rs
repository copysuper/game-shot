//! 截屏业务核心服务 (DXGI 直取调度、单趟 HDR/SDR 双轨编码、防重名持久化与磁盘相册扫描)

use super::model::CaptureFinishedPayload;
use crate::modules::config::model::{AppConfig, FolderOrganization};
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use gameshot_capture::dxgi::DxgiCapturer;
use gameshot_capture::feedback::{play_shutter_sound, show_shutter_overlay};
use gameshot_capture::model::{HdrFormat, HdrMode, RawCapturedFrame, ScreenColorFormat, SdrFormat};
use gameshot_capture::pipeline::{
    encode_rgb8_to_jpeg, encode_rgb8_to_png, frame_to_thumbnail_rgb8, get_hdr_pipeline,
    get_sdr_pipeline, EncodedFile, EncodedOutput, UltraHdrPipeline,
};
use std::collections::{HashMap, HashSet};
use std::fs::{create_dir_all, read_dir, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Runtime};
use tracing::{debug, info, warn};

pub const CAPTURE_FINISHED_EVENT: &str = "game-shot://capture-finished";
const MAX_GALLERY_ITEMS: usize = 200;

/// 截屏业务服务
#[derive(Clone)]
pub struct CaptureService {
    capturer: Arc<Mutex<Option<DxgiCapturer>>>,
    config: Arc<RwLock<AppConfig>>,
    recent_captures: Arc<RwLock<Vec<CaptureFinishedPayload>>>,
    sequence_counter: Arc<AtomicU32>,
}

impl CaptureService {
    /// 实例化截屏服务
    pub fn new(config: Arc<RwLock<AppConfig>>) -> Self {
        Self {
            capturer: Arc::new(Mutex::new(None)),
            config,
            recent_captures: Arc::new(RwLock::new(Vec::new())),
            sequence_counter: Arc::new(AtomicU32::new(1)),
        }
    }

    /// 扫描截图根目录（兼容 Flat / Month / Game 一级子目录），并与内存热记录合并，提供持久化相册数据
    pub fn get_gallery_captures(&self) -> Vec<CaptureFinishedPayload> {
        let save_dir = {
            self.config
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .save_directory
                .clone()
        };

        let cached_by_path: HashMap<String, CaptureFinishedPayload> = {
            self.recent_captures
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .iter()
                .map(|c| (c.file_path.clone(), c.clone()))
                .collect()
        };

        let root = Path::new(&save_dir);
        if !root.exists() {
            return Vec::new();
        }

        // 收集根目录及一级子目录中的图像文件
        let mut all_images: Vec<(PathBuf, Option<String>, SystemTime, u64)> = Vec::new();
        collect_images_in_dir(root, None, &mut all_images);

        if let Ok(entries) = read_dir(root) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    let subdir_name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .map(|s| s.to_string());
                    collect_images_in_dir(&path, subdir_name, &mut all_images);
                }
            }
        }

        // 识别双轨伴随文件 (*_SDR.{png,jpg})，将其挂载到主文件而不是拆分为重复相册卡片
        let all_path_set: HashSet<PathBuf> =
            all_images.iter().map(|(p, _, _, _)| p.clone()).collect();
        let mut paired_sdr_paths: HashMap<PathBuf, PathBuf> = HashMap::new();
        let mut sdr_companions: HashSet<PathBuf> = HashSet::new();

        for (path, _, _, _) in &all_images {
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if let Some(base_stem) = stem.strip_suffix("_SDR") {
                if let Some(parent) = path.parent() {
                    for ext in ["jpg", "jpeg", "png"] {
                        let candidate = parent.join(format!("{}.{}", base_stem, ext));
                        if candidate != *path && all_path_set.contains(&candidate) {
                            paired_sdr_paths.insert(candidate, path.clone());
                            sdr_companions.insert(path.clone());
                            break;
                        }
                    }
                }
            }
        }

        all_images.retain(|(p, _, _, _)| !sdr_companions.contains(p));
        all_images.sort_by(|a, b| b.2.cmp(&a.2));
        all_images.truncate(MAX_GALLERY_ITEMS);

        let tz_offset_secs = local_tz_offset_seconds();
        let mut results = Vec::with_capacity(all_images.len());

        for (path, subdir, mtime, file_size) in all_images {
            let path_str = path.to_string_lossy().to_string();
            if let Some(cached) = cached_by_path.get(&path_str) {
                results.push(cached.clone());
                continue;
            }

            let (width, height) = image::image_dimensions(&path).unwrap_or((0, 0));
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Capture");
            let is_hdr = stem.contains("_HDR") || detect_hdr_file_header(&path);
            let game_name = infer_game_name(stem, subdir.as_deref());
            let capture_time = format_system_time_local(mtime, tz_offset_secs);
            let sdr_preview_path = paired_sdr_paths
                .get(&path)
                .map(|p| p.to_string_lossy().to_string());

            results.push(CaptureFinishedPayload {
                id: format!("disk_{:x}", hash_path(&path_str)),
                file_path: path_str,
                sdr_preview_path,
                file_size: file_size as usize,
                width: width as usize,
                height: height as usize,
                is_hdr,
                game_name,
                capture_time,
                thumbnail_base64: String::new(),
            });
        }

        results
    }

    /// 执行单次全链路截图流程
    pub fn trigger_capture<R: Runtime>(
        &self,
        app: &AppHandle<R>,
    ) -> Result<CaptureFinishedPayload, String> {
        let start_time = Instant::now();
        info!("📸 [CaptureService] 收到截图指令，开始执行核心截屏流水线...");

        let cfg = self
            .config
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone();

        // 1. 快门音效反馈
        if cfg.feedback_sound {
            play_shutter_sound(cfg.feedback_sound_volume);
        }

        // 2. 显存直取抓帧
        let frame = self.capture_frame_with_retry()?;
        let capture_elapsed = start_time.elapsed().as_secs_f64() * 1000.0;
        info!(
            "⚡ [CaptureService] 显存捕获完成: {}x{}, 模式={:?}, 耗时={:.2}ms",
            frame.width, frame.height, frame.format, capture_elapsed
        );

        // 3. 显存拷贝完成再弹出零焦点微光 OSD，绝不污染截图画面
        if cfg.feedback_osd {
            show_shutter_overlay(cfg.feedback_osd_duration_ms);
        }

        // 4. 获取进程名与时间元数据
        let game_name = unsafe { get_foreground_process_name() };
        let (date_str, time_str, month_str, display_time) = unsafe { get_current_date_time() };
        let seq = self.sequence_counter.fetch_add(1, Ordering::SeqCst);

        // 5. 确定并创建存储目标目录
        let save_base_dir = PathBuf::from(&cfg.save_directory);
        let target_dir = match cfg.folder_organization {
            FolderOrganization::Flat => save_base_dir,
            FolderOrganization::Month => save_base_dir.join(month_str),
            FolderOrganization::Game => save_base_dir.join(&game_name),
        };
        if let Err(err) = create_dir_all(&target_dir) {
            return Err(format!("创建截图目标目录失败 {:?}: {:?}", target_dir, err));
        }

        let is_hdr = frame.format == ScreenColorFormat::HdrScRgbFp16;
        let base_stem = format_filename(
            &cfg.filename_template,
            &game_name,
            &date_str,
            &time_str,
            is_hdr,
            seq,
        );

        // 6. 执行流水线编码 (HDR 双轨时单趟复用 AgX 基准 RGB，零重复计算)
        let t_encode = Instant::now();
        let EncodedOutput { primary, secondary } = self.encode_frame(&frame, &cfg)?;
        let encode_elapsed = t_encode.elapsed().as_secs_f64() * 1000.0;
        info!(
            "🖼️ [CaptureService] 图像编码完成: 主轨={}, 体积={} KB, 双轨={}, 耗时={:.2}ms",
            primary.extension,
            primary.data.len() / 1024,
            secondary.is_some(),
            encode_elapsed
        );

        // 7. 重名冲突自动避让并持久化落盘
        let unique_stem = resolve_unique_stem(
            &target_dir,
            &base_stem,
            primary.extension,
            secondary.as_ref().map(|s| s.extension),
        );
        let primary_path = target_dir.join(format!("{}.{}", unique_stem, primary.extension));
        save_bytes_to_file(&primary_path, &primary.data)?;

        let sdr_preview_path = if let Some(sec) = secondary {
            let sec_path = target_dir.join(format!("{}_SDR.{}", unique_stem, sec.extension));
            save_bytes_to_file(&sec_path, &sec.data)?;
            Some(sec_path.to_string_lossy().to_string())
        } else {
            None
        };

        // 8. 跨步采样直接生成 Toast 缩略图 Data URL（零全屏缓冲）
        let thumbnail_b64 = generate_thumbnail_base64(&frame);

        let payload = CaptureFinishedPayload {
            id: uuid_v4_simple(),
            file_path: primary_path.to_string_lossy().to_string(),
            sdr_preview_path,
            file_size: primary.data.len(),
            width: frame.width,
            height: frame.height,
            is_hdr: primary.is_hdr,
            game_name,
            capture_time: display_time,
            thumbnail_base64: thumbnail_b64,
        };

        {
            let mut recent = self
                .recent_captures
                .write()
                .unwrap_or_else(|e| e.into_inner());
            recent.insert(0, payload.clone());
            if recent.len() > 32 {
                recent.truncate(32);
            }
        }

        let _ = app.emit(CAPTURE_FINISHED_EVENT, &payload);

        let total_elapsed = start_time.elapsed().as_secs_f64() * 1000.0;
        info!(
            "🎉 [CaptureService] 截屏全链路完成: 文件={:?}, 总耗时={:.2}ms",
            payload.file_path, total_elapsed
        );

        Ok(payload)
    }

    fn encode_frame(
        &self,
        frame: &RawCapturedFrame,
        cfg: &AppConfig,
    ) -> Result<EncodedOutput, String> {
        match frame.format {
            ScreenColorFormat::SdrBgra8 => {
                get_sdr_pipeline(cfg.sdr_format).process(frame, cfg.quality)
            }
            ScreenColorFormat::HdrScRgbFp16 => match cfg.hdr_mode {
                HdrMode::SdrOnly => get_sdr_pipeline(cfg.sdr_format).process(frame, cfg.quality),
                HdrMode::HdrOnly => get_hdr_pipeline(cfg.hdr_format).process(frame, cfg.quality),
                HdrMode::DualTrack => {
                    if matches!(
                        cfg.hdr_format,
                        HdrFormat::UltraHdr | HdrFormat::Avif | HdrFormat::Jxr
                    ) {
                        let (primary, base_sdr_rgb) =
                            UltraHdrPipeline.encode_with_sdr_base(frame, cfg.quality)?;
                        let sec_bytes = match cfg.sdr_format {
                            SdrFormat::Png => {
                                encode_rgb8_to_png(&base_sdr_rgb, frame.width, frame.height)?
                            }
                            SdrFormat::Jpeg => encode_rgb8_to_jpeg(
                                &base_sdr_rgb,
                                frame.width,
                                frame.height,
                                cfg.quality,
                            )?,
                        };
                        Ok(EncodedOutput {
                            primary,
                            secondary: Some(EncodedFile {
                                extension: cfg.sdr_format.extension(),
                                data: sec_bytes,
                                is_hdr: false,
                            }),
                        })
                    } else {
                        let hdr_out = get_hdr_pipeline(cfg.hdr_format).process(frame, cfg.quality)?;
                        let sdr_out = get_sdr_pipeline(cfg.sdr_format).process(frame, cfg.quality)?;
                        Ok(EncodedOutput {
                            primary: hdr_out.primary,
                            secondary: Some(sdr_out.primary),
                        })
                    }
                }
            },
        }
    }

    /// 从 DXGI 获取一帧，若失败则重建上下文重试一次，极端情况启用 GDI 兜底
    fn capture_frame_with_retry(&self) -> Result<RawCapturedFrame, String> {
        let mut guard = self.capturer.lock().unwrap_or_else(|e| e.into_inner());

        if guard.is_none() {
            debug!("🔧 [CaptureService] 初始化 DXGI 捕获器...");
            match DxgiCapturer::new() {
                Ok(c) => *guard = Some(c),
                Err(e) => {
                    warn!("⚠️ [CaptureService] DXGI 初始化失败 ({})，启用 GDI 兜底截屏...", e);
                    return gameshot_capture::capture_via_gdi();
                }
            }
        }

        let attempt = guard.as_mut().map(|c| c.capture_frame());
        match attempt {
            Some(Ok(frame)) => Ok(frame),
            Some(Err(err)) => {
                warn!("⚠️ [CaptureService] DXGI 抓帧失败 ({})，尝试重建 DDA 上下文...", err);
                *guard = None;
                match DxgiCapturer::new() {
                    Ok(mut capturer) => match capturer.capture_frame() {
                        Ok(frame) => {
                            *guard = Some(capturer);
                            Ok(frame)
                        }
                        Err(e2) => {
                            warn!("⚠️ [CaptureService] 重建后抓帧仍失败 ({})，启用 GDI 兜底...", e2);
                            gameshot_capture::capture_via_gdi()
                        }
                    },
                    Err(rebuild_err) => {
                        warn!("⚠️ [CaptureService] 重建上下文失败 ({})，启用 GDI 兜底...", rebuild_err);
                        gameshot_capture::capture_via_gdi()
                    }
                }
            }
            None => gameshot_capture::capture_via_gdi(),
        }
    }
}

/// 解析目录下不冲突的文件名主干（同秒连拍自动追加 `_1`, `_2`, ...，杜绝覆盖）
pub fn resolve_unique_stem(
    dir: &Path,
    base_stem: &str,
    primary_ext: &str,
    secondary_ext: Option<&str>,
) -> String {
    let exists_conflict = |candidate: &str| -> bool {
        let p1 = dir.join(format!("{}.{}", candidate, primary_ext));
        if p1.exists() {
            return true;
        }
        if let Some(sec) = secondary_ext {
            let p2 = dir.join(format!("{}_SDR.{}", candidate, sec));
            if p2.exists() {
                return true;
            }
        }
        false
    };

    if !exists_conflict(base_stem) {
        return base_stem.to_string();
    }

    for idx in 1..10_000 {
        let candidate = format!("{}_{}", base_stem, idx);
        if !exists_conflict(&candidate) {
            return candidate;
        }
    }
    format!("{}_{}", base_stem, uuid_v4_simple())
}

fn save_bytes_to_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = File::create(path).map_err(|e| format!("创建文件失败 {:?}: {:?}", path, e))?;
    file.write_all(bytes)
        .map_err(|e| format!("写入文件失败 {:?}: {:?}", path, e))?;
    Ok(())
}

#[inline]
fn is_template_sep(ch: char) -> bool {
    matches!(ch, '_' | '-' | '.' | ' ')
}

/// 解析 `{hdr}` 占位符：HDR 时直接替换为纯 `"HDR"`（不再隐藏前置下划线）；
/// SDR 时移除 `{hdr}` 并智能合并单侧冗余分隔符（如 `_{hdr}`、`{hdr}_`、`_{hdr}_`）。
pub fn apply_hdr_placeholder(template: &str, is_hdr: bool) -> String {
    if is_hdr {
        return template.replace("{hdr}", "HDR");
    }

    const TOKEN: &str = "{hdr}";
    let mut out = String::with_capacity(template.len());
    let mut rest = template;

    while let Some(idx) = rest.find(TOKEN) {
        out.push_str(&rest[..idx]);
        let after = &rest[idx + TOKEN.len()..];
        let prev_is_sep = out.chars().last().is_some_and(is_template_sep);
        let next_char = after.chars().next();
        let next_is_sep = next_char.is_some_and(is_template_sep);

        if prev_is_sep && (next_char.is_none() || next_is_sep) {
            out.pop();
            rest = after;
        } else if out.is_empty() && next_is_sep {
            let skip = next_char.map(|c| c.len_utf8()).unwrap_or(0);
            rest = &after[skip..];
        } else {
            rest = after;
        }
    }

    out.push_str(rest);
    out
}

fn format_filename(
    template: &str,
    game: &str,
    date: &str,
    time: &str,
    is_hdr: bool,
    seq: u32,
) -> String {
    let now_millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();

    let mut name = apply_hdr_placeholder(template, is_hdr);
    name = name.replace("{game}", game);
    name = name.replace("{date}", date);
    name = name.replace("{time}", time);
    name = name.replace("{timestamp}", &now_millis.to_string());
    name = name.replace("{seq}", &format!("{:03}", seq));

    let sanitized: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => c,
        })
        .collect();

    if sanitized.trim().is_empty() {
        format!("{}_{}_{}", game, date, time)
    } else {
        sanitized
    }
}

/// 生成 640px 宽度高清抗锯齿缩略图 Data URL（Q88 JPEG，兼顾细节清晰与轻量体积）
fn generate_thumbnail_base64(frame: &RawCapturedFrame) -> String {
    let (thumb_w, thumb_h, thumb_rgb) = frame_to_thumbnail_rgb8(frame, 640);
    let mut jpeg_bytes = Vec::with_capacity(48 * 1024);
    let mut cursor = std::io::Cursor::new(&mut jpeg_bytes);
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut cursor, 88);
    let res = image::ImageEncoder::write_image(
        encoder,
        &thumb_rgb,
        thumb_w as u32,
        thumb_h as u32,
        image::ExtendedColorType::Rgb8,
    );

    if res.is_ok() {
        format!("data:image/jpeg;base64,{}", BASE64_STANDARD.encode(&jpeg_bytes))
    } else {
        String::new()
    }
}

fn uuid_v4_simple() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("cap_{:x}", nanos)
}

fn collect_images_in_dir(
    dir: &Path,
    subdir_name: Option<String>,
    out: &mut Vec<(PathBuf, Option<String>, SystemTime, u64)>,
) {
    let Ok(entries) = read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        if !matches!(ext.as_str(), "png" | "jpg" | "jpeg") {
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            let mtime = meta.modified().unwrap_or(UNIX_EPOCH);
            out.push((path, subdir_name.clone(), mtime, meta.len()));
        }
    }
}

fn detect_hdr_file_header(path: &Path) -> bool {
    let Ok(mut f) = File::open(path) else {
        return false;
    };
    let mut buf = [0u8; 8192];
    let n = f.read(&mut buf).unwrap_or(0);
    let slice = &buf[..n];
    slice.windows(6).any(|w| w == b"hdrgm:")
}

fn infer_game_name(stem: &str, subdir: Option<&str>) -> String {
    if let Some(dir) = subdir {
        // 排除 YYYY-MM 按月归档目录
        let is_month_dir = dir.len() == 7
            && dir.as_bytes().get(4) == Some(&b'-')
            && dir[..4].chars().all(|c| c.is_ascii_digit());
        if !is_month_dir && !dir.is_empty() {
            return dir.to_string();
        }
    }
    stem.split('_').next().filter(|s| !s.is_empty()).unwrap_or("Capture").to_string()
}

fn hash_path(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn local_tz_offset_seconds() -> i64 {
    unsafe {
        use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};
        let utc = GetSystemTime();
        let loc = GetLocalTime();
        let utc_secs = system_time_to_unix_secs(&utc);
        let loc_secs = system_time_to_unix_secs(&loc);
        loc_secs - utc_secs
    }
}

fn system_time_to_unix_secs(st: &windows::Win32::Foundation::SYSTEMTIME) -> i64 {
    let days = days_from_civil(st.wYear as i64, st.wMonth as u32, st.wDay as u32);
    days * 86400 + (st.wHour as i64) * 3600 + (st.wMinute as i64) * 60 + (st.wSecond as i64)
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m_adj = m as i64 + if m > 2 { -3 } else { 9 };
    let doy = (153 * m_adj + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let y = y + if m <= 2 { 1 } else { 0 };
    (y, m as u32, d as u32)
}

fn format_system_time_local(st: SystemTime, tz_offset_secs: i64) -> String {
    let unix_secs = st
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let local_secs = unix_secs + tz_offset_secs;
    let days = local_secs.div_euclid(86400);
    let secs_of_day = local_secs.rem_euclid(86400);
    let (year, month, day) = civil_from_days(days);
    let hour = secs_of_day / 3600;
    let min = (secs_of_day % 3600) / 60;
    let sec = secs_of_day % 60;
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        year, month, day, hour, min, sec
    )
}

/// Win32 最低权限前台进程名获取（兼容反作弊内核保护与管理员权限游戏）
unsafe fn get_foreground_process_name() -> String {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

    let hwnd = GetForegroundWindow();
    if hwnd.is_invalid() {
        return "Desktop".to_string();
    }

    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == 0 {
        return "Desktop".to_string();
    }

    let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
        return "Desktop".to_string();
    };

    let mut buffer = [0u16; 1024];
    let mut len = buffer.len() as u32;
    let ok = QueryFullProcessImageNameW(
        process,
        PROCESS_NAME_WIN32,
        PWSTR(buffer.as_mut_ptr()),
        &mut len,
    )
    .is_ok();
    let _ = CloseHandle(process);

    if ok && len > 0 {
        let full_path = String::from_utf16_lossy(&buffer[..len as usize]);
        if let Some(file_name) = Path::new(&full_path).file_stem() {
            let name = file_name.to_string_lossy().to_string();
            if name.eq_ignore_ascii_case("explorer")
                || name.eq_ignore_ascii_case("Taskmgr")
                || name.eq_ignore_ascii_case("ApplicationFrameHost")
                || name.eq_ignore_ascii_case("ShellExperienceHost")
                || name.eq_ignore_ascii_case("game-shot")
            {
                return "Desktop".to_string();
            }
            return name;
        }
    }

    "Desktop".to_string()
}

/// Win32 本地系统时间获取
unsafe fn get_current_date_time() -> (String, String, String, String) {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let st = GetLocalTime();
    let date_str = format!("{:04}{:02}{:02}", st.wYear, st.wMonth, st.wDay);
    let time_str = format!("{:02}{:02}{:02}", st.wHour, st.wMinute, st.wSecond);
    let month_str = format!("{:04}-{:02}", st.wYear, st.wMonth);
    let display_time = format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
    );
    (date_str, time_str, month_str, display_time)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_unique_stem_avoids_overwrite() {
        let dir = std::env::temp_dir().join("gameshot_unique_stem_test");
        let _ = std::fs::remove_dir_all(&dir);
        create_dir_all(&dir).unwrap();

        let s1 = resolve_unique_stem(&dir, "Game_20260101_120000", "png", None);
        assert_eq!(s1, "Game_20260101_120000");
        File::create(dir.join(format!("{}.png", s1))).unwrap();

        let s2 = resolve_unique_stem(&dir, "Game_20260101_120000", "png", None);
        assert_eq!(s2, "Game_20260101_120000_1");
        File::create(dir.join(format!("{}.png", s2))).unwrap();

        // 也应检测伴随 SDR 冲突
        let s3 = resolve_unique_stem(&dir, "Dual", "jpg", Some("png"));
        assert_eq!(s3, "Dual");
        File::create(dir.join("Dual_SDR.png")).unwrap();
        let s4 = resolve_unique_stem(&dir, "Dual", "jpg", Some("png"));
        assert_eq!(s4, "Dual_1");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_format_filename_hdr_placeholder_and_separator_cleanup() {
        assert_eq!(
            format_filename("{game}_{date}_{time}_{hdr}", "Game", "20261208", "201832", false, 1),
            "Game_20261208_201832"
        );
        assert_eq!(
            format_filename("{game}_{date}_{time}_{hdr}", "Game", "20261208", "201832", true, 1),
            "Game_20261208_201832_HDR"
        );
        assert_eq!(
            format_filename("{hdr}_{game}_{date}", "Game", "20261208", "201832", false, 1),
            "Game_20261208"
        );
        assert_eq!(
            format_filename("{hdr}_{game}_{date}", "Game", "20261208", "201832", true, 1),
            "HDR_Game_20261208"
        );
        assert_eq!(
            format_filename("{game}_{hdr}_{time}", "Game", "20261208", "201832", false, 1),
            "Game_201832"
        );
        assert_eq!(
            format_filename("{game}_{hdr}_{time}", "Game", "20261208", "201832", true, 1),
            "Game_HDR_201832"
        );
        assert_eq!(
            format_filename("{game}-{date}-{hdr}", "Game", "20261208", "201832", false, 1),
            "Game-20261208"
        );
        assert_eq!(
            format_filename("{game}-{date}-{hdr}", "Game", "20261208", "201832", true, 1),
            "Game-20261208-HDR"
        );
        assert_eq!(
            format_filename("{game}_{date}", "Game", "20261208", "201832", true, 1),
            "Game_20261208"
        );
    }
}
