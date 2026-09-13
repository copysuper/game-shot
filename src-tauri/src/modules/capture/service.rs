//! 截屏业务核心服务 (DXGI 直取调度、AgX 映射、多格式编码与文件持久化)

use super::model::CaptureFinishedPayload;
use crate::modules::config::model::{AppConfig, FolderOrganization};
use gameshot_capture::dxgi::DxgiCapturer;
use gameshot_capture::encoder::{encode_hdr_avif, encode_hdr_jxr, encode_sdr_image};
use gameshot_capture::feedback::{play_shutter_sound, show_shutter_overlay};
use gameshot_capture::model::{HdrFormat, HdrSaveStrategy, RawCapturedFrame, ScreenColorFormat, SdrFormat};
use gameshot_capture::tonemap::tonemap_f16_to_rgba8;
use std::fs::{create_dir_all, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;
use tauri::{AppHandle, Emitter, Runtime};
use tracing::{debug, info, warn};

pub const CAPTURE_FINISHED_EVENT: &str = "game-shot://capture-finished";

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

    /// 获取最近历史截图记录列表 (最多保留 20 条)
    pub fn get_recent_captures(&self) -> Vec<CaptureFinishedPayload> {
        self.recent_captures.read().unwrap().clone()
    }

    /// 执行单次全链路截图流程
    pub fn trigger_capture<R: Runtime>(&self, app: &AppHandle<R>) -> Result<CaptureFinishedPayload, String> {
        let start_time = Instant::now();
        info!("📸 [CaptureService] 收到截图指令，开始执行核心截屏流水线...");

        let cfg = self.config.read().unwrap().clone();

        // 1. 前台快门音效反馈 (异步低延迟触发)
        if cfg.feedback_sound {
            play_shutter_sound(cfg.feedback_sound_volume);
        }

        // 2. 显存直取抓帧 (支持惰性初始化与热插拔重连)
        let frame = self.capture_frame_with_retry()?;
        let capture_elapsed = start_time.elapsed().as_secs_f64() * 1000.0;
        info!(
            "⚡ [CaptureService] 显存捕获完成: 分辨率={}x{}, 色彩模式={:?}, 耗时={:.2}ms",
            frame.width, frame.height, frame.format, capture_elapsed
        );

        // 3. 显存拷贝安全完成后触发全屏微光 OSD (保证截图画面干净，绝无白光闪烁污染)
        if cfg.feedback_osd {
            show_shutter_overlay(cfg.feedback_osd_duration_ms);
        }

        // 3. 识别前台活跃游戏进程与时间元数据
        let game_name = unsafe { get_foreground_process_name() };
        let (date_str, time_str, month_str, display_time) = unsafe { get_current_date_time() };
        let seq = self.sequence_counter.fetch_add(1, Ordering::SeqCst);

        // 4. 确定存储目标目录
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

        // 5. 根据命名模版格式化文件名主干
        let base_filename = format_filename(
            &cfg.filename_template,
            &game_name,
            &date_str,
            &time_str,
            is_hdr,
            seq,
        );

        // 6. 执行编码与文件输出
        let payload = match frame.format {
            ScreenColorFormat::HdrScRgbFp16 => self.process_hdr_pipeline(
                &cfg,
                &target_dir,
                &base_filename,
                &game_name,
                &display_time,
                &frame,
            )?,
            ScreenColorFormat::SdrBgra8 => self.process_sdr_pipeline(
                &cfg,
                &target_dir,
                &base_filename,
                &game_name,
                &display_time,
                &frame,
            )?,
        };

        // 7. 更新本地最近历史队列
        {
            let mut recent = self.recent_captures.write().unwrap();
            recent.insert(0, payload.clone());
            if recent.len() > 20 {
                recent.truncate(20);
            }
        }

        // 8. 向前端广播完成事件
        let _ = app.emit(CAPTURE_FINISHED_EVENT, &payload);

        let total_elapsed = start_time.elapsed().as_secs_f64() * 1000.0;
        info!(
            "🎉 [CaptureService] 截屏全链路完成: 文件={:?}, 体积={} KB, 总耗时={:.2}ms",
            payload.file_path,
            payload.file_size / 1024,
            total_elapsed
        );

        Ok(payload)
    }

    /// 从 DXGI 获取一帧，若失败则重试一次初始化，极端情况无缝启用 GDI 兜底保证 100% 成功率
    fn capture_frame_with_retry(&self) -> Result<RawCapturedFrame, String> {
        let mut guard = self.capturer.lock().unwrap();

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

        match guard.as_mut().unwrap().capture_frame() {
            Ok(frame) => Ok(frame),
            Err(err) => {
                warn!("⚠️ [CaptureService] DXGI 抓帧失败 ({})，尝试重置 DDA 上下文...", err);
                *guard = None;
                match DxgiCapturer::new() {
                    Ok(mut capturer) => match capturer.capture_frame() {
                        Ok(frame) => {
                            *guard = Some(capturer);
                            Ok(frame)
                        }
                        Err(e2) => {
                            warn!("⚠️ [CaptureService] DXGI 重建后抓帧仍失败 ({})，启用 GDI 兜底截屏...", e2);
                            gameshot_capture::capture_via_gdi()
                        }
                    },
                    Err(rebuild_err) => {
                        warn!("⚠️ [CaptureService] DXGI 重建上下文失败 ({})，启用 GDI 兜底截屏...", rebuild_err);
                        gameshot_capture::capture_via_gdi()
                    }
                }
            }
        }
    }

    /// HDR 处理管线：根据留存策略输出 10-bit AVIF 原盘与 AgX SDR 预览图
    fn process_hdr_pipeline(
        &self,
        cfg: &AppConfig,
        target_dir: &Path,
        base_filename: &str,
        game_name: &str,
        display_time: &str,
        frame: &RawCapturedFrame,
    ) -> Result<CaptureFinishedPayload, String> {
        let f16_slice = unsafe {
            std::slice::from_raw_parts(frame.data.as_ptr() as *const u16, frame.data.len() / 2)
        };

        let t_tonemap = Instant::now();
        // 色调映射生成 SDR RGBA8 (用于社交预览图与 Toast 缩略图)
        let sdr_rgba = tonemap_f16_to_rgba8(
            frame.width,
            frame.height,
            f16_slice,
            frame.row_pitch,
            cfg.tonemap_algorithm,
        );
        info!("🎨 [CaptureService] 色调映射耗时: {:.2}ms (算法={:?})", t_tonemap.elapsed().as_secs_f64() * 1000.0, cfg.tonemap_algorithm);

        let thumbnail_b64 = generate_thumbnail_base64(frame.width, frame.height, &sdr_rgba);

        let encode_hdr = || -> Result<(&'static str, Vec<u8>), String> {
            let t_hdr = Instant::now();
            match cfg.hdr_format {
                HdrFormat::Jxr => {
                    let bytes = encode_hdr_jxr(
                        frame.width,
                        frame.height,
                        f16_slice,
                        frame.row_pitch,
                        cfg.quality as f32,
                    )?;
                    info!(
                        "⚡ [CaptureService] WIC JPEG XR (.jxr) 原生 HDR 编码完成: 体积={} KB, 耗时={:.2}ms",
                        bytes.len() / 1024,
                        t_hdr.elapsed().as_secs_f64() * 1000.0
                    );
                    Ok(("jxr", bytes))
                }
                HdrFormat::Avif => {
                    let bytes = encode_hdr_avif(
                        frame.width,
                        frame.height,
                        f16_slice,
                        frame.row_pitch,
                        cfg.quality as f32,
                    )?;
                    info!(
                        "⚡ [CaptureService] 10-bit HDR AVIF (.avif) 编码完成: 体积={} KB, 耗时={:.2}ms",
                        bytes.len() / 1024,
                        t_hdr.elapsed().as_secs_f64() * 1000.0
                    );
                    Ok(("avif", bytes))
                }
            }
        };

        let (primary_path, sdr_preview_path, primary_file_size) = match cfg.hdr_strategy {
            HdrSaveStrategy::DualTrack => {
                // 1. 保存 HDR 原图 (根据 hdr_format 自动选用 JXR 或 AVIF)
                let (hdr_ext, hdr_bytes) = encode_hdr()?;
                let hdr_file_path = target_dir.join(format!("{}.{}", base_filename, hdr_ext));
                save_bytes_to_file(&hdr_file_path, &hdr_bytes)?;

                // 2. 保存色调映射 SDR 预览图 (PNG/JPEG/AVIF8)
                let t_sdr = Instant::now();
                let sdr_ext = sdr_format_extension(cfg.sdr_format);
                let sdr_bytes = encode_sdr_image(
                    frame.width,
                    frame.height,
                    &sdr_rgba,
                    cfg.sdr_format,
                    cfg.quality,
                )?;
                debug!(
                    "🖼️ [CaptureService] SDR 预览图编码完成: 体积={} KB, 耗时={:.2}ms",
                    sdr_bytes.len() / 1024,
                    t_sdr.elapsed().as_secs_f64() * 1000.0
                );
                let sdr_path = target_dir.join(format!("{}_SDR.{}", base_filename, sdr_ext));
                save_bytes_to_file(&sdr_path, &sdr_bytes)?;

                (
                    hdr_file_path.to_string_lossy().to_string(),
                    Some(sdr_path.to_string_lossy().to_string()),
                    hdr_bytes.len(),
                )
            }
            HdrSaveStrategy::HdrOnly => {
                let (hdr_ext, hdr_bytes) = encode_hdr()?;
                let hdr_file_path = target_dir.join(format!("{}.{}", base_filename, hdr_ext));
                save_bytes_to_file(&hdr_file_path, &hdr_bytes)?;
                (
                    hdr_file_path.to_string_lossy().to_string(),
                    None,
                    hdr_bytes.len(),
                )
            }
            HdrSaveStrategy::SdrOnly => {
                let sdr_ext = sdr_format_extension(cfg.sdr_format);
                let sdr_bytes = encode_sdr_image(
                    frame.width,
                    frame.height,
                    &sdr_rgba,
                    cfg.sdr_format,
                    cfg.quality,
                )?;
                let sdr_path = target_dir.join(format!("{}.{}", base_filename, sdr_ext));
                save_bytes_to_file(&sdr_path, &sdr_bytes)?;
                (
                    sdr_path.to_string_lossy().to_string(),
                    None,
                    sdr_bytes.len(),
                )
            }
        };

        Ok(CaptureFinishedPayload {
            id: uuid_v4_simple(),
            file_path: primary_path,
            sdr_preview_path,
            file_size: primary_file_size,
            width: frame.width,
            height: frame.height,
            is_hdr: true,
            game_name: game_name.to_string(),
            capture_time: display_time.to_string(),
            thumbnail_base64: thumbnail_b64,
        })
    }

    /// SDR 处理管线：极速直出 (BGRA -> RGBA 重排通道后直接出图，精确剔除 row_pitch 填充字节)
    fn process_sdr_pipeline(
        &self,
        cfg: &AppConfig,
        target_dir: &Path,
        base_filename: &str,
        game_name: &str,
        display_time: &str,
        frame: &RawCapturedFrame,
    ) -> Result<CaptureFinishedPayload, String> {
        let mut rgba = vec![0u8; frame.width * frame.height * 4];
        gameshot_capture::swizzle_bgra_to_rgba(
            &frame.data,
            &mut rgba,
            frame.width,
            frame.height,
            frame.row_pitch,
        );

        let thumbnail_b64 = generate_thumbnail_base64(frame.width, frame.height, &rgba);

        let sdr_ext = sdr_format_extension(cfg.sdr_format);
        let sdr_bytes = encode_sdr_image(
            frame.width,
            frame.height,
            &rgba,
            cfg.sdr_format,
            cfg.quality,
        )?;

        let file_path = target_dir.join(format!("{}.{}", base_filename, sdr_ext));
        save_bytes_to_file(&file_path, &sdr_bytes)?;

        Ok(CaptureFinishedPayload {
            id: uuid_v4_simple(),
            file_path: file_path.to_string_lossy().to_string(),
            sdr_preview_path: None,
            file_size: sdr_bytes.len(),
            width: frame.width,
            height: frame.height,
            is_hdr: false,
            game_name: game_name.to_string(),
            capture_time: display_time.to_string(),
            thumbnail_base64: thumbnail_b64,
        })
    }
}

fn sdr_format_extension(format: SdrFormat) -> &'static str {
    match format {
        SdrFormat::Png => "png",
        SdrFormat::Jpeg => "jpg",
        SdrFormat::Avif8 => "avif",
    }
}

fn save_bytes_to_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = File::create(path)
        .map_err(|e| format!("创建文件失败 {:?}: {:?}", path, e))?;
    file.write_all(bytes)
        .map_err(|e| format!("写入文件失败 {:?}: {:?}", path, e))?;
    Ok(())
}

fn format_filename(
    template: &str,
    game: &str,
    date: &str,
    time: &str,
    is_hdr: bool,
    seq: u32,
) -> String {
    let now_millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();

    let mut name = template.to_string();
    name = name.replace("{game}", game);
    name = name.replace("{date}", date);
    name = name.replace("{time}", time);
    name = name.replace("{timestamp}", &now_millis.to_string());
    name = name.replace("{seq}", &format!("{:03}", seq));
    name = name.replace("{hdr}", if is_hdr { "_HDR" } else { "" });

    // 过滤非法字符
    name.chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => c,
        })
        .collect()
}

/// 快速生成等比例 240px 宽度缩略图并转为 Data URL
fn generate_thumbnail_base64(width: usize, height: usize, rgba: &[u8]) -> String {
    let thumb_w = 240usize.min(width);
    let thumb_h = ((height * thumb_w) / width).max(1);

    let mut thumb_rgb = Vec::with_capacity(thumb_w * thumb_h * 3);
    for ty in 0..thumb_h {
        let sy = (ty * height) / thumb_h;
        for tx in 0..thumb_w {
            let sx = (tx * width) / thumb_w;
            let src_idx = (sy * width + sx) * 4;
            if src_idx + 2 < rgba.len() {
                thumb_rgb.push(rgba[src_idx]);
                thumb_rgb.push(rgba[src_idx + 1]);
                thumb_rgb.push(rgba[src_idx + 2]);
            } else {
                thumb_rgb.push(0);
                thumb_rgb.push(0);
                thumb_rgb.push(0);
            }
        }
    }

    let mut jpeg_bytes = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut jpeg_bytes);
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut cursor, 65);
    let res = image::ImageEncoder::write_image(
        encoder,
        &thumb_rgb,
        thumb_w as u32,
        thumb_h as u32,
        image::ExtendedColorType::Rgb8,
    );

    if res.is_ok() {
        format!("data:image/jpeg;base64,{}", simple_base64_encode(&jpeg_bytes))
    } else {
        String::new()
    }
}

/// 极轻量纯 Rust Base64 编码实现 (无额外第三方依赖)
fn simple_base64_encode(data: &[u8]) -> String {
    const CHARSET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut result = String::with_capacity((data.len() + 2) / 3 * 4);

    for chunk in data.chunks(3) {
        let b0 = chunk[0];
        let b1 = if chunk.len() > 1 { chunk[1] } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] } else { 0 };

        result.push(CHARSET[(b0 >> 2) as usize] as char);
        result.push(CHARSET[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);

        if chunk.len() > 1 {
            result.push(CHARSET[(((b1 & 0x0F) << 2) | (b2 >> 6)) as usize] as char);
        } else {
            result.push('=');
        }

        if chunk.len() > 2 {
            result.push(CHARSET[(b2 & 0x3F) as usize] as char);
        } else {
            result.push('=');
        }
    }

    result
}

/// 快速随机 ID
fn uuid_v4_simple() -> String {
    use std::time::SystemTime;
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("cap_{:x}", nanos)
}

/// Win32 前台进程名获取
unsafe fn get_foreground_process_name() -> String {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::ProcessStatus::K32GetProcessImageFileNameW;
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ,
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

    let Ok(process) = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, pid) else {
        return "Desktop".to_string();
    };

    let mut buffer = [0u16; 1024];
    let len = K32GetProcessImageFileNameW(process, &mut buffer);
    let _ = CloseHandle(process);

    if len > 0 {
        let full_path = String::from_utf16_lossy(&buffer[..len as usize]);
        if let Some(file_name) = Path::new(&full_path).file_stem() {
            let name = file_name.to_string_lossy().to_string();
            // 过滤系统托盘/资源管理器等非游戏程序
            if name.eq_ignore_ascii_case("explorer")
                || name.eq_ignore_ascii_case("Taskmgr")
                || name.eq_ignore_ascii_case("ApplicationFrameHost")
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
    fn test_sdr_format_extension() {
        assert_eq!(sdr_format_extension(SdrFormat::Png), "png");
        assert_eq!(sdr_format_extension(SdrFormat::Jpeg), "jpg");
        assert_eq!(sdr_format_extension(SdrFormat::Avif8), "avif");
    }

    #[test]
    fn test_format_filename() {
        let formatted = format_filename(
            "{game}_{date}_{time}{hdr}",
            "Cyberpunk2077",
            "20260913",
            "103000",
            true,
            1,
        );
        assert_eq!(formatted, "Cyberpunk2077_20260913_103000_HDR");

        let formatted_sdr = format_filename(
            "{game}_{date}_{seq}{hdr}",
            "Witcher:3",
            "20260913",
            "103000",
            false,
            42,
        );
        // Colon should be replaced with '_'
        assert_eq!(formatted_sdr, "Witcher_3_20260913_042");
    }

    #[test]
    fn test_simple_base64_encode() {
        assert_eq!(simple_base64_encode(b""), "");
        assert_eq!(simple_base64_encode(b"f"), "Zg==");
        assert_eq!(simple_base64_encode(b"fo"), "Zm8=");
        assert_eq!(simple_base64_encode(b"foo"), "Zm9v");
        assert_eq!(simple_base64_encode(b"Hello World"), "SGVsbG8gV29ybGQ=");
    }
}

