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

  function openImage() {
    openFileInViewer(payload.file_path);
  }

  function openFolder() {
    openCaptureFolder();
  }
</script>

<div
  class="fixed bottom-4 right-4 max-w-sm w-full glass-panel p-3.5 shadow-2xl z-50 border border-sky-500/40 animate-in fade-in slide-in-from-bottom-3 duration-300"
>
  <div class="flex items-start space-x-3">
    <!-- 缩略图 -->
    {#if payload.thumbnail_base64}
      <button
        type="button"
        onclick={openImage}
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
          <span class="text-xs font-semibold text-[var(--text-primary)] truncate">
            {payload.game_name}
          </span>
        </div>
        <button
          onclick={onClose}
          class="text-[var(--text-muted)] hover:text-[var(--text-primary)] p-0.5 rounded transition-colors"
        >
          <X size={13} />
        </button>
      </div>

      <div class="flex items-center space-x-2 text-[10px] text-[var(--text-muted)]">
        <span>{payload.width}×{payload.height}</span>
        <span>·</span>
        <span>{(payload.file_size / 1024).toFixed(0)} KB</span>
        {#if payload.is_hdr}
          <span class="px-1 rounded bg-amber-500/20 text-amber-300 font-mono">HDR</span>
        {/if}
      </div>

      <div class="flex items-center space-x-2 pt-1">
        <button
          onclick={openImage}
          class="flex items-center space-x-1 px-2 py-0.5 rounded text-[11px] font-medium bg-sky-500/20 hover:bg-sky-500/30 text-sky-300 border border-sky-500/40 transition-colors"
        >
          <ExternalLink size={11} />
          <span>打开预览</span>
        </button>
        <button
          onclick={openFolder}
          class="flex items-center space-x-1 px-2 py-0.5 rounded text-[11px] font-medium bg-white/5 hover:bg-white/10 text-[var(--text-secondary)] border border-[var(--border-subtle)] transition-colors"
        >
          <FolderOpen size={11} />
          <span>所在文件夹</span>
        </button>
      </div>
    </div>
  </div>
</div>
