//! 配置持久化与热更新服务

use super::model::AppConfig;
use std::fs::{create_dir_all, File};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use tauri::{AppHandle, Emitter, Runtime};
use tracing::{error, info, warn};

pub const CONFIG_CHANGED_EVENT: &str = "game-shot://config-changed";

/// 配置管理服务
#[derive(Clone)]
pub struct ConfigService {
    config: Arc<RwLock<AppConfig>>,
    config_path: PathBuf,
}

impl ConfigService {
    /// 初始化配置服务，自动尝试从 AppData 读取历史配置，如不存在则创建默认配置
    pub fn new() -> Self {
        let app_data_dir = dirs::config_dir()
            .map(|p| p.join("GameShot"))
            .unwrap_or_else(|| PathBuf::from("./GameShotConfig"));

        let _ = create_dir_all(&app_data_dir);
        let config_path = app_data_dir.join("config.json");

        let loaded_config = if config_path.exists() {
            match Self::read_config_from_disk(&config_path) {
                Ok(mut cfg) => {
                    info!("📁 [ConfigService] 成功从本地加载配置: {:?}", config_path);
                    if cfg.filename_template == "{game}_{date}_{time}{hdr}" {
                        cfg.filename_template = "{game}_{date}_{time}_{hdr}".to_string();
                        info!("🔄 [ConfigService] 已自动迁移旧版文件名模版为标准占位符格式: {{game}}_{{date}}_{{time}}_{{hdr}}");
                        let _ = Self::write_config_to_disk(&config_path, &cfg);
                    }
                    cfg
                }
                Err(err) => {
                    warn!("⚠️ [ConfigService] 读取本地配置失败，重置为默认: {:?}", err);
                    let def = AppConfig::default();
                    let _ = Self::write_config_to_disk(&config_path, &def);
                    def
                }
            }
        } else {
            info!("📄 [ConfigService] 本地未找到配置，生成初始默认配置: {:?}", config_path);
            let def = AppConfig::default();
            let _ = Self::write_config_to_disk(&config_path, &def);
            def
        };

        Self {
            config: Arc::new(RwLock::new(loaded_config)),
            config_path,
        }
    }

    /// 获取当前生效的全局配置快照
    pub fn get_config(&self) -> AppConfig {
        self.config
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// 获取内部共享引用 (供其他模块如 Capture/Input 直接读写)
    pub fn config_ref(&self) -> Arc<RwLock<AppConfig>> {
        self.config.clone()
    }

    /// 热更新配置并同步持久化到本地文件
    pub fn update_config<R: Runtime>(&self, app: &AppHandle<R>, new_config: AppConfig) -> Result<(), String> {
        info!("⚙️ [ConfigService] 接收到配置热更新请求，正在持久化...");
        Self::write_config_to_disk(&self.config_path, &new_config)?;

        {
            let mut guard = self.config.write().unwrap_or_else(|e| e.into_inner());
            *guard = new_config.clone();
        }

        // 向前端广播配置变更事件
        if let Err(err) = app.emit(CONFIG_CHANGED_EVENT, &new_config) {
            error!("❌ [ConfigService] 广播配置变更事件失败: {:?}", err);
        } else {
            info!("📡 [ConfigService] 已向前端分发最新配置变更");
        }

        Ok(())
    }

    /// 恢复默认配置
    pub fn reset_config<R: Runtime>(&self, app: &AppHandle<R>) -> Result<AppConfig, String> {
        let def = AppConfig::default();
        self.update_config(app, def.clone())?;
        Ok(def)
    }

    fn read_config_from_disk(path: &PathBuf) -> Result<AppConfig, Box<dyn std::error::Error>> {
        let mut file = File::open(path)?;
        let mut content = String::new();
        file.read_to_string(&mut content)?;
        let cfg: AppConfig = serde_json::from_str(&content)?;
        Ok(cfg)
    }

    fn write_config_to_disk(path: &PathBuf, cfg: &AppConfig) -> Result<(), String> {
        let json_str = serde_json::to_string_pretty(cfg)
            .map_err(|e| format!("序列化配置 JSON 失败: {:?}", e))?;
        let mut file = File::create(path)
            .map_err(|e| format!("无法创建配置文件 {:?}: {:?}", path, e))?;
        file.write_all(json_str.as_bytes())
            .map_err(|e| format!("写入配置文件失败: {:?}", e))?;
        Ok(())
    }
}
