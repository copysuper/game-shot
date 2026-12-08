//! 应用自动更新 Svelte 5 Runes 状态管理

import type {
  AppConfig,
  UpdateChannel,
  UpdateInfo,
  UpdateProgressPayload,
  UpdaterRuntimeInfo,
} from "$lib/api/types";
import {
  checkUpdate,
  downloadAndInstallUpdate,
  getUpdaterRuntimeInfo,
  onUpdateProgress,
  openReleasePage,
} from "$lib/api/updater";

export type UpdateStatus =
  | "idle"
  | "checking"
  | "up-to-date"
  | "available"
  | "downloading"
  | "verifying"
  | "installing"
  | "error";

class UpdaterState {
  runtimeInfo = $state<UpdaterRuntimeInfo | null>(null);
  status = $state<UpdateStatus>("idle");
  availableUpdate = $state<UpdateInfo | null>(null);
  progress = $state<UpdateProgressPayload | null>(null);
  errorMessage = $state<string | null>(null);
  lastCheckedAt = $state<string | null>(null);
  ignoredVersion = $state<string | null>(null);

  hasUnreadUpdate = $derived(
    this.availableUpdate !== null && this.availableUpdate.version !== this.ignoredVersion
  );

  private autoCheckTimer: ReturnType<typeof setTimeout> | null = null;
  private progressUnlisten: (() => void) | null = null;

  async init(config: AppConfig): Promise<void> {
    this.ignoredVersion = config.ignored_version;

    try {
      this.runtimeInfo = await getUpdaterRuntimeInfo();
    } catch (err) {
      console.warn("获取更新器运行时信息失败:", err);
    }

    try {
      if (!this.progressUnlisten) {
        this.progressUnlisten = await onUpdateProgress((payload) => {
          this.progress = payload;
          if (payload.stage === "Downloading") {
            this.status = "downloading";
          } else if (payload.stage === "Verifying") {
            this.status = "verifying";
          } else if (payload.stage === "Installing") {
            this.status = "installing";
          }
        });
      }
    } catch (err) {
      console.warn("注册更新进度监听失败:", err);
    }

    if (config.auto_check_update) {
      if (this.autoCheckTimer) {
        clearTimeout(this.autoCheckTimer);
      }
      this.autoCheckTimer = setTimeout(() => {
        void this.checkForUpdate(config.update_channel, { silent: true });
      }, 5000);
    }
  }

  syncIgnoredVersion(version: string | null) {
    this.ignoredVersion = version;
  }

  async checkForUpdate(
    channel?: UpdateChannel,
    options: { silent?: boolean } = {}
  ): Promise<void> {
    if (
      this.status === "checking" ||
      this.status === "downloading" ||
      this.status === "verifying" ||
      this.status === "installing"
    ) {
      return;
    }

    const silent = options.silent ?? false;
    this.status = "checking";
    this.errorMessage = null;
    this.progress = null;

    try {
      const result = await checkUpdate(channel);
      this.lastCheckedAt = new Date().toLocaleTimeString([], {
        hour: "2-digit",
        minute: "2-digit",
      });

      if (result.status === "Available") {
        const { status: _tag, ...info } = result;
        this.availableUpdate = info;
        this.status = "available";
      } else {
        this.availableUpdate = null;
        this.status = "up-to-date";
      }
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      if (silent) {
        console.warn("后台静默检查更新失败:", msg);
        this.status = "idle";
      } else {
        this.errorMessage = msg;
        this.status = "error";
      }
    }
  }

  async installUpdate(): Promise<void> {
    if (!this.availableUpdate) return;
    if (!this.availableUpdate.can_auto_install) {
      await openReleasePage(this.availableUpdate.release_url);
      return;
    }

    this.errorMessage = null;
    this.progress = {
      stage: "Downloading",
      downloaded: 0,
      total: null,
      percent: 0,
    };
    this.status = "downloading";

    try {
      await downloadAndInstallUpdate();
      this.status = "installing";
    } catch (err) {
      this.errorMessage = err instanceof Error ? err.message : String(err);
      this.status = "error";
    }
  }

  async openRelease(): Promise<void> {
    try {
      await openReleasePage(this.availableUpdate?.release_url);
    } catch (err) {
      console.error("打开 GitHub Release 页面失败:", err);
    }
  }

  dispose(): void {
    if (this.autoCheckTimer) {
      clearTimeout(this.autoCheckTimer);
      this.autoCheckTimer = null;
    }
    if (this.progressUnlisten) {
      this.progressUnlisten();
      this.progressUnlisten = null;
    }
  }
}

export const updaterState = new UpdaterState();
