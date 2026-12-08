//! 截图服务 IPC 接口与媒体 URL 转换封装

import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { CaptureFinishedPayload, DisplayInfo } from "./types";

export async function triggerCapture(): Promise<CaptureFinishedPayload> {
  return await invoke<CaptureFinishedPayload>("trigger_capture");
}

export async function getRecentCaptures(): Promise<CaptureFinishedPayload[]> {
  return await invoke<CaptureFinishedPayload[]>("get_recent_captures");
}

export async function getDisplayInfo(): Promise<DisplayInfo> {
  return await invoke<DisplayInfo>("get_display_info");
}

export function getFullImageUrl(filePath: string): string {
  return convertFileSrc(filePath, "gameshot");
}

export function getThumbnailUrl(filePath: string): string {
  return convertFileSrc(filePath, "gameshot-thumb");
}

export async function onCaptureFinished(
  callback: (payload: CaptureFinishedPayload) => void
): Promise<UnlistenFn> {
  return await listen<CaptureFinishedPayload>("game-shot://capture-finished", (event) => {
    callback(event.payload);
  });
}

export async function onDisplayChanged(callback: () => void): Promise<UnlistenFn> {
  return await listen("game-shot://display-changed", () => {
    callback();
  });
}
