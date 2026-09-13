//! 截图服务 IPC 接口封装

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { CaptureFinishedPayload } from "./types";

export async function triggerCapture(): Promise<CaptureFinishedPayload> {
  return await invoke<CaptureFinishedPayload>("trigger_capture");
}

export async function getRecentCaptures(): Promise<CaptureFinishedPayload[]> {
  return await invoke<CaptureFinishedPayload[]>("get_recent_captures");
}

export async function onCaptureFinished(
  callback: (payload: CaptureFinishedPayload) => void
): Promise<UnlistenFn> {
  return await listen<CaptureFinishedPayload>("game-shot://capture-finished", (event) => {
    callback(event.payload);
  });
}
