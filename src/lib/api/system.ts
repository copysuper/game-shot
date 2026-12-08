//! 系统操作 IPC 接口封装

import { invoke } from "@tauri-apps/api/core";

export async function openCaptureFolder(): Promise<void> {
  await invoke("open_capture_folder");
}

export async function openLogFolder(): Promise<void> {
  await invoke("open_log_folder");
}

export async function openFileInViewer(filePath: string): Promise<void> {
  await invoke("open_file_in_viewer", { filePath });
}

export async function openGameBarSettings(): Promise<void> {
  await invoke("open_game_bar_settings");
}

export async function selectDirectory(): Promise<string | null> {
  return await invoke<string | null>("select_directory");
}

export async function setAutostart(enable: boolean, silent: boolean = false): Promise<void> {
  await invoke("set_autostart", { enable, silent });
}

export async function getAutostart(): Promise<boolean> {
  return await invoke<boolean>("get_autostart");
}

export async function getGameDvrStatus(): Promise<boolean> {
  return await invoke<boolean>("get_game_dvr_status");
}

export async function setGameDvrEnabled(enable: boolean): Promise<void> {
  await invoke("set_game_dvr_enabled", { enable });
}

export async function minimizeWindow(): Promise<void> {
  await invoke("minimize_window");
}

export async function closeWindow(): Promise<void> {
  await invoke("close_window");
}
