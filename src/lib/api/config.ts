//! 配置管理 IPC 接口封装

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { AppConfig } from "./types";

export async function getConfig(): Promise<AppConfig> {
  return await invoke<AppConfig>("get_config");
}

export async function saveConfig(newConfig: AppConfig): Promise<void> {
  await invoke("save_config", { newConfig });
}

export async function resetConfig(): Promise<AppConfig> {
  return await invoke<AppConfig>("reset_config");
}

export async function onConfigChanged(callback: (config: AppConfig) => void): Promise<UnlistenFn> {
  return await listen<AppConfig>("game-shot://config-changed", (event) => {
    callback(event.payload);
  });
}
