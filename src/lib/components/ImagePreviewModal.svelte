<script lang="ts">
  import type { CaptureFinishedPayload } from "$lib/api/types";
  import { openFileInViewer } from "$lib/api/system";
  import { X, ExternalLink, Copy, Check, Calendar, Monitor, HardDrive, Gamepad2 } from "lucide-svelte";

  let {
    capture,
    onClose
  }: {
    capture: CaptureFinishedPayload | null;
    onClose: () => void;
  } = $props();

  let copied = $state(false);

  async function copyPath() {
    if (!capture) return;
    try {
      await navigator.clipboard.writeText(capture.file_path);
      copied = true;
      setTimeout(() => {
        copied = false;
      }, 2000);
    } catch (e) {
      console.error("复制路径失败:", e);
    }
  }
</script>

{#if capture}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-md animate-fade-in">
    <div class="w-full max-w-4xl max-h-[90vh] flex flex-col rounded-2xl bg-[var(--bg-card)] border border-[var(--border-active)] shadow-2xl overflow-hidden">
      <!-- 顶部标题栏 -->
      <div class="flex items-center justify-between px-5 py-3.5 border-b border-[var(--border-subtle)] bg-[var(--bg-subtle)]">
        <div class="flex items-center space-x-2">
          <Gamepad2 size={16} class="text-sky-400" />
          <span class="font-semibold text-sm text-[var(--text-primary)]">{capture.game_name}</span>
          <span class="text-xs text-[var(--text-muted)] font-mono">({capture.width} × {capture.height})</span>
        </div>
        <button
          onclick={onClose}
          class="p-1 rounded-lg text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)] transition-colors cursor-pointer"
        >
          <X size={18} />
        </button>
      </div>

      <!-- 图片预览主体 -->
      <div class="flex-1 min-h-[300px] max-h-[60vh] flex items-center justify-center p-4 bg-black/40 overflow-hidden">
        {#if capture.thumbnail_base64}
          <img
            src={capture.thumbnail_base64}
            alt={capture.game_name}
            class="max-w-full max-h-full object-contain rounded-lg shadow-lg border border-white/5"
          />
        {:else}
          <div class="text-xs text-[var(--text-muted)]">暂无画面预览数据</div>
        {/if}
      </div>

      <!-- 底部元数据与操作工具栏 -->
      <div class="px-5 py-3.5 bg-[var(--bg-subtle)] border-t border-[var(--border-subtle)] flex items-center justify-between text-xs">
        <div class="flex items-center space-x-4 text-[var(--text-secondary)]">
          <div class="flex items-center space-x-1.5 font-mono">
            <Calendar size={13} class="text-[var(--text-muted)]" />
            <span>{capture.capture_time}</span>
          </div>

          <div class="flex items-center space-x-1.5 font-mono">
            <HardDrive size={13} class="text-[var(--text-muted)]" />
            <span>{(capture.file_size / 1024).toFixed(0)} KB</span>
          </div>

          <div class="flex items-center space-x-1.5 font-mono">
            <Monitor size={13} class="text-[var(--text-muted)]" />
            <span>{capture.is_hdr ? 'HDR 模式' : 'SDR 无损'}</span>
          </div>
        </div>

        <div class="flex items-center space-x-2">
          <button
            onclick={copyPath}
            class="flex items-center space-x-1.5 px-3 py-1.5 rounded-lg text-xs font-medium border border-[var(--border-subtle)] hover:bg-[var(--bg-hover)] transition-all cursor-pointer"
          >
            {#if copied}
              <Check size={13} class="text-emerald-400" />
              <span class="text-emerald-400">已复制路径</span>
            {:else}
              <Copy size={13} />
              <span>复制路径</span>
            {/if}
          </button>

          <button
            onclick={() => openFileInViewer(capture.file_path)}
            class="flex items-center space-x-1.5 px-3.5 py-1.5 rounded-lg text-xs font-semibold text-white bg-sky-600 hover:bg-sky-500 shadow-md shadow-sky-600/30 transition-all cursor-pointer"
          >
            <ExternalLink size={13} />
            <span>在系统看图器中打开</span>
          </button>
        </div>
      </div>
    </div>
  </div>
{/if}
