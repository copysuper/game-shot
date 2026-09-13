<script lang="ts">
  import { onMount } from "svelte";
  import TitleBar from "$lib/components/TitleBar.svelte";
  import ShortcutCard from "$lib/components/ShortcutCard.svelte";
  import StorageSettings from "$lib/components/StorageSettings.svelte";
  import NamingTemplateSettings from "$lib/components/NamingTemplateSettings.svelte";
  import QualitySettings from "$lib/components/QualitySettings.svelte";
  import FeedbackSettings from "$lib/components/FeedbackSettings.svelte";
  import CaptureToast from "$lib/components/CaptureToast.svelte";

  import type { AppConfig, CaptureFinishedPayload, TriggerKey } from "$lib/api/types";
  import { getConfig, saveConfig, onConfigChanged } from "$lib/api/config";
  import { triggerCapture, getRecentCaptures, onCaptureFinished } from "$lib/api/capture";
  import {
    startRecordingShortcut,
    cancelRecordingShortcut,
    setShortcut,
    onShortcutRecorded,
    onDeviceStatusChanged
  } from "$lib/api/input";
  import {
    openCaptureFolder,
    openLogFolder,
    openFileInViewer,
    openGameBarSettings,
    selectDirectory,
    setAutostart
  } from "$lib/api/system";
  import { themeManager } from "$lib/theme";

  import {
    Camera,
    Gamepad2,
    Keyboard,
    FolderOpen,
    FileText,
    Sparkles,
    Loader2,
    CheckCircle2
  } from "lucide-svelte";

  let config = $state<AppConfig | null>(null);
  let isRecordingKey = $state(false);
  let recentCaptures = $state<CaptureFinishedPayload[]>([]);
  let toastCapture = $state<CaptureFinishedPayload | null>(null);
  let isCapturing = $state(false);
  let statusMessage = $state("准备就绪");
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

        // 注册事件监听
        const unlistenConfig = await onConfigChanged((newCfg) => {
          config = newCfg;
        });
        unlisteners.push(unlistenConfig);

        const unlistenCapture = await onCaptureFinished((payload) => {
          recentCaptures = [payload, ...recentCaptures.slice(0, 19)];
          toastCapture = payload;
          statusMessage = `已截取 ${payload.game_name} (${(payload.file_size / 1024).toFixed(0)} KB)`;
        });
        unlisteners.push(unlistenCapture);

        const unlistenRecorded = await onShortcutRecorded((key) => {
          if (config) {
            config.shortcut = key;
          }
          isRecordingKey = false;
          statusMessage = `已更新快捷键: ${key.type === 'Keyboard' ? key.value : key.value.name}`;
        });
        unlisteners.push(unlistenRecorded);

        const unlistenDevice = await onDeviceStatusChanged((dev) => {
          deviceStatus = { connected: dev.connected, name: dev.deviceName };
        });
        unlisteners.push(unlistenDevice);
      } catch (err) {
        console.error("初始化应用配置失败:", err);
      }
    }

    initialize();

    return () => {
      unlisteners.forEach((u) => u());
    };
  });

  // 配置持久化辅助函数
  async function persistConfig(updated: AppConfig) {
    config = updated;
    try {
      await saveConfig(updated);
    } catch (e) {
      console.error("保存配置失败:", e);
    }
  }

  // 手动截屏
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

  // 快捷键录制流程
  async function handleStartRecording() {
    isRecordingKey = true;
    statusMessage = "请按下键盘或手柄按键...";
    try {
      await startRecordingShortcut();
    } catch (err) {
      console.error("开启录制失败:", err);
      isRecordingKey = false;
    }
  }

  async function handleCancelRecording() {
    isRecordingKey = false;
    statusMessage = "已取消快捷键录制";
    try {
      await cancelRecordingShortcut();
    } catch (err) {
      console.error("取消录制失败:", err);
    }
  }

  // 窗口层键盘录制捕获 (当前台处于设置界面时直取按键)
  function handleWindowKeyDown(e: KeyboardEvent) {
    if (!isRecordingKey) return;
    e.preventDefault();
    e.stopPropagation();

    // 如果按下单独的 Escape 键 (无修饰键)，取消录制
    if (e.key === "Escape" && !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey) {
      handleCancelRecording();
      return;
    }

    // 如果当前按下的只是修饰键本身，不结束录制，动态提示正在组合
    if (["Control", "Shift", "Alt", "Meta"].includes(e.key)) {
      const activeMods: string[] = [];
      if (e.ctrlKey) activeMods.push("Ctrl");
      if (e.altKey) activeMods.push("Alt");
      if (e.shiftKey) activeMods.push("Shift");
      if (e.metaKey) activeMods.push("Win");
      if (activeMods.length > 0) {
        statusMessage = `正在录制组合键: ${activeMods.join(" + ")} + ...`;
      }
      return;
    }

    let primaryKey = "";
    if (e.key.startsWith("F") && !isNaN(Number(e.key.slice(1)))) {
      primaryKey = e.key; // F1 ~ F24
    } else if (e.key === "PrintScreen") {
      primaryKey = "PrintScreen";
    } else if (e.key === " " || e.code === "Space") {
      primaryKey = "Space";
    } else if (e.key === "Enter") {
      primaryKey = "Enter";
    } else if (e.key === "Tab") {
      primaryKey = "Tab";
    } else if (e.key === "Backspace") {
      primaryKey = "Backspace";
    } else if (e.key === "Delete") {
      primaryKey = "Delete";
    } else if (e.key === "Insert") {
      primaryKey = "Insert";
    } else if (e.key === "Home") {
      primaryKey = "Home";
    } else if (e.key === "End") {
      primaryKey = "End";
    } else if (e.key === "PageUp") {
      primaryKey = "PageUp";
    } else if (e.key === "PageDown") {
      primaryKey = "PageDown";
    } else if (e.key === "Escape") {
      primaryKey = "Escape";
    } else if (e.key.length === 1) {
      primaryKey = e.key.toUpperCase();
    } else {
      primaryKey = e.key;
    }

    if (primaryKey) {
      const parts: string[] = [];
      if (e.ctrlKey) parts.push("Ctrl");
      if (e.altKey) parts.push("Alt");
      if (e.shiftKey) parts.push("Shift");
      if (e.metaKey) parts.push("Win");
      parts.push(primaryKey);
      const combo = parts.join("+");

      const newTrigger: TriggerKey = { type: "Keyboard", value: combo };
      handleSetShortcutPreset(newTrigger);
      isRecordingKey = false;
      cancelRecordingShortcut();
      statusMessage = `已成功录制快捷键: ${combo}`;
    }
  }

  async function handleSetShortcutPreset(preset: TriggerKey) {
    if (!config) return;
    try {
      await setShortcut(preset);
      config.shortcut = preset;
      statusMessage = `已成功设置截图按键: ${preset.type === 'Keyboard' ? preset.value : preset.value.name}`;
    } catch (err) {
      console.error("设置快捷键失败:", err);
    }
  }

  // 存储路径选择
  async function handleSelectDirectory() {
    if (!config) return;
    try {
      const newDir = await selectDirectory();
      if (newDir) {
        const updated = { ...config, save_directory: newDir };
        await persistConfig(updated);
        statusMessage = `存储目录已更新为: ${newDir}`;
      }
    } catch (err) {
      console.error("选择路径失败:", err);
    }
  }

  // 主题切换
  async function handleThemeChange(themeId: string) {
    if (!config) return;
    const updated = { ...config, theme: themeId };
    await persistConfig(updated);
  }

  // 开机自启动开关
  async function handleToggleAutostart(enable: boolean) {
    if (!config) return;
    try {
      await setAutostart(enable);
      const updated = { ...config, autostart: enable };
      await persistConfig(updated);
      statusMessage = enable ? "已开启开机自启" : "已关闭开机自启";
    } catch (err) {
      console.error("设置自启失败:", err);
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeyDown} />

<div class="flex flex-col h-screen overflow-hidden bg-[var(--bg-base)] text-[var(--text-primary)]">
  <!-- 自定义现代化标题栏 -->
  <TitleBar currentTheme={config?.theme ?? 'dark'} closeToTray={config?.close_to_tray ?? true} onThemeChange={handleThemeChange} />

  <!-- 主应用体 (带亚克力毛玻璃质感) -->
  <div class="flex-1 flex flex-col min-h-0 overflow-hidden">
    <!-- 顶部快速状态栏 -->
    <div class="acrylic-bar px-6 py-3.5 flex items-center justify-between shrink-0 shadow-sm">
      <div class="flex items-center space-x-3">
        <button
          onclick={handleManualCapture}
          disabled={isCapturing}
          class="btn-primary flex items-center space-x-2 px-4 py-2 rounded-lg text-xs font-semibold cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed"
        >
          {#if isCapturing}
            <Loader2 size={15} class="animate-spin" />
            <span>正在捕获...</span>
          {:else}
            <Camera size={15} />
            <span>立即截屏 (Capture)</span>
          {/if}
        </button>

        <button
          onclick={() => openCaptureFolder()}
          class="flex items-center space-x-1.5 px-3 py-2 rounded-lg text-xs font-medium interactive-chip cursor-pointer"
        >
          <FolderOpen size={14} class="text-sky-500 dark:text-sky-400" />
          <span>打开截图文件夹</span>
        </button>

        <button
          onclick={() => openLogFolder()}
          class="flex items-center space-x-1.5 px-3 py-2 rounded-lg text-xs font-medium interactive-chip cursor-pointer"
          title="在资源管理器中定位运行日志文件 (gameshot.log)"
        >
          <FileText size={14} class="text-amber-500 dark:text-amber-400" />
          <span>查看运行日志</span>
        </button>
      </div>

      <!-- 设备状态指示与运行状态 -->
      <div class="flex items-center space-x-4 text-xs">
        <div class="flex items-center space-x-1.5 text-[var(--text-secondary)]">
          <Gamepad2 size={15} class="text-indigo-500 dark:text-indigo-400" />
          <span class="text-[11px] font-mono">RawInput HID</span>
          <span class="w-2 h-2 rounded-full bg-emerald-500 animate-pulse"></span>
        </div>

        <div class="h-3.5 w-px bg-[var(--border-subtle)]"></div>

        <div class="flex items-center space-x-1.5 text-[11px] text-[var(--text-muted)] font-mono">
          <CheckCircle2 size={13} class="text-emerald-400" />
          <span class="truncate max-w-[240px]">{statusMessage}</span>
        </div>
      </div>
    </div>

    <!-- 核心滚动配置区域 -->
    {#if config}
      <div class="flex-1 overflow-y-auto px-6 py-5 space-y-5">
        <!-- 1. 统一截图快捷键 (Unified Shortcut) -->
        <ShortcutCard
          shortcut={config.shortcut}
          isRecording={isRecordingKey}
          onStartRecording={handleStartRecording}
          onCancelRecording={handleCancelRecording}
          onSetPreset={handleSetShortcutPreset}
        />

        <!-- 2. 存储位置与归档 (Storage & Folders) -->
        <StorageSettings
          saveDirectory={config.save_directory}
          folderOrganization={config.folder_organization}
          recentCapture={recentCaptures.length > 0 ? recentCaptures[0] : null}
          onSelectDirectory={handleSelectDirectory}
          onOpenFolder={() => openCaptureFolder()}
          onOpenFile={(p) => openFileInViewer(p)}
          onChangeOrganization={(org) => {
            if (config) persistConfig({ ...config, folder_organization: org });
          }}
        />

        <!-- 3. 文件名模版自定义 (Filename Templating) -->
        <NamingTemplateSettings
          template={config.filename_template}
          onChangeTemplate={(tmpl) => {
            if (config) persistConfig({ ...config, filename_template: tmpl });
          }}
        />

        <!-- 4. 格式与画质偏好 (Quality & HDR Strategy) -->
        <QualitySettings
          sdrFormat={config.sdr_format}
          hdrFormat={config.hdr_format}
          quality={config.quality}
          hdrStrategy={config.hdr_strategy}
          tonemapAlgorithm={config.tonemap_algorithm}
          onChangeSdrFormat={(fmt) => {
            if (config) persistConfig({ ...config, sdr_format: fmt });
          }}
          onChangeHdrFormat={(fmt) => {
            if (config) persistConfig({ ...config, hdr_format: fmt });
          }}
          onChangeQuality={(q) => {
            if (config) persistConfig({ ...config, quality: q });
          }}
          onChangeHdrStrategy={(strat) => {
            if (config) persistConfig({ ...config, hdr_strategy: strat });
          }}
          onChangeTonemapAlgorithm={(algo) => {
            if (config) persistConfig({ ...config, tonemap_algorithm: algo });
          }}
        />

        <!-- 5. 快门反馈与系统常驻 (Feedback & System) -->
        <FeedbackSettings
          feedbackSound={config.feedback_sound}
          feedbackSoundVolume={config.feedback_sound_volume}
          feedbackOsd={config.feedback_osd}
          feedbackOsdDurationMs={config.feedback_osd_duration_ms}
          closeToTray={config.close_to_tray}
          autostart={config.autostart}
          silentAutostart={config.silent_autostart}
          onToggleSound={(en) => {
            if (config) persistConfig({ ...config, feedback_sound: en });
          }}
          onChangeVolume={(v) => {
            if (config) persistConfig({ ...config, feedback_sound_volume: v });
          }}
          onToggleOsd={(en) => {
            if (config) persistConfig({ ...config, feedback_osd: en });
          }}
          onChangeOsdDuration={(dur) => {
            if (config) persistConfig({ ...config, feedback_osd_duration_ms: dur });
          }}
          onToggleCloseToTray={(en) => {
            if (config) persistConfig({ ...config, close_to_tray: en });
          }}
          onToggleAutostart={handleToggleAutostart}
          onToggleSilentAutostart={(en) => {
            if (config) persistConfig({ ...config, silent_autostart: en });
          }}
          onOpenGameBar={() => openGameBarSettings()}
        />

        <div class="h-6"></div>
      </div>
    {:else}
      <!-- 加载状态 -->
      <div class="flex-1 flex flex-col items-center justify-center space-y-3 text-[var(--text-muted)]">
        <Loader2 size={24} class="animate-spin text-sky-400" />
        <span class="text-xs">正在装载 GameShot 配置与硬件驱动...</span>
      </div>
    {/if}
  </div>

  <!-- 浮动通知卡片 (截图完成时弹出) -->
  {#if toastCapture}
    <CaptureToast
      payload={toastCapture}
      onClose={() => (toastCapture = null)}
    />
  {/if}
</div>
