//! 自动更新领域数据模型

use crate::modules::config::model::UpdateChannel;
use serde::{Deserialize, Serialize};

/// 当前运行包安装形态
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallKind {
    /// NSIS 安装包安装
    Nsis,
    /// MSI 安装包安装
    Msi,
    /// 便携免安装版或本地开发运行
    Portable,
}

/// 发现可用更新时的详情信息
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct UpdateInfo {
    /// 目标版本号
    pub version: String,
    /// 当前运行版本号
    pub current_version: String,
    /// 远端发布时间 (RFC3339 文本)
    pub pub_date: Option<String>,
    /// 更新说明文本
    pub notes: String,
    /// 是否为预发布测试版
    pub is_prerelease: bool,
    /// 对应的 GitHub Release 详情页 URL
    pub release_url: String,
    /// 当前客户端安装形态
    pub install_kind: InstallKind,
    /// 是否支持应用内自动下载并覆盖安装
    pub can_auto_install: bool,
}

/// 检查更新结果
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "status")]
pub enum UpdateCheckResult {
    /// 当前已是最新版本
    UpToDate {
        current_version: String,
        channel: UpdateChannel,
        install_kind: InstallKind,
    },
    /// 发现可用的新版本
    Available(UpdateInfo),
}

/// 下载与安装进度阶段
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateProgressStage {
    /// 正在流式下载安装包
    Downloading,
    /// 正在校验 Minisign 数字签名
    Verifying,
    /// 正在启动安装程序覆盖并准备重启
    Installing,
}

/// 推送至前端的更新进度事件载荷
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgressPayload {
    /// 当前阶段
    pub stage: UpdateProgressStage,
    /// 已下载字节数
    pub downloaded: u64,
    /// 总字节数 (若服务端返回 Content-Length)
    pub total: Option<u64>,
    /// 下载百分比 (0.0 ~ 100.0)
    pub percent: Option<f64>,
}

/// 更新器运行时元信息
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct UpdaterRuntimeInfo {
    /// 当前客户端版本
    pub current_version: String,
    /// 当前客户端安装形态
    pub install_kind: InstallKind,
    /// 是否已注入有效的签名公钥
    pub pubkey_configured: bool,
}
