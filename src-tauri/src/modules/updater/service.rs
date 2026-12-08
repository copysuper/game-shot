//! 自动更新服务 (基于 tauri-plugin-updater 与 GitHub Releases)

use super::model::{
    InstallKind, UpdateCheckResult, UpdateInfo, UpdateProgressPayload, UpdateProgressStage,
    UpdaterRuntimeInfo,
};
use crate::modules::config::model::UpdateChannel;
use semver::Version;
use serde::Deserialize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::utils::config::BundleType;
use tauri::{AppHandle, Emitter, Runtime};
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_updater::{Update, UpdaterExt};
use tracing::{debug, error, info, warn};
use url::Url;

const STABLE_MANIFEST_URL: &str =
    "https://github.com/copysuper/game-shot/releases/latest/download/latest.json";
const GITHUB_RELEASES_API: &str =
    "https://api.github.com/repos/copysuper/game-shot/releases?per_page=15";
const GITHUB_RELEASES_PAGE: &str = "https://github.com/copysuper/game-shot/releases";
const GITHUB_REPO_PREFIX: &str = "https://github.com/copysuper/game-shot/";
const PROGRESS_EMIT_INTERVAL: Duration = Duration::from_millis(80);
const UPDATE_PROGRESS_EVENT: &str = "updater:progress";

#[derive(Deserialize, Debug)]
struct GitHubReleaseAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Deserialize, Debug)]
struct GitHubRelease {
    tag_name: String,
    html_url: String,
    draft: bool,
    prerelease: bool,
    body: Option<String>,
    assets: Vec<GitHubReleaseAsset>,
}

struct ResolvedEndpoint {
    manifest_url: String,
    release_url: Option<String>,
    fallback_notes: Option<String>,
    is_prerelease: bool,
}

struct PendingUpdate {
    update: Update,
    info: UpdateInfo,
}

struct InstallingGuard {
    flag: Arc<AtomicBool>,
}

impl Drop for InstallingGuard {
    fn drop(&mut self) {
        self.flag.store(false, Ordering::SeqCst);
    }
}

/// 应用自动更新服务
#[derive(Clone)]
pub struct UpdaterService {
    pending_update: Arc<Mutex<Option<PendingUpdate>>>,
    is_installing: Arc<AtomicBool>,
}

impl Default for UpdaterService {
    fn default() -> Self {
        Self::new()
    }
}

impl UpdaterService {
    /// 创建自动更新服务实例
    pub fn new() -> Self {
        Self {
            pending_update: Arc::new(Mutex::new(None)),
            is_installing: Arc::new(AtomicBool::new(false)),
        }
    }

    /// 识别当前运行的安装包形态 (NSIS / MSI / Portable)
    pub fn detect_install_kind() -> InstallKind {
        match tauri::utils::platform::bundle_type() {
            Some(BundleType::Nsis) => InstallKind::Nsis,
            Some(BundleType::Msi) => InstallKind::Msi,
            _ => InstallKind::Portable,
        }
    }

    /// 判断当前构建是否已配置有效的签名公钥 (pubkey)
    pub fn is_pubkey_configured<R: Runtime>(app: &AppHandle<R>) -> bool {
        app.config()
            .plugins
            .0
            .get("updater")
            .and_then(|v| v.get("pubkey"))
            .and_then(|v| v.as_str())
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false)
    }

    /// 获取更新器运行时信息
    pub fn get_runtime_info<R: Runtime>(&self, app: &AppHandle<R>) -> UpdaterRuntimeInfo {
        UpdaterRuntimeInfo {
            current_version: app.package_info().version.to_string(),
            install_kind: Self::detect_install_kind(),
            pubkey_configured: Self::is_pubkey_configured(app),
        }
    }

    /// 检查远端 GitHub Release 更新
    pub async fn check_update<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        channel: UpdateChannel,
    ) -> Result<UpdateCheckResult, String> {
        let current_version = app.package_info().version.to_string();
        let install_kind = Self::detect_install_kind();
        info!(
            current_version = %current_version,
            ?channel,
            ?install_kind,
            "🔍 [Updater] 开始检查更新"
        );

        let endpoint = match self.resolve_manifest_endpoint(channel, &current_version).await? {
            Some(ep) => ep,
            None => {
                self.clear_pending_update();
                info!("✅ [Updater] 测试版通道暂无可用更新清单");
                return Ok(UpdateCheckResult::UpToDate {
                    current_version,
                    channel,
                    install_kind,
                });
            }
        };

        let url = Url::parse(&endpoint.manifest_url)
            .map_err(|e| format!("解析更新清单地址失败: {e}"))?;

        let updater = app
            .updater_builder()
            .endpoints(vec![url])
            .map_err(|e| format!("配置更新节点失败: {e}"))?
            .timeout(Duration::from_secs(20))
            .header("User-Agent", format!("GameShot/{current_version}"))
            .map_err(|e| format!("构造请求头失败: {e}"))?
            .build()
            .map_err(|e| format!("初始化更新器失败: {e}"))?;

        let check_res = updater.check().await.map_err(|e| {
            let msg = format_updater_error(&e);
            warn!(error = %e, "⚠️ [Updater] 检查更新请求失败");
            msg
        })?;

        let Some(update) = check_res else {
            self.clear_pending_update();
            info!(%current_version, "✅ [Updater] 当前已是最新版本");
            return Ok(UpdateCheckResult::UpToDate {
                current_version,
                channel,
                install_kind,
            });
        };

        let info = build_update_info(&update, &endpoint, install_kind);
        info!(
            new_version = %info.version,
            can_auto_install = info.can_auto_install,
            "✨ [Updater] 发现可用更新"
        );

        if info.can_auto_install {
            self.store_pending_update(PendingUpdate {
                update,
                info: info.clone(),
            });
        } else {
            self.clear_pending_update();
        }

        Ok(UpdateCheckResult::Available(info))
    }

    /// 下载并执行校验与覆盖安装（仅支持 NSIS / MSI 安装版）
    pub async fn download_and_install<R: Runtime>(&self, app: &AppHandle<R>) -> Result<(), String> {
        if self
            .is_installing
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err("更新任务正在进行中，请勿重复触发。".to_string());
        }
        let _guard = InstallingGuard {
            flag: self.is_installing.clone(),
        };

        let install_kind = Self::detect_install_kind();
        if install_kind == InstallKind::Portable {
            return Err("当前为便携版运行模式，请前往 GitHub Release 页面下载新版便携包。".to_string());
        }

        if !Self::is_pubkey_configured(app) {
            return Err(
                "当前构建尚未配置更新签名公钥 (pubkey)，无法校验安装包签名，请前往 GitHub Release 手动下载。"
                    .to_string(),
            );
        }

        let (update, info) = self
            .take_pending_update_clone()
            .ok_or_else(|| "暂无可安装的待更新版本，请先重新检查更新。".to_string())?;

        info!(
            version = %info.version,
            ?install_kind,
            "⬇️ [Updater] 开始下载更新包"
        );

        let downloaded = Arc::new(AtomicU64::new(0));
        let total_bytes = Arc::new(AtomicU64::new(0));
        let mut last_emit = Instant::now() - PROGRESS_EMIT_INTERVAL;
        emit_progress(app, UpdateProgressStage::Downloading, 0, None);

        let app_for_chunk = app.clone();
        let downloaded_for_chunk = downloaded.clone();
        let total_for_chunk = total_bytes.clone();

        let app_for_finish = app.clone();
        let downloaded_for_finish = downloaded.clone();
        let total_for_finish = total_bytes.clone();

        let install_res = update
            .download_and_install(
                move |chunk_len, content_length| {
                    let cur = downloaded_for_chunk
                        .fetch_add(chunk_len as u64, Ordering::Relaxed)
                        .saturating_add(chunk_len as u64);
                    if let Some(total) = content_length {
                        total_for_chunk.store(total, Ordering::Relaxed);
                    }
                    let reached_end = content_length.is_some_and(|t| cur >= t);
                    if last_emit.elapsed() >= PROGRESS_EMIT_INTERVAL || reached_end {
                        last_emit = Instant::now();
                        emit_progress(
                            &app_for_chunk,
                            UpdateProgressStage::Downloading,
                            cur,
                            content_length,
                        );
                    }
                },
                move || {
                    let cur = downloaded_for_finish.load(Ordering::Relaxed);
                    let total = match total_for_finish.load(Ordering::Relaxed) {
                        0 => None,
                        v => Some(v),
                    };
                    emit_progress(
                        &app_for_finish,
                        UpdateProgressStage::Verifying,
                        cur,
                        total,
                    );
                },
            )
            .await;

        if let Err(err) = install_res {
            error!(error = %err, "❌ [Updater] 下载或安装更新失败");
            return Err(format_updater_error(&err));
        }

        let final_downloaded = downloaded.load(Ordering::Relaxed);
        let final_total = match total_bytes.load(Ordering::Relaxed) {
            0 => None,
            v => Some(v),
        };
        emit_progress(
            app,
            UpdateProgressStage::Installing,
            final_downloaded,
            final_total,
        );
        info!(version = %info.version, "🚀 [Updater] 安装程序已拉起，即将重启应用");
        Ok(())
    }

    /// 打开 GitHub Release 页面（仅允许本仓库 HTTPS 链接）
    pub fn open_release_page<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        url: Option<String>,
    ) -> Result<(), String> {
        let target = url.unwrap_or_else(|| GITHUB_RELEASES_PAGE.to_string());
        validate_release_url(&target)?;
        info!(url = %target, "🌐 [Updater] 打开 GitHub Release 页面");
        app.opener()
            .open_url(&target, None::<&str>)
            .map_err(|e| format!("打开浏览器失败: {e}"))
    }

    async fn resolve_manifest_endpoint(
        &self,
        channel: UpdateChannel,
        current_version: &str,
    ) -> Result<Option<ResolvedEndpoint>, String> {
        if channel == UpdateChannel::Stable {
            return Ok(Some(ResolvedEndpoint {
                manifest_url: STABLE_MANIFEST_URL.to_string(),
                release_url: None,
                fallback_notes: None,
                is_prerelease: false,
            }));
        }

        debug!("🔎 [Updater] 正在通过 GitHub Releases API 查询测试版清单...");
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| format!("创建 HTTP 客户端失败: {e}"))?;

        let response = client
            .get(GITHUB_RELEASES_API)
            .header("User-Agent", format!("GameShot/{current_version}"))
            .header("Accept", "application/vnd.github+json")
            .send()
            .await
            .map_err(|e| format!("请求 GitHub Releases 失败，请检查网络连接: {e}"))?;

        if !response.status().is_success() {
            return Err(format!(
                "GitHub Releases API 返回异常状态 ({})",
                response.status()
            ));
        }

        let releases: Vec<GitHubRelease> = response
            .json()
            .await
            .map_err(|e| format!("解析 GitHub Releases 响应失败: {e}"))?;

        Ok(select_latest_manifest_release(&releases))
    }

    fn store_pending_update(&self, pending: PendingUpdate) {
        if let Ok(mut guard) = self.pending_update.lock() {
            *guard = Some(pending);
        }
    }

    fn clear_pending_update(&self) {
        if let Ok(mut guard) = self.pending_update.lock() {
            *guard = None;
        }
    }

    fn take_pending_update_clone(&self) -> Option<(Update, UpdateInfo)> {
        self.pending_update
            .lock()
            .ok()
            .and_then(|guard| guard.as_ref().map(|p| (p.update.clone(), p.info.clone())))
    }
}

/// 从 GitHub Releases 列表中选出 SemVer 最高且包含 `latest.json` 资产的非草稿版本
fn select_latest_manifest_release(releases: &[GitHubRelease]) -> Option<ResolvedEndpoint> {
    let mut best: Option<(Version, &GitHubRelease, &GitHubReleaseAsset)> = None;

    for release in releases {
        if release.draft {
            continue;
        }
        let Some(manifest_asset) = release.assets.iter().find(|a| a.name == "latest.json") else {
            continue;
        };
        let raw_ver = release.tag_name.trim_start_matches('v');
        let Ok(ver) = Version::parse(raw_ver) else {
            continue;
        };
        let is_newer = best
            .as_ref()
            .is_none_or(|(best_ver, _, _)| ver > *best_ver);
        if is_newer {
            best = Some((ver, release, manifest_asset));
        }
    }

    best.map(|(_, release, asset)| ResolvedEndpoint {
        manifest_url: asset.browser_download_url.clone(),
        release_url: Some(release.html_url.clone()),
        fallback_notes: release.body.clone(),
        is_prerelease: release.prerelease,
    })
}

fn build_update_info(
    update: &Update,
    endpoint: &ResolvedEndpoint,
    install_kind: InstallKind,
) -> UpdateInfo {
    let pub_date = update
        .raw_json
        .get("pub_date")
        .and_then(|v| v.as_str())
        .map(ToString::to_string);

    let notes = update
        .body
        .clone()
        .or_else(|| endpoint.fallback_notes.clone())
        .unwrap_or_else(|| "暂无更新说明。".to_string());

    let release_url = endpoint.release_url.clone().unwrap_or_else(|| {
        format!(
            "https://github.com/copysuper/game-shot/releases/tag/v{}",
            update.version
        )
    });

    let is_prerelease = endpoint.is_prerelease || update.version.contains('-');

    UpdateInfo {
        version: update.version.clone(),
        current_version: update.current_version.clone(),
        pub_date,
        notes,
        is_prerelease,
        release_url,
        install_kind,
        can_auto_install: install_kind != InstallKind::Portable,
    }
}

fn emit_progress<R: Runtime>(
    app: &AppHandle<R>,
    stage: UpdateProgressStage,
    downloaded: u64,
    total: Option<u64>,
) {
    let percent = total.and_then(|t| {
        if t == 0 {
            None
        } else {
            Some(((downloaded as f64 / t as f64) * 100.0).min(100.0))
        }
    });
    let _ = app.emit(
        UPDATE_PROGRESS_EVENT,
        UpdateProgressPayload {
            stage,
            downloaded,
            total,
            percent,
        },
    );
}

fn validate_release_url(target: &str) -> Result<(), String> {
    if target == GITHUB_RELEASES_PAGE || target.starts_with(GITHUB_REPO_PREFIX) {
        Ok(())
    } else {
        Err("仅允许打开 GameShot 官方 GitHub Release 页面。".to_string())
    }
}

fn format_updater_error(err: &tauri_plugin_updater::Error) -> String {
    let raw = err.to_string();
    if raw.contains("404") || raw.contains("ReleaseNotFound") {
        return "远端暂未找到更新清单 (latest.json)，请确认最新 Release 已包含签名更新资产。".to_string();
    }
    if raw.contains("Signature") || raw.contains("pubkey") {
        return "安装包数字签名校验失败，已中止安装。".to_string();
    }
    format!("检查或安装更新失败: {raw}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_release(
        tag: &str,
        draft: bool,
        prerelease: bool,
        has_manifest: bool,
    ) -> GitHubRelease {
        let mut assets = vec![GitHubReleaseAsset {
            name: "game-shot_0.2.0_x64-setup.exe".to_string(),
            browser_download_url: "https://example.com/setup.exe".to_string(),
        }];
        if has_manifest {
            assets.push(GitHubReleaseAsset {
                name: "latest.json".to_string(),
                browser_download_url: format!("https://example.com/{tag}/latest.json"),
            });
        }
        GitHubRelease {
            tag_name: tag.to_string(),
            html_url: format!("https://github.com/copysuper/game-shot/releases/tag/{tag}"),
            draft,
            prerelease,
            body: Some(format!("Notes for {tag}")),
            assets,
        }
    }

    #[test]
    fn test_select_latest_manifest_release_prefers_highest_semver_with_manifest() {
        let releases = vec![
            make_release("v0.3.0-draft.1", true, true, true),
            make_release("v0.2.0-beta.1", false, true, true),
            make_release("v0.2.0-beta.2", false, true, true),
            make_release("v0.2.1-rc.1", false, true, false),
        ];

        let selected = select_latest_manifest_release(&releases).expect("应选中 v0.2.0-beta.2");
        assert_eq!(selected.manifest_url, "https://example.com/v0.2.0-beta.2/latest.json");
        assert!(selected.is_prerelease);
    }

    #[test]
    fn test_select_latest_manifest_release_prefers_stable_over_lower_prerelease() {
        let releases = vec![
            make_release("v0.2.0-beta.5", false, true, true),
            make_release("v0.2.0", false, false, true),
        ];

        let selected = select_latest_manifest_release(&releases).expect("应选中 v0.2.0");
        assert_eq!(selected.manifest_url, "https://example.com/v0.2.0/latest.json");
        assert!(!selected.is_prerelease);
    }

    #[test]
    fn test_validate_release_url_whitelist() {
        assert!(validate_release_url("https://github.com/copysuper/game-shot/releases").is_ok());
        assert!(
            validate_release_url("https://github.com/copysuper/game-shot/releases/tag/v0.2.0")
                .is_ok()
        );
        assert!(validate_release_url("https://evil.example.com/malware").is_err());
        assert!(validate_release_url("javascript:alert(1)").is_err());
    }
}
