<script lang="ts">
  import type { AppConfig, CaptureFinishedPayload, TriggerKey } from "$lib/api/types";
  import ShortcutCard from "$lib/components/ShortcutCard.svelte";
  import { openCaptureFolder, openLogFolder, openFileInViewer } from "$lib/api/system";
  import {
    Camera,
    FolderOpen,
    FileText,
    Gamepad2,
    CheckCircle2,
    Loader2,
    Images,
    Maximize2,
    Calendar,
    HardDrive
  } from "lucide-svelte";

  let {
    config,
    recentCaptures,
    isCapturing,
    isRecordingKey,
    deviceStatus,
    statusMessage,
    onManualCapture,
    onStartRecording,
    onCancelRecording,
    onSetShortcutPreset,
    onSelectCaptureForPreview
  }: {
    config: AppConfig;
    recentCaptures: CaptureFinishedPayload[];
    isCapturing: boolean;
    isRecordingKey: boolean;
    deviceStatus: { connected: boolean; name: string };
    statusMessage: string;
    onManualCapture: () => void;
    onStartRecording: () => void;
    onCancelRecording: () => void;
    onSetShortcutPreset: (key: TriggerKey) => void;
    onSelectCaptureForPreview: (capture: CaptureFinishedPayload) => void;
  } = $props();
</script>

<div class="space-y-5 animate-fade-in">
  <!-- 核心操作与状态顶栏 -->
  <div class="glass-panel p-5 flex items-center justify-between">
    <div class="space-y-1">
      <div class="flex items-center space-x-2">
        <h2 class="font-bold text-base text-[var(--text-primary)]">GameShot 截屏主控台</h2>
        <span class="px-2 py-0.5 rounded-full text-[10px] font-mono font-medium bg-emerald-500/15 text-emerald-400 border border-emerald-500/30">
          ● 运行监听中
        </span>
      </div>
      <p class="text-xs text-[var(--text-secondary)]">
        支持 Xbox Share 键物理嗅探与全局无冲突热键，底层 DXGI 显存直取耗时 &lt;0.4ms。
      </p>
    </div>

    <!-- 快捷操作按钮组 -->
    <div class="flex items-center space-x-2.5">
      <button
        onclick={onManualCapture}
        disabled={isCapturing}
        class="btn-primary flex items-center space-x-2 px-4 py-2.5 rounded-xl text-xs font-semibold cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed shadow-lg shadow-sky-500/20"
      >
        {#if isCapturing}
          <Loader2 size={16} class="animate-spin" />
          <span>正在捕获...</span>
        {:else}
          <Camera size={16} />
          <span>立即截屏 (Capture)</span>
        {/if}
      </button>

      <button
        onclick={() => openCaptureFolder()}
        class="flex items-center space-x-1.5 px-3 py-2.5 rounded-xl text-xs font-medium interactive-chip cursor-pointer"
        title="在 Windows 资源管理器中打开截图主目录"
      >
        <FolderOpen size={15} class="text-sky-400" />
        <span>截图文件夹</span>
      </button>

      <button
        onclick={() => openLogFolder()}
        class="flex items-center space-x-1.5 px-3 py-2.5 rounded-xl text-xs font-medium interactive-chip cursor-pointer"
        title="在资源管理器中定位运行日志文件"
      >
        <FileText size={15} class="text-amber-400" />
        <span>运行日志</span>
      </button>
    </div>
  </div>

  <!-- 1. 快捷键配置卡片 -->
  <ShortcutCard
    shortcut={config.shortcut}
    isRecording={isRecordingKey}
    onStartRecording={onStartRecording}
    onCancelRecording={onCancelRecording}
    onSetPreset={onSetShortcutPreset}
  />

  <!-- 2. 最近截图快照预览 (最近 4 张) -->
  <div class="glass-panel p-5 space-y-3.5">
    <div class="flex items-center justify-between">
      <div class="flex items-center space-x-2">
        <Images size={16} class="text-sky-400" />
        <h3 class="font-semibold text-sm text-[var(--text-primary)]">最近截图快照 (Recent Captures)</h3>
      </div>
      <span class="text-xs text-[var(--text-muted)] font-mono">
        共 {recentCaptures.length} 张快照
      </span>
    </div>

    {#if recentCaptures.length > 0}
      <div class="grid grid-cols-4 gap-3.5">
        {#each recentCaptures.slice(0, 4) as capture}
          <div
            role="button"
            tabindex="0"
            class="group relative rounded-xl overflow-hidden border border-[var(--border-subtle)] bg-[var(--bg-subtle)] hover:border-sky-500/50 transition-all cursor-pointer shadow-sm hover:shadow-md"
            onclick={() => onSelectCaptureForPreview(capture)}
            onkeydown={(e) => {
              if (e.key === 'Enter' || e.key === ' ') {
                e.preventDefault();
                onSelectCaptureForPreview(capture);
              }
            }}
          >
            <!-- 缩略图主体 -->
            <div class="aspect-video bg-black/40 overflow-hidden flex items-center justify-center relative">
              {#if capture.thumbnail_base64}
                <img
                  src={capture.thumbnail_base64}
                  alt={capture.game_name}
                  class="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
                />
              {:else}
                <Camera size={24} class="text-[var(--text-muted)]" />
              {/if}

              <!-- 悬停微浮层 -->
              <div class="absolute inset-0 bg-black/40 opacity-0 group-hover:opacity-100 transition-opacity flex items-center justify-center space-x-2">
                <span class="p-1.5 rounded-full bg-white/20 text-white backdrop-blur-sm">
                  <Maximize2 size={14} />
                </span>
              </div>
            </div>

            <!-- 卡片信息栏 -->
            <div class="p-2.5 space-y-1 bg-[var(--bg-card)]">
              <div class="flex items-center justify-between text-xs">
                <span class="font-semibold text-[var(--text-primary)] truncate max-w-[120px]">
                  {capture.game_name}
                </span>
                <span class="text-[10px] text-[var(--text-muted)] font-mono">
                  {(capture.file_size / 1024).toFixed(0)} KB
                </span>
              </div>
              <div class="flex items-center justify-between text-[10px] text-[var(--text-muted)] font-mono">
                <span>{capture.capture_time.split(" ")[1] ?? capture.capture_time}</span>
                <span>{capture.width}×{capture.height}</span>
              </div>
            </div>
          </div>
        {/each}
      </div>
    {:else}
      <div class="p-8 rounded-xl border border-dashed border-[var(--border-subtle)] text-center space-y-2">
        <Camera size={28} class="mx-auto text-[var(--text-muted)] opacity-60" />
        <div class="text-xs text-[var(--text-secondary)] font-medium">暂无最近截图记录</div>
        <div class="text-[11px] text-[var(--text-muted)]">
          按下手柄 Share 键或键盘截图快捷键，即刻在此显示高保真截图预览。
        </div>
      </div>
    {/if}
  </div>

  <!-- 3. 硬件设备与底层监听状态指示条 -->
  <div class="glass-panel p-4 flex items-center justify-between text-xs">
    <div class="flex items-center space-x-3">
      <div class="flex items-center space-x-1.5 text-[var(--text-secondary)]">
        <Gamepad2 size={16} class="text-indigo-400" />
        <span class="font-medium">输入设备:</span>
        <span class="font-mono text-[var(--text-primary)]">{deviceStatus.name}</span>
      </div>

      <div class="h-3 w-px bg-[var(--border-subtle)]"></div>

      <div class="flex items-center space-x-1.5 text-[var(--text-secondary)]">
        <HardDrive size={15} class="text-sky-400" />
        <span class="font-medium">存储模式:</span>
        <span class="font-mono text-[var(--text-primary)]">
          {config.folder_organization === 'Flat' ? '平铺存储' : config.folder_organization === 'Month' ? '按月份归档' : '按游戏归档'}
        </span>
      </div>
    </div>

    <div class="flex items-center space-x-1.5 text-[11px] text-[var(--text-muted)] font-mono">
      <CheckCircle2 size={13} class="text-emerald-400" />
      <span>{statusMessage}</span>
    </div>
  </div>
</div>
