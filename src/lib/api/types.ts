//! 前端强类型模型定义

export type FolderOrganization = "Flat" | "Month" | "Game";

/// 截图输出格式 (易拓展架构: Png, Jpeg; 架构预留 UltraHdr, HdrDualTrack)
export type ImageFormat = "Png" | "Jpeg";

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
}

export interface AppConfig {
  save_directory: string;
  folder_organization: FolderOrganization;
  filename_template: string;
  image_format: ImageFormat;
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
