<script lang="ts">
  import type { TriggerKey } from "$lib/api/types";
  import {
    Gamepad2,
    Keyboard,
    Radio,
    Sparkles,
    XCircle,
    CheckCircle2
  } from "lucide-svelte";

  let {
    shortcut,
    isRecording = false,
    onStartRecording,
    onCancelRecording,
    onSetPreset
  }: {
    shortcut: TriggerKey;
    isRecording: boolean;
    onStartRecording: () => void;
    onCancelRecording: () => void;
    onSetPreset: (preset: TriggerKey) => void;
  } = $props();

  function formatTriggerDisplay(key: TriggerKey): { name: string; isGamepad: boolean; detail?: string } {
    if (key.type === "Keyboard") {
      return {
        name: key.value,
        isGamepad: false,
        detail: "全局底层键盘拦截"
      };
    } else {
      let detail = `HID 硬件报文 [Byte #${key.value.byte_offset ?? 0} | Mask 0x${(key.value.bit_mask ?? 0).toString(16).padStart(2, '0').toUpperCase()}]`;
      if (key.value.buttons && key.value.buttons.length > 0) {
        detail = `手柄多按键联动 [${key.value.buttons.join(" + ")}]`;
      } else if (key.value.name === "Xbox Share") {
        detail = "Xbox Series 物理分享键 (HID Byte #12:M08)";
      }
      return {
        name: key.value.name,
        isGamepad: true,
        detail
      };
    }
  }

  let displayInfo = $derived(formatTriggerDisplay(shortcut));
</script>

<div class="glass-panel p-5 relative overflow-hidden transition-all duration-300 {isRecording ? 'ring-2 ring-sky-400/80 shadow-[0_0_24px_rgba(56,189,248,0.25)]' : ''}">
  <div class="flex items-start justify-between">
    <div class="space-y-1">
      <div class="flex items-center space-x-2">
        <h3 class="font-semibold text-sm text-[var(--text-primary)]">统一截图快捷键 (Unified Hotkey)</h3>
        <span class="text-[10px] px-1.5 py-0.5 rounded badge-tag font-mono">多态识别</span>
      </div>
      <p class="text-xs text-[var(--text-secondary)]">
        支持手柄按键联动（如 LB + RB、LT + RT）、物理 Xbox Share 键与任意键盘全局组合键。
      </p>
    </div>

    <!-- 录制/取消主交互按钮 -->
    {#if isRecording}
      <button
        onclick={onCancelRecording}
        class="flex items-center space-x-1 px-3 py-1.5 rounded-md text-xs font-medium bg-red-500/20 text-red-400 border border-red-500/30 hover:bg-red-500/30 transition-all cursor-pointer"
      >
        <XCircle size={14} />
        <span>取消录制</span>
      </button>
    {:else}
      <button
        onclick={onStartRecording}
        class="btn-primary flex items-center space-x-1.5 px-3.5 py-1.5 rounded-md text-xs font-medium cursor-pointer"
      >
        <Radio size={14} class="animate-pulse" />
        <span>录制新快捷键</span>
      </button>
    {/if}
  </div>

  <!-- 按键显示状态卡片 -->
  <div class="mt-4 p-4 rounded-lg bg-[var(--input-bg)] border border-[var(--border-subtle)] flex items-center justify-between">
    {#if isRecording}
      <div class="flex items-center space-x-3 w-full animate-pulse text-sky-400">
        <div class="p-2 rounded-md bg-sky-500/20 border border-sky-500/40">
          <Radio size={20} class="animate-spin" />
        </div>
        <div>
          <div class="font-medium text-sm">正在等待信号...</div>
          <div class="text-xs text-sky-300/80 mt-0.5">请按下手柄按键/联动组合（如 LB+RB、Share）或键盘按键（如 F12、Ctrl+Shift+S）</div>
        </div>
      </div>
    {:else}
      <div class="flex items-center space-x-3">
        <div class="p-2 rounded-md {displayInfo.isGamepad ? 'bg-indigo-500/20 text-indigo-400 border border-indigo-500/30' : 'bg-emerald-500/20 text-emerald-400 border border-emerald-500/30'}">
          {#if displayInfo.isGamepad}
            <Gamepad2 size={20} />
          {:else}
            <Keyboard size={20} />
          {/if}
        </div>
        <div>
          <div class="flex items-center space-x-2">
            <span class="font-bold text-base text-[var(--text-primary)]">{displayInfo.name}</span>
            <span class="text-[10px] px-1.5 py-0.2 rounded font-medium {displayInfo.isGamepad ? 'bg-indigo-500/20 text-indigo-300' : 'bg-emerald-500/20 text-emerald-300'}">
              {displayInfo.isGamepad ? '手柄按键/联动' : '键盘热键'}
            </span>
          </div>
          <div class="text-[11px] text-[var(--text-muted)] font-mono mt-0.5">{displayInfo.detail}</div>
        </div>
      </div>

      <div class="flex items-center space-x-1.5 text-xs">
        <span class="text-[10px] text-[var(--text-muted)] mr-1">快捷预设:</span>
        <button
          onclick={() => onSetPreset({ type: 'Gamepad', value: { name: 'LB + RB', byte_offset: 0, bit_mask: 0, buttons: ['LB', 'RB'] } })}
          class="px-2 py-1 rounded bg-white/5 hover:bg-white/10 text-[var(--text-secondary)] hover:text-[var(--text-primary)] border border-[var(--border-subtle)] transition-colors text-[11px] cursor-pointer"
          title="手柄双肩键同时按压联动截屏"
        >
          LB + RB
        </button>
        <button
          onclick={() => onSetPreset({ type: 'Gamepad', value: { name: 'Xbox Share', byte_offset: 12, bit_mask: 0x08, buttons: [] } })}
          class="px-2 py-1 rounded bg-white/5 hover:bg-white/10 text-[var(--text-secondary)] hover:text-[var(--text-primary)] border border-[var(--border-subtle)] transition-colors text-[11px] cursor-pointer"
        >
          Xbox Share
        </button>
        <button
          onclick={() => onSetPreset({ type: 'Keyboard', value: 'F12' })}
          class="px-2 py-1 rounded bg-white/5 hover:bg-white/10 text-[var(--text-secondary)] hover:text-[var(--text-primary)] border border-[var(--border-subtle)] transition-colors text-[11px] cursor-pointer"
        >
          F12
        </button>
        <button
          onclick={() => onSetPreset({ type: 'Keyboard', value: 'PrintScreen' })}
          class="px-2 py-1 rounded bg-white/5 hover:bg-white/10 text-[var(--text-secondary)] hover:text-[var(--text-primary)] border border-[var(--border-subtle)] transition-colors text-[11px] cursor-pointer"
        >
          PrintScreen
        </button>
      </div>
    {/if}
  </div>
</div>
