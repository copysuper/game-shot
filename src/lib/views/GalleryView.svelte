<script lang="ts">
  import type { CaptureFinishedPayload } from "$lib/api/types";
  import { openCaptureFolder, openFileInViewer } from "$lib/api/system";
  import {
    Images,
    FolderOpen,
    Search,
    Filter,
    Maximize2,
    ExternalLink,
    Copy,
    Check,
    Calendar,
    HardDrive,
    Sparkles
  } from "lucide-svelte";

  let {
    captures,
    onSelectCaptureForPreview
  }: {
    captures: CaptureFinishedPayload[];
    onSelectCaptureForPreview: (capture: CaptureFinishedPayload) => void;
  } = $props();

  let searchQuery = $state("");
  let selectedCategory = $state<string>("ALL");
  let copiedId = $state<string | null>(null);

  // 提取去重游戏分类列表
  let availableCategories = $derived.by(() => {
    const set = new Set<string>();
    captures.forEach((c) => {
      if (c.game_name) set.add(c.game_name);
    });
    return Array.from(set);
  });

  // 根据分类与搜索关键词过滤
  let filteredCaptures = $derived.by(() => {
    return captures.filter((item) => {
      const matchCategory =
        selectedCategory === "ALL" || item.game_name === selectedCategory;
      const matchSearch =
        searchQuery.trim() === "" ||
        item.game_name.toLowerCase().includes(searchQuery.toLowerCase()) ||
        item.file_path.toLowerCase().includes(searchQuery.toLowerCase());
      return matchCategory && matchSearch;
    });
  });

  async function copyPath(id: string, path: string, e: MouseEvent) {
    e.stopPropagation();
    try {
      await navigator.clipboard.writeText(path);
      copiedId = id;
      setTimeout(() => {
        copiedId = null;
      }, 2000);
    } catch (err) {
      console.error("复制路径失败:", err);
    }
  }

  function handleOpenViewer(path: string, e: MouseEvent) {
    e.stopPropagation();
    openFileInViewer(path);
  }
</script>

<div class="space-y-4 animate-fade-in">
  <!-- 相册头部控制栏 -->
  <div class="glass-panel p-4 flex items-center justify-between gap-4">
    <div class="flex items-center space-x-2 shrink-0">
      <Images size={18} class="text-sky-400" />
      <h2 class="font-bold text-sm text-[var(--text-primary)]">游戏截图相册画廊</h2>
      <span class="text-xs text-[var(--text-muted)] font-mono">({filteredCaptures.length} / {captures.length})</span>
    </div>

    <!-- 搜索输入框与快速定位文件夹 -->
    <div class="flex items-center space-x-2.5 flex-1 max-w-md justify-end">
      <div class="relative flex-1 max-w-xs">
        <Search size={14} class="absolute left-2.5 top-1/2 -translate-y-1/2 text-[var(--text-muted)]" />
        <input
          type="text"
          placeholder="搜索游戏名称或文件路径..."
          bind:value={searchQuery}
          class="w-full pl-8 pr-3 py-1.5 rounded-lg text-xs bg-[var(--bg-subtle)] border border-[var(--border-subtle)] focus:border-sky-500 focus:outline-none text-[var(--text-primary)] placeholder-[var(--text-muted)] transition-colors"
        />
      </div>

      <button
        onclick={() => openCaptureFolder()}
        class="flex items-center space-x-1.5 px-3 py-1.5 rounded-lg text-xs font-medium interactive-chip cursor-pointer shrink-0"
        title="在 Windows 资源管理器中打开当前完整截图目录"
      >
        <FolderOpen size={14} class="text-sky-400" />
        <span>打开主目录</span>
      </button>
    </div>
  </div>

  <!-- 分类筛选器 (按游戏/全部) -->
  <div class="flex items-center space-x-2 overflow-x-auto pb-1 scrollbar-none">
    <div class="flex items-center space-x-1.5 text-xs text-[var(--text-muted)] shrink-0 mr-1">
      <Filter size={13} />
      <span>分类:</span>
    </div>

    <button
      onclick={() => (selectedCategory = "ALL")}
      class="px-3 py-1 rounded-lg text-xs font-medium border transition-all cursor-pointer shrink-0 {selectedCategory === 'ALL' ? 'tag-sky font-semibold shadow-sm' : 'interactive-chip'}"
    >
      全部 ({captures.length})
    </button>

    {#each availableCategories as cat}
      <button
        onclick={() => (selectedCategory = cat)}
        class="px-3 py-1 rounded-lg text-xs font-medium border transition-all cursor-pointer shrink-0 {selectedCategory === cat ? 'tag-sky font-semibold shadow-sm' : 'interactive-chip'}"
      >
        {cat} ({captures.filter((c) => c.game_name === cat).length})
      </button>
    {/each}
  </div>

  <!-- 截图网格瀑布流展示 -->
  {#if filteredCaptures.length > 0}
    <div class="grid grid-cols-3 gap-4">
      {#each filteredCaptures as item (item.id)}
        <div
          role="button"
          tabindex="0"
          class="group relative rounded-xl overflow-hidden border border-[var(--border-subtle)] bg-[var(--bg-subtle)] hover:border-sky-500/50 hover:shadow-lg transition-all cursor-pointer flex flex-col"
          onclick={() => onSelectCaptureForPreview(item)}
          onkeydown={(e) => {
            if (e.key === 'Enter' || e.key === ' ') {
              e.preventDefault();
              onSelectCaptureForPreview(item);
            }
          }}
        >
          <!-- 缩略图区域 -->
          <div class="aspect-video bg-black/40 overflow-hidden relative flex items-center justify-center">
            {#if item.thumbnail_base64}
              <img
                src={item.thumbnail_base64}
                alt={item.game_name}
                class="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
              />
            {:else}
              <Images size={28} class="text-[var(--text-muted)]" />
            {/if}

            <!-- 悬浮操作微浮层 -->
            <div class="absolute inset-0 bg-black/50 opacity-0 group-hover:opacity-100 transition-opacity flex items-center justify-center space-x-2 p-2">
              <button
                onclick={(e) => {
                  e.stopPropagation();
                  onSelectCaptureForPreview(item);
                }}
                class="p-2 rounded-lg bg-white/20 hover:bg-white/30 text-white backdrop-blur-sm transition-all"
                title="大图全屏预览"
              >
                <Maximize2 size={15} />
              </button>

              <button
                onclick={(e) => handleOpenViewer(item.file_path, e)}
                class="p-2 rounded-lg bg-sky-600/80 hover:bg-sky-600 text-white backdrop-blur-sm transition-all"
                title="使用系统默认看图器打开"
              >
                <ExternalLink size={15} />
              </button>

              <button
                onclick={(e) => copyPath(item.id, item.file_path, e)}
                class="p-2 rounded-lg bg-white/20 hover:bg-white/30 text-white backdrop-blur-sm transition-all"
                title="复制文件路径"
              >
                {#if copiedId === item.id}
                  <Check size={15} class="text-emerald-400" />
                {:else}
                  <Copy size={15} />
                {/if}
              </button>
            </div>
          </div>

          <!-- 卡片元数据信息 -->
          <div class="p-3 bg-[var(--bg-card)] flex flex-col justify-between flex-1 space-y-1.5">
            <div class="flex items-center justify-between">
              <span class="font-semibold text-xs text-[var(--text-primary)] truncate max-w-[150px]">
                {item.game_name}
              </span>
              <span class="text-[10px] text-[var(--text-muted)] font-mono">
                {(item.file_size / 1024).toFixed(0)} KB
              </span>
            </div>

            <div class="flex items-center justify-between text-[10px] text-[var(--text-muted)] font-mono">
              <span class="flex items-center space-x-1">
                <Calendar size={11} />
                <span>{item.capture_time}</span>
              </span>
              <span>{item.width}×{item.height}</span>
            </div>
          </div>
        </div>
      {/each}
    </div>
  {:else}
    <!-- 空白占位状态 -->
    <div class="glass-panel p-12 text-center space-y-3">
      <Images size={36} class="mx-auto text-[var(--text-muted)] opacity-50" />
      <h3 class="font-semibold text-sm text-[var(--text-primary)]">相册暂无匹配的截图</h3>
      <p class="text-xs text-[var(--text-secondary)] max-w-sm mx-auto">
        没有找到符合当前分类或搜索条件的截图。您可以尝试切换筛选分类，或在游戏中使用截图热键拍摄新快照。
      </p>
      <div class="pt-2">
        <button
          onclick={() => openCaptureFolder()}
          class="btn-primary inline-flex items-center space-x-1.5 px-4 py-2 rounded-xl text-xs font-semibold cursor-pointer"
        >
          <FolderOpen size={14} />
          <span>在资源管理器中查看截图目录</span>
        </button>
      </div>
    </div>
  {/if}
</div>
