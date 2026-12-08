//! 自动更新 IPC 接口封装

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  UpdateChannel,
  UpdateCheckResult,
  UpdateProgressPayload,
  UpdaterRuntimeInfo,
} from "./types";

export async function getUpdaterRuntimeInfo(): Promise<UpdaterRuntimeInfo> {
  return await invoke<UpdaterRuntimeInfo>("get_updater_runtime_info");
}

export async function checkUpdate(channel?: UpdateChannel): Promise<UpdateCheckResult> {
  return await invoke<UpdateCheckResult>("check_update", { channel: channel ?? null });
}

export async function downloadAndInstallUpdate(): Promise<void> {
  await invoke("download_and_install_update");
}

export async function openReleasePage(url?: string): Promise<void> {
  await invoke("open_release_page", { url: url ?? null });
}

export async function onUpdateProgress(
  callback: (payload: UpdateProgressPayload) => void
): Promise<UnlistenFn> {
  return await listen<UpdateProgressPayload>("updater:progress", (event) => {
    callback(event.payload);
  });
}
