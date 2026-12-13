<script lang="ts">
  import { getThumbnailUrl } from "$lib/api/capture";
  import { openCaptureFolder, openFileInViewer } from "$lib/api/system";
  import { appState } from "$lib/stores/appState.svelte";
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
    RefreshCw
  } from "lucide-svelte";

  const captures = $derived(appState.recentCaptures);

  let searchQuery = $state("");
  let selectedCategory = $state<string>("ALL");
  let copiedId = $state<string | null>(null);
  let isRefreshing = $state(false);

  const autoRefresh = $derived(appState.config?.gallery_auto_refresh ?? true);
  const refreshIntervalSecs = $derived(
    Math.min(300, Math.max(3, appState.config?.gallery_refresh_interval_secs ?? 5))
  );

  $effect(() => {
    if (!appState.isWindowVisible) return;
    void appState.refreshCaptures(1000);
    if (!autoRefresh) return;
    const ms = refreshIntervalSecs * 1000;
    const timer = setInterval(() => {
      if (document.visibilityState === "visible") {
        void appState.refreshCaptures();
      }
    }, ms);
    return () => clearInterval(timer);
  });

  let availableCategories = $derived.by(() => {
    const set = new Set<string>();
    captures.forEach((c) => {
      if (c.game_name) set.add(c.game_name);
    });
    return Array.from(set);
  });

  let filteredCaptures = $derived.by(() => {
    return captures.filter((item) => {
      const matchCategory = selectedCategory === "ALL" || item.game_name === selectedCategory;
      const matchSearch =
        searchQuery.trim() === "" ||
        item.game_name.toLowerCase().includes(searchQuery.toLowerCase()) ||
        item.file_path.toLowerCase().includes(searchQuery.toLowerCase());
      return matchCategory && matchSearch;
    });
  });

  async function refreshGallery() {
    isRefreshing = true;
    await appState.refreshCaptures();
    isRefreshing = false;
  }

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

    <div class="flex items-center space-x-2 flex-1 max-w-lg justify-end">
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
        onclick={refreshGallery}
        disabled={isRefreshing}
        class="p-1.5 rounded-lg interactive-chip cursor-pointer shrink-0 disabled:opacity-50"
        title="立即重新扫描截图目录"
      >
        <RefreshCw size={14} class={isRefreshing ? "animate-spin text-sky-400" : ""} />
      </button>

      <div class="flex items-center rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-subtle)] overflow-hidden shrink-0">
        <button
          onclick={() => appState.patchConfig({ gallery_auto_refresh: !autoRefresh })}
          class="flex items-center space-x-1.5 px-2.5 py-1.5 text-xs font-medium transition-colors cursor-pointer {autoRefresh ? 'text-sky-500 dark:text-sky-400 bg-sky-500/10' : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
          title="切换相册定时自动刷新（进入相册或切回窗口时也会同步刷新）"
        >
          <span class="w-1.5 h-1.5 rounded-full {autoRefresh ? (appState.isWindowVisible ? 'bg-emerald-400 animate-pulse' : 'bg-emerald-400') : 'bg-zinc-400/50'}"></span>
          <span>自动刷新</span>
        </button>
        {#if autoRefresh}
          <select
            aria-label="自动刷新间隔"
            value={String(refreshIntervalSecs)}
            onchange={(e) =>
              appState.patchConfig({
                gallery_refresh_interval_secs: Number((e.currentTarget as HTMLSelectElement).value)
              })}
            class="px-1.5 py-1.5 text-[11px] font-mono bg-transparent border-l border-[var(--border-subtle)] text-[var(--text-secondary)] focus:outline-none cursor-pointer"
            title="相册自动刷新间隔"
          >
            <option value="3" class="bg-[var(--bg-card)] text-[var(--text-primary)]">3s</option>
            <option value="5" class="bg-[var(--bg-card)] text-[var(--text-primary)]">5s</option>
            <option value="15" class="bg-[var(--bg-card)] text-[var(--text-primary)]">15s</option>
            <option value="30" class="bg-[var(--bg-card)] text-[var(--text-primary)]">30s</option>
          </select>
        {/if}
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

  <!-- 分类筛选器 -->
  <div class="flex items-center space-x-2 overflow-x-auto pb-1">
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

  <!-- 截图网格展示 -->
  {#if filteredCaptures.length > 0}
    <div class="grid grid-cols-3 gap-4">
      {#each filteredCaptures as item (item.id)}
        {@const thumbSrc = item.thumbnail_base64 || getThumbnailUrl(item.file_path)}
        <div
          role="button"
          tabindex="0"
          class="group relative rounded-xl overflow-hidden border border-[var(--border-subtle)] bg-[var(--bg-subtle)] hover:border-sky-500/50 hover:shadow-lg transition-all cursor-pointer flex flex-col"
          onclick={() => (appState.previewCapture = item)}
          onkeydown={(e) => {
            if (e.key === "Enter" || e.key === " ") {
              e.preventDefault();
              appState.previewCapture = item;
            }
          }}
        >
          <div class="aspect-video bg-black/40 overflow-hidden relative flex items-center justify-center">
            <img
              src={thumbSrc}
              alt={item.game_name}
              loading="lazy"
              class="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
            />
            {#if item.is_hdr}
              <span class="absolute top-2 left-2 text-[9px] px-1.5 py-0.5 rounded tag-amber font-mono font-semibold backdrop-blur-sm">
                HDR
              </span>
            {/if}

            <div class="absolute inset-0 bg-black/50 opacity-0 group-hover:opacity-100 transition-opacity flex items-center justify-center space-x-2 p-2">
              <button
                onclick={(e) => {
                  e.stopPropagation();
                  appState.previewCapture = item;
                }}
                class="p-2 rounded-lg bg-white/20 hover:bg-white/30 text-white backdrop-blur-sm transition-all cursor-pointer"
                title="大图全屏预览"
              >
                <Maximize2 size={15} />
              </button>

              <button
                onclick={(e) => handleOpenViewer(item.file_path, e)}
                class="p-2 rounded-lg bg-sky-600/80 hover:bg-sky-600 text-white backdrop-blur-sm transition-all cursor-pointer"
                title="使用系统默认看图器打开"
              >
                <ExternalLink size={15} />
              </button>

              <button
                onclick={(e) => copyPath(item.id, item.file_path, e)}
                class="p-2 rounded-lg bg-white/20 hover:bg-white/30 text-white backdrop-blur-sm transition-all cursor-pointer"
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
