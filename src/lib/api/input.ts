//! 输入与按键录制 IPC 接口封装

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { DeviceStatusPayload, TriggerKey } from "./types";

export async function startRecordingShortcut(): Promise<void> {
  await invoke("start_recording_shortcut");
}

export async function cancelRecordingShortcut(): Promise<void> {
  await invoke("cancel_recording_shortcut");
}

export async function setShortcut(shortcut: TriggerKey): Promise<void> {
  await invoke("set_shortcut", { shortcut });
}

export async function getCurrentShortcut(): Promise<TriggerKey> {
  return await invoke<TriggerKey>("get_current_shortcut");
}

export async function isRecording(): Promise<boolean> {
  return await invoke<boolean>("is_recording");
}

export async function getDeviceStatus(): Promise<DeviceStatusPayload> {
  return await invoke<DeviceStatusPayload>("get_device_status");
}

export async function onShortcutRecorded(
  callback: (key: TriggerKey) => void
): Promise<UnlistenFn> {
  return await listen<TriggerKey>("game-shot://shortcut-recorded", (event) => {
    callback(event.payload);
  });
}

export async function onRecordingCancelled(callback: () => void): Promise<UnlistenFn> {
  return await listen("game-shot://recording-cancelled", () => {
    callback();
  });
}

export async function onDeviceStatusChanged(
  callback: (payload: DeviceStatusPayload) => void
): Promise<UnlistenFn> {
  return await listen<DeviceStatusPayload>("game-shot://device-status-changed", (event) => {
    callback(event.payload);
  });
}
