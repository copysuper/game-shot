//! 应用级 Svelte 5 Runes 响应式状态中心（消除多层 Props Drilling，统一防抖持久化）

import type { AppConfig, CaptureFinishedPayload, TriggerKey } from "$lib/api/types";
import { getConfig, onConfigChanged, saveConfig } from "$lib/api/config";
import { getRecentCaptures, onCaptureFinished, triggerCapture } from "$lib/api/capture";
import {
  getDeviceStatus,
  onDeviceStatusChanged,
  onRecordingCancelled,
  onShortcutRecorded,
  setShortcut,
} from "$lib/api/input";
import {
  getAutostart,
  getGameDvrStatus,
  selectDirectory,
  setAutostart,
  setGameDvrEnabled,
} from "$lib/api/system";
import { themeManager } from "$lib/theme";
import { shortcutRecorder } from "./shortcutRecorder.svelte";
import { updaterState } from "./updaterState.svelte";

class AppState {
  config = $state<AppConfig | null>(null);
  recentCaptures = $state<CaptureFinishedPayload[]>([]);
  toastCapture = $state<CaptureFinishedPayload | null>(null);
  previewCapture = $state<CaptureFinishedPayload | null>(null);
  isCapturing = $state(false);
  statusMessage = $state("准备就绪");
  gameDvrEnabled = $state(true);
  gameDvrChangedNotice = $state<string | null>(null);
  autostartError = $state<string | null>(null);
  deviceStatus = $state<{ connected: boolean; name: string }>({
    connected: false,
    name: "检测中...",
  });
  isWindowVisible = $state(
    typeof document === "undefined" || document.visibilityState === "visible"
  );

  private persistTimer: ReturnType<typeof setTimeout> | null = null;
  private isRefreshingCaptures = false;
  private lastRefreshAt = 0;

  setWindowVisible(visible: boolean) {
    this.isWindowVisible = visible;
    if (typeof document !== "undefined") {
      document.documentElement.classList.toggle("window-hidden", !visible);
    }
    if (!visible) {
      this.toastCapture = null;
    }
  }

  async init(): Promise<() => void> {
    const unlisteners: Array<() => void> = [];

    try {
      const [loadedConfig, recents, realAutostart] = await Promise.all([
        getConfig(),
        getRecentCaptures(),
        getAutostart().catch(() => false),
      ]);

      // 将注册表真实自启状态同步到配置视图
      if (loadedConfig.autostart !== realAutostart) {
        loadedConfig.autostart = realAutostart;
      }

      this.config = loadedConfig;
      this.recentCaptures = recents;
      themeManager.init(loadedConfig.theme);
      void updaterState.init(loadedConfig);

      try {
        this.gameDvrEnabled = await getGameDvrStatus();
      } catch (e) {
        console.warn("获取 GameDVR 注册表状态失败:", e);
      }

      try {
        const dev = await getDeviceStatus();
        this.deviceStatus = { connected: dev.connected, name: dev.deviceName };
      } catch (e) {
        console.warn("获取手柄初始状态失败:", e);
      }

      unlisteners.push(
        await onConfigChanged((newCfg) => {
          this.config = newCfg;
          themeManager.setTheme(newCfg.theme);
          updaterState.syncIgnoredVersion(newCfg.ignored_version);
        })
      );

      unlisteners.push(
        await onCaptureFinished((payload) => {
          const filtered = this.recentCaptures.filter((c) => c.file_path !== payload.file_path);
          this.recentCaptures = [payload, ...filtered.slice(0, 199)];
          if (this.isWindowVisible && document.visibilityState === "visible") {
            this.toastCapture = payload;
          }
          this.statusMessage = `已截取 ${payload.game_name} (${(payload.file_size / 1024).toFixed(0)} KB)`;
        })
      );

      unlisteners.push(
        await onShortcutRecorded((key) => {
          if (this.config) {
            this.config = { ...this.config, shortcut: key };
          }
          shortcutRecorder.finish(key);
          this.statusMessage = `已更新快捷键: ${key.type === "Keyboard" ? key.value : key.value.name}`;
        })
      );

      unlisteners.push(
        await onRecordingCancelled(() => {
          shortcutRecorder.cancel(false);
          this.statusMessage = "已取消快捷键录制";
        })
      );

      unlisteners.push(
        await onDeviceStatusChanged((dev) => {
          this.deviceStatus = { connected: dev.connected, name: dev.deviceName };
        })
      );
    } catch (err) {
      console.error("初始化应用配置失败:", err);
      this.statusMessage = `初始化失败: ${err}`;
    }

    return () => {
      if (this.persistTimer) {
        clearTimeout(this.persistTimer);
        this.persistTimer = null;
      }
      updaterState.dispose();
      unlisteners.forEach((u) => u());
    };
  }

  async refreshCaptures(minCooldownMs = 0) {
    if (this.isRefreshingCaptures) return;
    const now = Date.now();
    if (minCooldownMs > 0 && now - this.lastRefreshAt < minCooldownMs) {
      return;
    }

    this.isRefreshingCaptures = true;
    try {
      const fresh = await getRecentCaptures();
      this.lastRefreshAt = Date.now();
      const unchanged =
        fresh.length === this.recentCaptures.length &&
        fresh.every((item, idx) => {
          const cur = this.recentCaptures[idx];
          return (
            cur &&
            item.file_path === cur.file_path &&
            item.file_size === cur.file_size &&
            item.capture_time === cur.capture_time &&
            item.sdr_preview_path === cur.sdr_preview_path
          );
        });
      if (!unchanged) {
        this.recentCaptures = fresh;
      }
    } catch (e) {
      console.error("刷新截图相册失败:", e);
    } finally {
      this.isRefreshingCaptures = false;
    }
  }

  async patchConfig(partial: Partial<AppConfig>, debounceMs = 0) {
    if (!this.config) return;
    const updated = { ...this.config, ...partial };
    this.config = updated;
    if ("ignored_version" in partial) {
      updaterState.syncIgnoredVersion(updated.ignored_version);
    }

    if (this.persistTimer) {
      clearTimeout(this.persistTimer);
      this.persistTimer = null;
    }

    const flush = async () => {
      try {
        await saveConfig(updated);
      } catch (e) {
        console.error("保存配置失败:", e);
      }
    };

    if (debounceMs > 0) {
      this.persistTimer = setTimeout(flush, debounceMs);
    } else {
      await flush();
    }
  }

  async handleManualCapture() {
    if (this.isCapturing) return;
    this.isCapturing = true;
    this.statusMessage = "正在执行显存捕获与编码...";
    try {
      const res = await triggerCapture();
      this.statusMessage = `截屏完成: ${res.game_name}`;
    } catch (err) {
      this.statusMessage = `截屏失败: ${err}`;
      console.error(err);
    } finally {
      this.isCapturing = false;
    }
  }

  async handleSetShortcut(trigger: TriggerKey) {
    if (!this.config) return;
    try {
      await setShortcut(trigger);
      this.config = { ...this.config, shortcut: trigger };
      this.statusMessage = `快捷键已保存: ${trigger.type === "Keyboard" ? trigger.value : trigger.value.name}`;
    } catch (err) {
      console.error("保存快捷键失败:", err);
    }
  }

  async handleStartRecording() {
    this.statusMessage = "请按下键盘或手柄按键 (Esc 取消)...";
    await shortcutRecorder.start();
  }

  async handleSelectDirectory() {
    if (!this.config) return;
    try {
      const newDir = await selectDirectory();
      if (newDir) {
        await this.patchConfig({ save_directory: newDir });
        this.statusMessage = `存储目录已更新为: ${newDir}`;
        await this.refreshCaptures();
      }
    } catch (e) {
      console.error("选择目录失败:", e);
    }
  }

  async handleToggleAutostart(enable: boolean): Promise<boolean> {
    if (!this.config) return false;
    this.autostartError = null;
    try {
      await setAutostart(enable, this.config.silent_autostart);
      await this.patchConfig({ autostart: enable });
      this.statusMessage = enable ? "已开启开机自启" : "已关闭开机自启";
      return true;
    } catch (e) {
      console.error("设置自启失败:", e);
      const errMsg = `设置开机自启失败: ${e}`;
      this.autostartError = errMsg;
      this.statusMessage = errMsg;
      const real = await getAutostart().catch(() => !enable);
      if (this.config) {
        this.config = { ...this.config, autostart: real };
      }
      return false;
    }
  }

  async handleToggleSilentAutostart(silent: boolean): Promise<boolean> {
    if (!this.config) return false;
    this.autostartError = null;
    try {
      if (this.config.autostart) {
        await setAutostart(true, silent);
      }
      await this.patchConfig({ silent_autostart: silent });
      this.statusMessage = silent ? "已启用静默后台自启" : "已关闭静默后台自启";
      return true;
    } catch (e) {
      console.error("更新静默自启失败:", e);
      const errMsg = `更新静默自启失败: ${e}`;
      this.autostartError = errMsg;
      this.statusMessage = errMsg;
      return false;
    }
  }

  async handleToggleGameDvr(enable: boolean) {
    try {
      await setGameDvrEnabled(enable);
      this.gameDvrEnabled = enable;
      this.gameDvrChangedNotice = enable
        ? "已恢复系统 GameDVR 默认值 (=1，仅影响当前用户 HKCU)。请保存手头工作后自行注销或重启电脑生效。"
        : "已写入 HKCU 注册表禁用 Game Bar 截图 (=0，仅影响当前用户)。请保存手头工作后自行注销或重启电脑生效。";
      this.statusMessage = enable ? "已恢复 Game Bar 默认设置" : "已禁用 Game Bar 截图拦截";
    } catch (e) {
      console.error("切换 GameDVR 失败:", e);
    }
  }
}

export const appState = new AppState();
