<script lang="ts">
  import type { FolderOrganization, CaptureFinishedPayload } from "$lib/api/types";
  import {
    Folder,
    FolderOpen,
    FolderGit2,
    Calendar,
    Layers,
    Gamepad,
    ExternalLink
  } from "lucide-svelte";

  let {
    saveDirectory,
    folderOrganization,
    recentCapture,
    onSelectDirectory,
    onOpenFolder,
    onOpenFile,
    onChangeOrganization
  }: {
    saveDirectory: string;
    folderOrganization: FolderOrganization;
    recentCapture?: CaptureFinishedPayload | null;
    onSelectDirectory: () => void;
    onOpenFolder: () => void;
    onOpenFile: (path: string) => void;
    onChangeOrganization: (org: FolderOrganization) => void;
  } = $props();
</script>

<div class="glass-panel p-5 space-y-4">
  <div class="flex items-start justify-between">
    <div>
      <h3 class="font-semibold text-sm text-[var(--text-primary)]">存储位置与归档 (Storage & Folders)</h3>
      <p class="text-xs text-[var(--text-secondary)] mt-0.5">
        自定义截图持久化主目录与多策略智能子文件夹分类。
      </p>
    </div>

    <!-- 显眼的一键打开截图文件夹按钮 -->
    <button
      onclick={onOpenFolder}
      class="flex items-center space-x-1.5 px-3 py-1.5 rounded-md text-xs font-medium bg-sky-500/15 hover:bg-sky-500/25 text-sky-400 border border-sky-500/30 transition-all cursor-pointer shadow-sm hover:shadow"
      title="在 Windows 资源管理器中打开此文件夹"
    >
      <FolderOpen size={14} />
      <span>打开截图文件夹</span>
    </button>
  </div>

  <!-- 路径选择框 -->
  <div class="space-y-1.5">
    <div class="text-[11px] font-medium text-[var(--text-secondary)]">截图保存主目录</div>
    <div class="flex items-center space-x-2">
      <div class="flex-1 flex items-center px-3 py-1.5 rounded-md bg-[var(--input-bg)] border border-[var(--border-subtle)] font-mono text-xs text-[var(--text-primary)] overflow-hidden">
        <Folder size={14} class="text-[var(--text-muted)] mr-2 shrink-0" />
        <span class="truncate select-text">{saveDirectory}</span>
      </div>
      <button
        onclick={onSelectDirectory}
        class="px-3 py-1.5 rounded-md text-xs font-medium bg-white/5 hover:bg-white/10 text-[var(--text-primary)] border border-[var(--border-subtle)] transition-colors shrink-0"
      >
        选择路径
      </button>
    </div>
  </div>

  <!-- 子目录组织策略 -->
  <div class="space-y-1.5">
    <div class="text-[11px] font-medium text-[var(--text-secondary)]">子文件夹智能归档策略</div>
    <div class="grid grid-cols-3 gap-2">
      <button
        onclick={() => onChangeOrganization("Flat")}
        class="flex items-center space-x-2 p-2.5 rounded-lg text-left transition-all border {folderOrganization === 'Flat' ? 'bg-sky-500/10 border-sky-500/40 text-sky-300' : 'bg-white/5 border-[var(--border-subtle)] text-[var(--text-secondary)] hover:bg-white/10'}"
      >
        <Layers size={16} class="shrink-0" />
        <div>
          <div class="text-xs font-medium">平铺存储 (Flat)</div>
          <div class="text-[10px] text-[var(--text-muted)]">全部存储在根目录</div>
        </div>
      </button>

      <button
        onclick={() => onChangeOrganization("Month")}
        class="flex items-center space-x-2 p-2.5 rounded-lg text-left transition-all border {folderOrganization === 'Month' ? 'bg-sky-500/10 border-sky-500/40 text-sky-300' : 'bg-white/5 border-[var(--border-subtle)] text-[var(--text-secondary)] hover:bg-white/10'}"
      >
        <Calendar size={16} class="shrink-0" />
        <div>
          <div class="text-xs font-medium">按月份归档</div>
          <div class="text-[10px] text-[var(--text-muted)]">创建 YYYY-MM 目录</div>
        </div>
      </button>

      <button
        onclick={() => onChangeOrganization("Game")}
        class="flex items-center space-x-2 p-2.5 rounded-lg text-left transition-all border {folderOrganization === 'Game' ? 'bg-sky-500/10 border-sky-500/40 text-sky-300' : 'bg-white/5 border-[var(--border-subtle)] text-[var(--text-secondary)] hover:bg-white/10'}"
      >
        <Gamepad size={16} class="shrink-0" />
        <div>
          <div class="text-xs font-medium">按游戏归档</div>
          <div class="text-[10px] text-[var(--text-muted)]">自动按进程名建文件夹</div>
        </div>
      </button>
    </div>
  </div>

  <!-- 最近一张截图卡片 -->
  {#if recentCapture}
    <div class="pt-2 border-t border-[var(--border-subtle)] flex items-center justify-between">
      <div class="flex items-center space-x-3">
        {#if recentCapture.thumbnail_base64}
          <img
            src={recentCapture.thumbnail_base64}
            alt="Recent screenshot"
            class="w-14 h-9 object-cover rounded border border-white/10 shadow-sm"
          />
        {/if}
        <div class="space-y-0.5">
          <div class="flex items-center space-x-2">
            <span class="text-xs font-medium text-[var(--text-primary)] truncate max-w-[200px]">
              {recentCapture.game_name}
            </span>
            {#if recentCapture.is_hdr}
              <span class="text-[9px] px-1 rounded bg-amber-500/20 text-amber-300 font-mono">HDR</span>
            {/if}
          </div>
          <div class="text-[10px] text-[var(--text-muted)]">
            {recentCapture.capture_time} · {(recentCapture.file_size / 1024).toFixed(0)} KB · {recentCapture.width}×{recentCapture.height}
          </div>
        </div>
      </div>

      <button
        onclick={() => onOpenFile(recentCapture.file_path)}
        class="flex items-center space-x-1 px-2.5 py-1 rounded text-xs text-sky-400 hover:text-sky-300 hover:bg-sky-500/10 transition-colors"
      >
        <span>在看图软件中打开</span>
        <ExternalLink size={12} />
      </button>
    </div>
  {/if}
</div>
