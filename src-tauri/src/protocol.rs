//! 自定义安全媒体 URI 协议 (`gameshot://` 原图直出 与 `gameshot-thumb://` 缩略图缓存)

use crate::modules::config::model::AppConfig;
use std::collections::{HashMap, VecDeque};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::UNIX_EPOCH;
use tauri::http::{header, Request, Response, StatusCode};
use tauri::{Builder, Runtime};

const MAX_THUMB_CACHE: usize = 128;

type ThumbCacheKey = (PathBuf, u64, u64);

struct ThumbCache {
    map: HashMap<ThumbCacheKey, Vec<u8>>,
    order: VecDeque<ThumbCacheKey>,
}

impl ThumbCache {
    fn new() -> Self {
        Self {
            map: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    fn get(&self, key: &ThumbCacheKey) -> Option<Vec<u8>> {
        self.map.get(key).cloned()
    }

    fn insert(&mut self, key: ThumbCacheKey, bytes: Vec<u8>) {
        if !self.map.contains_key(&key) {
            if self.order.len() >= MAX_THUMB_CACHE {
                if let Some(oldest) = self.order.pop_front() {
                    self.map.remove(&oldest);
                }
            }
            self.order.push_back(key.clone());
        }
        self.map.insert(key, bytes);
    }
}

/// 将 URL 路径中的百分号编码还原为完整 UTF-8 字符串
pub fn percent_decode(input: &str) -> Result<String, String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err("无效的百分号编码".to_string());
            }
            let hi = (bytes[i + 1] as char)
                .to_digit(16)
                .ok_or_else(|| "无效十六进制字符".to_string())?;
            let lo = (bytes[i + 2] as char)
                .to_digit(16)
                .ok_or_else(|| "无效十六进制字符".to_string())?;
            out.push(((hi << 4) | lo) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }

    String::from_utf8(out).map_err(|_| "路径不是有效的 UTF-8".to_string())
}

/// 解析并校验请求路径必须位于配置截图根目录之内，防止路径穿越
pub fn resolve_safe_media_path(uri_path: &str, save_directory: &str) -> Result<PathBuf, StatusCode> {
    let decoded = percent_decode(uri_path).map_err(|_| StatusCode::BAD_REQUEST)?;
    let trimmed = decoded.strip_prefix('/').unwrap_or(&decoded);

    // 显式拒绝路径穿越片段
    if trimmed.contains("..") {
        return Err(StatusCode::FORBIDDEN);
    }

    let req_path = PathBuf::from(trimmed);
    let ext = req_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "avif" | "webp") {
        return Err(StatusCode::FORBIDDEN);
    }

    let canon_root = std::fs::canonicalize(save_directory).map_err(|_| StatusCode::FORBIDDEN)?;
    let canon_file = std::fs::canonicalize(&req_path).map_err(|_| StatusCode::NOT_FOUND)?;
    if !canon_file.starts_with(&canon_root) {
        return Err(StatusCode::FORBIDDEN);
    }

    Ok(canon_file)
}

fn mime_for_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("avif") => "image/avif",
        _ => "application/octet-stream",
    }
}

fn error_response(status: StatusCode) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .body(Vec::new())
        .unwrap_or_else(|_| Response::new(Vec::new()))
}

fn media_response(mime: &str, bytes: Vec<u8>) -> Response<Vec<u8>> {
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header(header::CACHE_CONTROL, "public, max-age=3600")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .body(bytes)
        .unwrap_or_else(|_| Response::new(Vec::new()))
}

fn handle_full_image_request(
    req: Request<Vec<u8>>,
    config_ref: &Arc<RwLock<AppConfig>>,
) -> Response<Vec<u8>> {
    let save_dir = config_ref
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .save_directory
        .clone();
    let path = match resolve_safe_media_path(req.uri().path(), &save_dir) {
        Ok(p) => p,
        Err(status) => return error_response(status),
    };

    match std::fs::read(&path) {
        Ok(bytes) => media_response(mime_for_path(&path), bytes),
        Err(_) => error_response(StatusCode::NOT_FOUND),
    }
}

fn handle_thumbnail_request(
    req: Request<Vec<u8>>,
    config_ref: &Arc<RwLock<AppConfig>>,
    cache: &Arc<Mutex<ThumbCache>>,
) -> Response<Vec<u8>> {
    let save_dir = config_ref
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .save_directory
        .clone();
    let path = match resolve_safe_media_path(req.uri().path(), &save_dir) {
        Ok(p) => p,
        Err(status) => return error_response(status),
    };

    let (file_len, mtime_secs) = std::fs::metadata(&path)
        .map(|meta| {
            let secs = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            (meta.len(), secs)
        })
        .unwrap_or((0, 0));
    let cache_key = (path.clone(), file_len, mtime_secs);

    if let Some(cached) = cache
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&cache_key)
    {
        return media_response("image/jpeg", cached);
    }

    let Ok(img) = image::open(&path) else {
        return error_response(StatusCode::INTERNAL_SERVER_ERROR);
    };
    let thumb = img.thumbnail(640, 640).to_rgb8();
    let mut buf = Cursor::new(Vec::with_capacity(48 * 1024));
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 88);
    if image::ImageEncoder::write_image(
        encoder,
        thumb.as_raw(),
        thumb.width(),
        thumb.height(),
        image::ExtendedColorType::Rgb8,
    )
    .is_err()
    {
        return error_response(StatusCode::INTERNAL_SERVER_ERROR);
    }

    let bytes = buf.into_inner();
    cache
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(cache_key, bytes.clone());
    media_response("image/jpeg", bytes)
}

/// 向 Tauri Builder 注册原图与缩略图异步 URI 协议
pub fn register_media_protocols<R: Runtime>(
    builder: Builder<R>,
    config_ref: Arc<RwLock<AppConfig>>,
) -> Builder<R> {
    let cfg_full = config_ref.clone();
    let cfg_thumb = config_ref;
    let thumb_cache = Arc::new(Mutex::new(ThumbCache::new()));

    builder
        .register_asynchronous_uri_scheme_protocol("gameshot", move |_ctx, req, responder| {
            let cfg = cfg_full.clone();
            tauri::async_runtime::spawn_blocking(move || {
                responder.respond(handle_full_image_request(req, &cfg));
            });
        })
        .register_asynchronous_uri_scheme_protocol("gameshot-thumb", move |_ctx, req, responder| {
            let cfg = cfg_thumb.clone();
            let cache = thumb_cache.clone();
            tauri::async_runtime::spawn_blocking(move || {
                responder.respond(handle_thumbnail_request(req, &cfg, &cache));
            });
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_percent_decode_windows_paths() {
        let encoded = "/C%3A%5CUsers%5CGame%20Shot%5C%E6%88%AA%E5%9B%BE.png";
        let decoded = percent_decode(encoded).unwrap();
        assert_eq!(decoded, "/C:\\Users\\Game Shot\\截图.png");
    }

    #[test]
    fn test_resolve_safe_media_path_blocks_traversal_and_outside_files() {
        let temp_root = std::env::temp_dir().join("gameshot_proto_test_root");
        let outside_dir = std::env::temp_dir().join("gameshot_proto_test_outside");
        let _ = std::fs::create_dir_all(&temp_root);
        let _ = std::fs::create_dir_all(&outside_dir);

        let inside_file = temp_root.join("shot.png");
        let outside_file = outside_dir.join("secret.png");
        let _ = std::fs::write(&inside_file, b"png");
        let _ = std::fs::write(&outside_file, b"png");

        let root_str = temp_root.to_string_lossy().to_string();
        let inside_uri = format!("/{}", inside_file.to_string_lossy());
        let outside_uri = format!("/{}", outside_file.to_string_lossy());
        let traversal_uri = format!("/{}/../gameshot_proto_test_outside/secret.png", root_str);

        assert!(resolve_safe_media_path(&inside_uri, &root_str).is_ok());
        assert_eq!(
            resolve_safe_media_path(&outside_uri, &root_str),
            Err(StatusCode::FORBIDDEN)
        );
        assert_eq!(
            resolve_safe_media_path(&traversal_uri, &root_str),
            Err(StatusCode::FORBIDDEN)
        );
        assert_eq!(
            resolve_safe_media_path("/C:\\test\\shot.exe", &root_str),
            Err(StatusCode::FORBIDDEN)
        );

        let _ = std::fs::remove_dir_all(&temp_root);
        let _ = std::fs::remove_dir_all(&outside_dir);
    }
}
