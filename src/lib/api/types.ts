//! 前端强类型模型定义

export type FolderOrganization = "Flat" | "Month" | "Game";

/// SDR 基础图像输出格式
export type SdrFormat = "Png" | "Jpeg";

/// HDR 环境输出规则
export type HdrMode = "DualTrack" | "HdrOnly" | "SdrOnly";

/// HDR 图像原盘保存格式
export type HdrFormat = "UltraHdr" | "Avif" | "Jxr";

/// 应用自动更新通道
export type UpdateChannel = "Stable" | "Prerelease";

/// 当前运行包安装形态
export type InstallKind = "Nsis" | "Msi" | "Portable";

/// 向后兼容类型别名 (等价于 SdrFormat)
export type ImageFormat = SdrFormat;

export type TriggerKey =
  | {
      type: "Keyboard";
      value: string;
    }
  | {
      type: "Gamepad";
      value: {
        name: string;
        byte_offset?: number;
        bit_mask?: number;
        buttons?: string[];
      };
    };

export interface DisplayInfo {
  is_hdr: boolean;
  color_space: number;
  color_space_name: string;
  bits_per_color: number;
  width: number;
  height: number;
  monitor_name: string;
  sdr_white_nits?: number;
}

export interface AppConfig {
  save_directory: string;
  folder_organization: FolderOrganization;
  filename_template: string;
  sdr_format: SdrFormat;
  hdr_mode: HdrMode;
  hdr_format: HdrFormat;
  quality: number;
  feedback_sound: boolean;
  feedback_sound_volume: number;
  feedback_osd: boolean;
  feedback_osd_duration_ms: number;
  shortcut: TriggerKey;
  theme: string;
  close_to_tray: boolean;
  autostart: boolean;
  silent_autostart: boolean;
  gallery_auto_refresh: boolean;
  gallery_refresh_interval_secs: number;
  auto_check_update: boolean;
  update_channel: UpdateChannel;
  ignored_version: string | null;
  image_format?: SdrFormat;
}

export interface CaptureFinishedPayload {
  id: string;
  file_path: string;
  sdr_preview_path: string | null;
  file_size: number;
  width: number;
  height: number;
  is_hdr: boolean;
  game_name: string;
  capture_time: string;
  thumbnail_base64: string;
}

export interface DeviceStatusPayload {
  connected: boolean;
  deviceName: string;
}

export interface UpdaterRuntimeInfo {
  current_version: string;
  install_kind: InstallKind;
  pubkey_configured: boolean;
}

export interface UpdateInfo {
  version: string;
  current_version: string;
  pub_date: string | null;
  notes: string;
  is_prerelease: boolean;
  release_url: string;
  install_kind: InstallKind;
  can_auto_install: boolean;
}

export type UpdateCheckResult =
  | {
      status: "UpToDate";
      current_version: string;
      channel: UpdateChannel;
      install_kind: InstallKind;
    }
  | ({
      status: "Available";
    } & UpdateInfo);

export type UpdateProgressStage = "Downloading" | "Verifying" | "Installing";

export interface UpdateProgressPayload {
  stage: UpdateProgressStage;
  downloaded: number;
  total: number | null;
  percent: number | null;
}
