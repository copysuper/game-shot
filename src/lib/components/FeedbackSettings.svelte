<script lang="ts">
  import type { TriggerKey } from "$lib/api/types";
  import { openGameBarSettings } from "$lib/api/system";
  import {
    Volume2,
    Eye,
    Minimize2,
    ShieldAlert,
    ShieldCheck,
    RotateCcw,
    Sliders,
    FileCode,
    ExternalLink,
    Info
  } from "lucide-svelte";

  let {
    feedbackSound,
    feedbackSoundVolume,
    feedbackOsd,
    feedbackOsdDurationMs,
    closeToTray,
    autostart,
    silentAutostart,
    autostartError = null,
    shortcut,
    gameDvrEnabled = true,
    gameDvrChangedNotice = null,
    onToggleSound,
    onChangeVolume,
    onToggleOsd,
    onChangeOsdDuration,
    onToggleCloseToTray,
    onToggleAutostart,
    onToggleSilentAutostart,
    onToggleGameDvr
  }: {
    feedbackSound: boolean;
    feedbackSoundVolume: number;
    feedbackOsd: boolean;
    feedbackOsdDurationMs: number;
    closeToTray: boolean;
    autostart: boolean;
    silentAutostart: boolean;
    autostartError?: string | null;
    shortcut: TriggerKey;
    gameDvrEnabled?: boolean;
    gameDvrChangedNotice?: string | null;
    onToggleSound: (enabled: boolean) => void;
    onChangeVolume: (vol: number) => void;
    onToggleOsd: (enabled: boolean) => void;
    onChangeOsdDuration: (ms: number) => void;
    onToggleCloseToTray: (enabled: boolean) => void;
    onToggleAutostart: (enabled: boolean) => Promise<boolean> | boolean | void;
    onToggleSilentAutostart: (enabled: boolean) => Promise<boolean> | boolean | void;
    onToggleGameDvr: (enabled: boolean) => void;
  } = $props();

  async function handleAutostartChange(e: Event) {
    const input = e.target as HTMLInputElement;
    const ok = await onToggleAutostart(input.checked);
    if (ok === false) {
      input.checked = autostart;
    }
  }

  async function handleSilentAutostartChange(e: Event) {
    const input = e.target as HTMLInputElement;
    const ok = await onToggleSilentAutostart(input.checked);
    if (ok === false) {
      input.checked = silentAutostart;
    }
  }

  const isUsingXboxShare = $derived(
    shortcut.type === "Gamepad" &&
      shortcut.value.byte_offset === 12 &&
      shortcut.value.bit_mask === 0x08
  );
</script>

<div class="glass-panel p-5 space-y-4">
  <div>
    <h3 class="font-semibold text-sm text-[var(--text-primary)]">反馈与系统常驻 (Feedback & System)</h3>
    <p class="text-xs text-[var(--text-secondary)] mt-0.5">
      定制零焦点快门声音、微光闪烁反馈及托盘常驻行为。
    </p>
  </div>

  <div class="grid grid-cols-2 gap-4">
    <!-- 快门音效 -->
    <div class="p-3 rounded-lg bg-[var(--input-bg)] border border-[var(--border-subtle)] space-y-2">
      <div class="flex items-center justify-between">
        <div class="flex items-center space-x-2 text-xs font-medium text-[var(--text-primary)]">
          <Volume2 size={15} class="text-sky-400" />
          <span>快门声效反馈</span>
        </div>
        <input
          type="checkbox"
          checked={feedbackSound}
          onchange={(e) => onToggleSound((e.target as HTMLInputElement).checked)}
          class="accent-sky-500 w-4 h-4 cursor-pointer"
        />
      </div>
      {#if feedbackSound}
        <div class="pt-1 space-y-1">
          <div class="flex justify-between text-[11px] text-[var(--text-secondary)]">
            <span>音量</span>
            <span class="font-mono">{feedbackSoundVolume}%</span>
          </div>
          <input
            type="range"
            min="0"
            max="100"
            value={feedbackSoundVolume}
            oninput={(e) => onChangeVolume(Number((e.target as HTMLInputElement).value))}
            class="w-full accent-sky-500 h-1 bg-[var(--bg-interactive)] rounded cursor-pointer"
          />
        </div>
      {/if}
    </div>

    <!-- 微光 OSD 闪烁 -->
    <div class="p-3 rounded-lg bg-[var(--input-bg)] border border-[var(--border-subtle)] space-y-2">
      <div class="flex items-center justify-between">
        <div class="flex items-center space-x-2 text-xs font-medium text-[var(--text-primary)]">
          <Eye size={15} class="text-emerald-400" />
          <span>零激活全屏微光闪烁</span>
        </div>
        <input
          type="checkbox"
          checked={feedbackOsd}
          onchange={(e) => onToggleOsd((e.target as HTMLInputElement).checked)}
          class="accent-emerald-500 w-4 h-4 cursor-pointer"
        />
      </div>
      {#if feedbackOsd}
        <div class="pt-1 flex items-center justify-between text-[11px]">
          <span class="text-[var(--text-secondary)]">闪烁持续</span>
          <div class="flex space-x-1 font-mono">
            {#each [40, 80, 120] as dur}
              <button
                onclick={() => onChangeOsdDuration(dur)}
                class="px-1.5 py-0.5 rounded text-[10px] cursor-pointer transition-colors {feedbackOsdDurationMs === dur ? 'tag-emerald font-semibold' : 'interactive-chip'}"
              >
                {dur}ms
              </button>
            {/each}
          </div>
        </div>
      {/if}
    </div>
  </div>

  <!-- 窗口关闭行为选项 -->
  <div class="p-3 rounded-lg bg-[var(--input-bg)] border border-[var(--border-subtle)] space-y-2.5">
    <div class="space-y-0.5">
      <div class="flex items-center space-x-1.5 text-xs font-medium text-[var(--text-primary)]">
        <Minimize2 size={14} class="text-sky-500 dark:text-sky-400" />
        <span>点击窗口右上角关闭 (×) 时的操作</span>
      </div>
      <p class="text-[11px] text-[var(--text-secondary)]">
        设置点击主界面右上角 × 关闭按钮时，是隐藏托盘常驻后台还是彻底退出软件。
      </p>
    </div>

    <div class="grid grid-cols-2 gap-2.5 pt-0.5">
      <button
        type="button"
        onclick={() => onToggleCloseToTray(true)}
        class="flex items-center justify-between p-2.5 rounded-lg border text-left transition-all cursor-pointer {closeToTray ? 'bg-sky-500/15 border-sky-500/50 text-[var(--text-primary)] font-medium shadow-sm' : 'interactive-chip'}"
      >
        <div class="space-y-0.5">
          <div class="text-xs font-semibold">最小化到系统托盘</div>
          <div class="text-[10px] text-[var(--text-muted)]">隐藏主窗口并在后台运行，快捷键持续生效</div>
        </div>
        {#if closeToTray}
          <span class="w-2.5 h-2.5 rounded-full bg-sky-500 dark:bg-sky-400 shrink-0 ml-2"></span>
        {/if}
      </button>

      <button
        type="button"
        onclick={() => onToggleCloseToTray(false)}
        class="flex items-center justify-between p-2.5 rounded-lg border text-left transition-all cursor-pointer {!closeToTray ? 'bg-red-500/15 border-red-500/50 text-[var(--text-primary)] font-medium shadow-sm' : 'interactive-chip'}"
      >
        <div class="space-y-0.5">
          <div class="text-xs font-semibold">直接退出软件</div>
          <div class="text-[10px] text-[var(--text-muted)]">彻底终止应用程序进程并释放系统资源</div>
        </div>
        {#if !closeToTray}
          <span class="w-2.5 h-2.5 rounded-full bg-red-500 dark:bg-red-400 shrink-0 ml-2"></span>
        {/if}
      </button>
    </div>
  </div>

  <!-- 开机自启设置 -->
  <div class="space-y-2 pt-1 border-t border-[var(--border-subtle)]">
    <div class="grid grid-cols-2 gap-2">
      <label class="flex items-center space-x-2.5 p-2.5 rounded-lg interactive-chip cursor-pointer">
        <input
          type="checkbox"
          checked={autostart}
          onchange={handleAutostartChange}
          class="accent-sky-500 w-3.5 h-3.5"
        />
        <div>
          <div class="text-xs text-[var(--text-primary)] font-medium">开机自动启动</div>
          <div class="text-[10px] text-[var(--text-muted)]">登录 Windows 时自动运行 GameShot</div>
        </div>
      </label>

      <label class="flex items-center space-x-2.5 p-2.5 rounded-lg interactive-chip cursor-pointer {autostart ? '' : 'opacity-40 pointer-events-none'}">
        <input
          type="checkbox"
          checked={silentAutostart}
          onchange={handleSilentAutostartChange}
          class="accent-sky-500 w-3.5 h-3.5"
        />
        <div>
          <div class="text-xs text-[var(--text-primary)] font-medium">自启时静默常驻</div>
          <div class="text-[10px] text-[var(--text-muted)]">开机自启时不弹窗，直接托盘待命</div>
        </div>
      </label>
    </div>

    {#if autostartError}
      <div class="p-2.5 rounded-md bg-[var(--tag-amber-bg)] border border-[var(--tag-amber-border)] text-[11px] text-[var(--text-primary)] flex items-start space-x-2">
        <ShieldAlert size={14} class="shrink-0 mt-0.5 text-amber-500 dark:text-amber-400" />
        <span class="select-text">{autostartError}</span>
      </div>
    {/if}
  </div>

  <!-- Windows Game Bar 共存与可选 HKCU 优化卡片 -->
  <div
    class="p-3.5 rounded-lg border transition-all space-y-3 {isUsingXboxShare && gameDvrEnabled
      ? 'bg-[var(--tag-amber-bg)] border-[var(--tag-amber-border)]'
      : !gameDvrEnabled
        ? 'bg-[var(--tag-emerald-bg)] border-[var(--tag-emerald-border)]'
        : 'bg-[var(--bg-subtle)] border-[var(--border-subtle)]'}"
  >
    <div class="flex items-start justify-between gap-2">
      <div class="flex items-center space-x-2">
        {#if isUsingXboxShare && gameDvrEnabled}
          <ShieldAlert size={17} class="text-amber-500 dark:text-amber-400 shrink-0" />
        {:else if !gameDvrEnabled}
          <ShieldCheck size={17} class="text-emerald-500 dark:text-emerald-400 shrink-0" />
        {:else}
          <Info size={17} class="text-sky-400 shrink-0" />
        {/if}
        <div>
          <div class="text-xs font-semibold text-[var(--text-primary)]">
            Windows Game Bar 截图冲突管理
            {#if !isUsingXboxShare}
              <span class="text-[10px] font-normal text-[var(--text-muted)]">(当前未使用 Xbox Share 键，可按需配置)</span>
            {/if}
          </div>
          <div class="text-[10px] text-[var(--text-muted)]">系统设置引导 & 当前用户 (HKCU) 级 GameDVR 开关</div>
        </div>
      </div>

      {#if gameDvrEnabled}
        <span class="inline-flex items-center px-2 py-0.5 rounded text-[10px] font-semibold bg-amber-500/20 text-amber-500 dark:text-amber-300 border border-amber-500/30 shrink-0">
          系统 GameDVR 已启用
        </span>
      {:else}
        <span class="inline-flex items-center px-2 py-0.5 rounded text-[10px] font-semibold bg-emerald-500/20 text-emerald-600 dark:text-emerald-300 border border-emerald-500/30 shrink-0">
          已禁用系统重复截图
        </span>
      {/if}
    </div>

    <div class="text-[11px] leading-relaxed text-[var(--text-secondary)] space-y-1.5">
      <p>
        Windows 11 会把 Xbox 手柄物理 Share 键硬绑定给 Game Bar 截图，且系统设置界面已移除总开关。您可以先在系统设置关闭后台捕获，或手动授权修改以下两个仅针对<strong>当前用户 (HKCU)</strong> 的键值：
      </p>
      <div class="p-2 rounded bg-[var(--code-bg)] border border-[var(--border-subtle)] text-[10px] font-mono text-[var(--text-muted)] space-y-0.5 select-text">
        <div class="flex items-center space-x-1.5 truncate">
          <FileCode size={12} class="shrink-0 text-sky-400" />
          <span class="truncate">HKCU\Software\Microsoft\Windows\CurrentVersion\GameDVR\AppCaptureEnabled = {gameDvrEnabled ? "1" : "0"}</span>
        </div>
        <div class="pl-4 truncate">
          HKCU\System\GameConfigStore\GameDVR_Enabled = {gameDvrEnabled ? "1" : "0"}
        </div>
      </div>
    </div>

    {#if gameDvrChangedNotice}
      <div class="p-2.5 rounded-md tag-sky text-[11px] flex items-start space-x-2">
        <Info size={14} class="shrink-0 mt-0.5" />
        <span class="select-text">{gameDvrChangedNotice}</span>
      </div>
    {/if}

    <div class="flex items-center justify-end space-x-2 pt-1">
      <button
        type="button"
        onclick={() => openGameBarSettings()}
        class="interactive-chip flex items-center space-x-1.5 px-3 py-1.5 rounded-md text-xs font-medium cursor-pointer"
      >
        <ExternalLink size={13} />
        <span>打开 Windows 捕获设置</span>
      </button>

      {#if gameDvrEnabled}
        <button
          type="button"
          onclick={() => onToggleGameDvr(false)}
          class="btn-primary flex items-center space-x-1.5 px-3.5 py-1.5 rounded-md text-xs font-semibold cursor-pointer shadow-sm"
        >
          <Sliders size={13} />
          <span>禁用 Game Bar 截图 (HKCU)</span>
        </button>
      {:else}
        <button
          type="button"
          onclick={() => onToggleGameDvr(true)}
          class="interactive-chip flex items-center space-x-1.5 px-3 py-1.5 rounded-md text-xs font-medium cursor-pointer"
        >
          <RotateCcw size={13} />
          <span>恢复系统默认 (设为 1)</span>
        </button>
      {/if}
    </div>
  </div>
</div>
