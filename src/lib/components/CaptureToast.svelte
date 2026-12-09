<script lang="ts">
  import type { CaptureFinishedPayload } from "$lib/api/types";
  import { openFileInViewer, openCaptureFolder } from "$lib/api/system";
  import { CheckCircle, ExternalLink, FolderOpen, X } from "lucide-svelte";

  let {
    payload,
    onClose
  }: {
    payload: CaptureFinishedPayload;
    onClose: () => void;
  } = $props();

  let isHovered = $state(false);

  $effect(() => {
    // 悬停时暂停自动关闭计时，离开后重新计时 4.5 秒自动收起
    const _id = payload.id;
    if (isHovered) return;
    const timer = setTimeout(() => {
      onClose();
    }, 4500);
    return () => clearTimeout(timer);
  });
</script>

<div
  role="status"
  onmouseenter={() => (isHovered = true)}
  onmouseleave={() => (isHovered = false)}
  class="fixed bottom-4 right-4 max-w-sm w-full glass-panel p-3.5 shadow-2xl z-50 border border-sky-500/40 animate-toast-in"
>
  <div class="flex items-start space-x-3">
    {#if payload.thumbnail_base64}
      <button
        type="button"
        onclick={() => openFileInViewer(payload.file_path)}
        class="shrink-0 p-0 border-0 bg-transparent cursor-pointer rounded-md focus:outline-none focus:ring-2 focus:ring-sky-400"
        title="点击在看图软件中打开"
      >
        <img
          src={payload.thumbnail_base64}
          alt="Thumbnail"
          class="w-20 h-14 object-cover rounded-md border border-white/20 shadow-md hover:opacity-90 transition-opacity"
        />
      </button>
    {/if}

    <div class="flex-1 min-w-0 space-y-1">
      <div class="flex items-center justify-between">
        <div class="flex items-center space-x-1.5 truncate">
          <CheckCircle size={14} class="text-emerald-400 shrink-0" />
          <span class="text-xs font-semibold text-[var(--text-primary)] truncate select-text">
            {payload.game_name}
          </span>
        </div>
        <button
          onclick={onClose}
          class="text-[var(--text-muted)] hover:text-[var(--text-primary)] p-0.5 rounded transition-colors cursor-pointer"
        >
          <X size={13} />
        </button>
      </div>

      <div class="flex items-center space-x-2 text-[10px] text-[var(--text-muted)] select-text">
        <span>{payload.width}×{payload.height}</span>
        <span>·</span>
        <span>{(payload.file_size / 1024).toFixed(0)} KB</span>
        {#if payload.is_hdr}
          <span class="px-1.5 py-0.2 rounded tag-amber font-mono font-semibold">HDR</span>
        {/if}
      </div>

      <div class="flex items-center space-x-2 pt-1">
        <button
          onclick={() => openFileInViewer(payload.file_path)}
          class="flex items-center space-x-1 px-2.5 py-0.5 rounded text-[11px] font-medium tag-sky cursor-pointer"
        >
          <ExternalLink size={11} />
          <span>打开预览</span>
        </button>
        <button
          onclick={() => openCaptureFolder()}
          class="flex items-center space-x-1 px-2.5 py-0.5 rounded text-[11px] font-medium interactive-chip cursor-pointer"
        >
          <FolderOpen size={11} />
          <span>所在文件夹</span>
        </button>
      </div>
    </div>
  </div>
</div>
