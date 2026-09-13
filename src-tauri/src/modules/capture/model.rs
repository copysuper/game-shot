//! 截图业务领域数据模型

use serde::{Deserialize, Serialize};

/// 截图完成通知负载 (供前端悬浮通知条与最近截屏卡片展示)
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct CaptureFinishedPayload {
    /// 唯一标识
    pub id: String,
    /// 主截图文件完整路径 (HDR 模式下为 10-bit AVIF 原盘，SDR 模式下为输出图片)
    pub file_path: String,
    /// SDR 社交预览图完整路径 (若开启双轨保存策略，则包含此预览图)
    pub sdr_preview_path: Option<String>,
    /// 文件体积 (字节)
    pub file_size: usize,
    /// 图像宽度 (像素)
    pub width: usize,
    /// 图像高度 (像素)
    pub height: usize,
    /// 抓屏时桌面是否处于 HDR 状态
    pub is_hdr: bool,
    /// 前台游戏进程名称 (如 "Cyberpunk2077")
    pub game_name: String,
    /// 抓屏时间戳 (人类可读格式)
    pub capture_time: String,
    /// 微型 Base64 预览缩略图 (用于前端即时显示 Toast，无需读取硬盘)
    pub thumbnail_base64: String,
}
