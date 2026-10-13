<script lang="ts">
  import { onMount } from "svelte";
  import TitleBar from "$lib/components/TitleBar.svelte";
  import Navigation, { type ActiveTab } from "$lib/components/Navigation.svelte";
  import RestartModal from "$lib/components/RestartModal.svelte";
  import ImagePreviewModal from "$lib/components/ImagePreviewModal.svelte";
  import CaptureToast from "$lib/components/CaptureToast.svelte";

  import DashboardView from "$lib/views/DashboardView.svelte";
  import GalleryView from "$lib/views/GalleryView.svelte";
  import SettingsView from "$lib/views/SettingsView.svelte";

  import type { AppConfig, CaptureFinishedPayload, TriggerKey } from "$lib/api/types";
  import { getConfig, saveConfig, onConfigChanged } from "$lib/api/config";
  import { triggerCapture, getRecentCaptures, onCaptureFinished } from "$lib/api/capture";
  import {
    startRecordingShortcut,
    setShortcut,
    onShortcutRecorded,
    onDeviceStatusChanged
  } from "$lib/api/input";
  import {
    selectDirectory,
    setAutostart,
    getGameDvrStatus,
    setGameDvrEnabled,
    restartComputer
  } from "$lib/api/system";
  import { themeManager } from "$lib/theme";
  import { shortcutRecorder } from "$lib/stores/shortcutRecorder.svelte";
  import { Loader2 } from "lucide-svelte";

  let activeTab = $state<ActiveTab>("dashboard");
  let config = $state<AppConfig | null>(null);
  let recentCaptures = $state<CaptureFinishedPayload[]>([]);
  let toastCapture = $state<CaptureFinishedPayload | null>(null);
  let previewCapture = $state<CaptureFinishedPayload | null>(null);
  let isCapturing = $state(false);
  let statusMessage = $state("准备就绪");
  let gameDvrEnabled = $state(true);
  let showRestartModal = $state(false);
  let isRestarting = $state(false);
  let deviceStatus = $state<{ connected: boolean; name: string }>({
    connected: true,
    name: "Xbox Controller"
  });

  onMount(() => {
    let unlisteners: Array<() => void> = [];

    async function initialize() {
      try {
        const loadedConfig = await getConfig();
        config = loadedConfig;
        themeManager.init(loadedConfig.theme);

        const recents = await getRecentCaptures();
        recentCaptures = recents;

        try {
          gameDvrEnabled = await getGameDvrStatus();
        } catch (e) {
          console.warn("获取 GameDVR 注册表状态失败:", e);
        }

        // 注册系统与硬件级 IPC 事件监听
        unlisteners.push(
          await onConfigChanged((newCfg) => {
            config = newCfg;
          })
        );

        unlisteners.push(
          await onCaptureFinished((payload) => {
            recentCaptures = [payload, ...recentCaptures.slice(0, 19)];
            toastCapture = payload;
            statusMessage = `已截取 ${payload.game_name} (${(payload.file_size / 1024).toFixed(0)} KB)`;
          })
        );

        unlisteners.push(
          await onShortcutRecorded((key) => {
            if (config) config.shortcut = key;
            shortcutRecorder.finish(key);
            statusMessage = `已更新快捷键: ${key.type === 'Keyboard' ? key.value : key.value.name}`;
          })
        );

        unlisteners.push(
          await onDeviceStatusChanged((dev) => {
            deviceStatus = { connected: dev.connected, name: dev.deviceName };
          })
        );
      } catch (err) {
        console.error("初始化应用配置失败:", err);
      }
    }

    initialize();
    return () => {
      unlisteners.forEach((u) => u());
    };
  });

  async function persistConfig(updated: AppConfig) {
    config = updated;
    try {
      await saveConfig(updated);
    } catch (e) {
      console.error("保存配置失败:", e);
    }
  }

  async function handleManualCapture() {
    if (isCapturing) return;
    isCapturing = true;
    statusMessage = "正在执行显存捕获与编码...";
    try {
      const res = await triggerCapture();
      toastCapture = res;
      statusMessage = `截屏完成: ${res.game_name}`;
    } catch (err) {
      statusMessage = `截屏失败: ${err}`;
      console.error(err);
    } finally {
      isCapturing = false;
    }
  }

  async function handleSetShortcut(trigger: TriggerKey) {
    if (!config) return;
    try {
      await setShortcut(trigger);
      config.shortcut = trigger;
      statusMessage = `快捷键已保存: ${trigger.type === 'Keyboard' ? trigger.value : trigger.value.name}`;
    } catch (err) {
      console.error("保存快捷键失败:", err);
    }
  }

  async function handleStartRecording() {
    shortcutRecorder.start();
    statusMessage = "请按下键盘或手柄按键...";
    try {
      await startRecordingShortcut();
    } catch (e) {
      console.error("开启录制失败:", e);
    }
  }

  async function handleSelectDirectory() {
    if (!config) return;
    try {
      const newDir = await selectDirectory();
      if (newDir) {
        await persistConfig({ ...config, save_directory: newDir });
        statusMessage = `存储目录已更新为: ${newDir}`;
      }
    } catch (e) {
      console.error("选择目录失败:", e);
    }
  }

  async function handleToggleAutostart(enable: boolean) {
    if (!config) return;
    try {
      await setAutostart(enable);
      await persistConfig({ ...config, autostart: enable });
      statusMessage = enable ? "已开启开机自启" : "已关闭开机自启";
    } catch (e) {
      console.error("设置自启失败:", e);
    }
  }

  async function handleToggleGameDvr(enable: boolean) {
    try {
      await setGameDvrEnabled(enable);
      gameDvrEnabled = enable;
      showRestartModal = true;
      statusMessage = enable ? "已恢复 Game Bar 默认设置" : "已修改注册表屏蔽 Game Bar 截图";
    } catch (e) {
      console.error("切换 GameDVR 失败:", e);
    }
  }

  async function handleConfirmRestart() {
    isRestarting = true;
    statusMessage = "正在调起系统重启...";
    try {
      await restartComputer();
    } catch (e) {
      console.error("重启失败:", e);
      isRestarting = false;
    }
  }
</script>

<svelte:window
  onkeydown={(e) => shortcutRecorder.handleKeyDown(e, handleSetShortcut)}
  onkeyup={(e) => shortcutRecorder.handleKeyUp(e, handleSetShortcut)}
/>

<div class="flex flex-col h-screen overflow-hidden bg-[var(--bg-base)] text-[var(--text-primary)]">
  <!-- 自定义现代化 Windows 标题栏 -->
  <TitleBar
    currentTheme={config?.theme ?? 'dark'}
    closeToTray={config?.close_to_tray ?? true}
    onThemeChange={(themeId) => config && persistConfig({ ...config, theme: themeId })}
  />

  <!-- 页面全局主导航标签栏 -->
  <div class="px-6 py-2.5 flex items-center justify-between border-b border-[var(--border-subtle)] bg-[var(--bg-card)] shrink-0">
    <Navigation
      {activeTab}
      captureCount={recentCaptures.length}
      onChangeTab={(tab) => (activeTab = tab)}
    />

    <div class="text-[11px] font-mono text-[var(--text-muted)] truncate max-w-[280px]">
      {statusMessage}
    </div>
  </div>

  <!-- 多视图渲染主体容器 -->
  <div class="flex-1 overflow-y-auto px-6 py-5">
    {#if config}
      {#if activeTab === 'dashboard'}
        <DashboardView
          {config}
          {recentCaptures}
          {isCapturing}
          isRecordingKey={shortcutRecorder.isRecording}
          {deviceStatus}
          {statusMessage}
          onManualCapture={handleManualCapture}
          onStartRecording={handleStartRecording}
          onCancelRecording={() => shortcutRecorder.cancel()}
          onSetShortcutPreset={handleSetShortcut}
          onSelectCaptureForPreview={(cap) => (previewCapture = cap)}
        />
      {:else if activeTab === 'gallery'}
        <GalleryView
          captures={recentCaptures}
          onSelectCaptureForPreview={(cap) => (previewCapture = cap)}
        />
      {:else if activeTab === 'settings'}
        <SettingsView
          {config}
          recentCapture={recentCaptures.length > 0 ? recentCaptures[0] : null}
          {gameDvrEnabled}
          onSelectDirectory={handleSelectDirectory}
          onChangeFolderOrganization={(org) => config && persistConfig({ ...config, folder_organization: org })}
          onChangeNamingTemplate={(tmpl) => config && persistConfig({ ...config, filename_template: tmpl })}
          onChangeSdrFormat={(fmt) => config && persistConfig({ ...config, sdr_format: fmt })}
          onChangeHdrMode={(mode) => config && persistConfig({ ...config, hdr_mode: mode })}
          onChangeHdrFormat={(fmt) => config && persistConfig({ ...config, hdr_format: fmt })}
          onChangeQuality={(q) => config && persistConfig({ ...config, quality: q })}
          onToggleSound={(en) => config && persistConfig({ ...config, feedback_sound: en })}
          onChangeSoundVolume={(v) => config && persistConfig({ ...config, feedback_sound_volume: v })}
          onToggleOsd={(en) => config && persistConfig({ ...config, feedback_osd: en })}
          onChangeOsdDuration={(d) => config && persistConfig({ ...config, feedback_osd_duration_ms: d })}
          onToggleCloseToTray={(en) => config && persistConfig({ ...config, close_to_tray: en })}
          onToggleAutostart={handleToggleAutostart}
          onToggleSilentAutostart={(en) => config && persistConfig({ ...config, silent_autostart: en })}
          onToggleGameDvr={handleToggleGameDvr}
        />
      {/if}
      <div class="h-6"></div>
    {:else}
      <div class="h-full flex flex-col items-center justify-center space-y-3 text-[var(--text-muted)]">
        <Loader2 size={24} class="animate-spin text-sky-400" />
        <span class="text-xs">正在装载 GameShot 模块与配置...</span>
      </div>
    {/if}
  </div>

  <!-- 截图完成右下角通知 Toast -->
  {#if toastCapture}
    <CaptureToast payload={toastCapture} onClose={() => (toastCapture = null)} />
  {/if}

  <!-- 大图预览模态框 -->
  <ImagePreviewModal capture={previewCapture} onClose={() => (previewCapture = null)} />

  <!-- 注册表变更重启系统弹窗 -->
  <RestartModal
    isOpen={showRestartModal}
    {isRestarting}
    onClose={() => (showRestartModal = false)}
    onConfirmRestart={handleConfirmRestart}
  />
</div>
