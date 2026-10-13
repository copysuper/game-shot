<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { invoke } from "@tauri-apps/api/core";
  import { AVAILABLE_THEMES, themeManager } from "$lib/theme";
  import { getDisplayInfo, onDisplayChanged } from "$lib/api/capture";
  import type { DisplayInfo } from "$lib/api/types";
  import {
    Camera,
    Minus,
    X,
    Palette,
    Check,
    Moon,
    Sun,
    Monitor,
    Zap,
    Compass
  } from "lucide-svelte";

  let {
    currentTheme = "dark",
    closeToTray = true,
    onThemeChange,
  }: {
    currentTheme?: string;
    closeToTray?: boolean;
    onThemeChange?: (theme: string) => void;
  } = $props();

  let isDropdownOpen = $state(false);
  let displayInfo = $state<DisplayInfo | null>(null);

  const appWindow = getCurrentWindow();

  async function refreshDisplayInfo() {
    try {
      displayInfo = await getDisplayInfo();
    } catch (e) {
      console.error("获取显示器硬件信息失败:", e);
    }
  }

  onMount(() => {
    refreshDisplayInfo();

    // 窗口重新切回前台时按需同步一次
    const handleFocus = () => {
      refreshDisplayInfo();
    };
    window.addEventListener("focus", handleFocus);

    let unlistenDisplayChanged: (() => void) | null = null;
    onDisplayChanged(() => {
      // 0ms 实时响应 Windows HDR 快捷键 (Win+Alt+B) 广播 (WM_DISPLAYCHANGE)
      refreshDisplayInfo();
    }).then((unlisten) => {
      unlistenDisplayChanged = unlisten;
    });

    return () => {
      window.removeEventListener("focus", handleFocus);
      if (unlistenDisplayChanged) {
        unlistenDisplayChanged();
      }
    };
  });

  async function minimize() {
    try {
      await appWindow.minimize();
    } catch {
      await invoke("minimize_window");
    }
  }

  async function close() {
    try {
      await appWindow.close();
    } catch {
      await invoke("close_window");
    }
  }

  function selectTheme(themeId: string) {
    themeManager.setTheme(themeId);
    if (onThemeChange) {
      onThemeChange(themeId);
    }
    isDropdownOpen = false;
  }
</script>

<header
  data-tauri-drag-region
  class="acrylic-bar flex items-center justify-between h-10 pl-3 pr-0 select-none relative z-50 text-xs cursor-default"
>
  <!-- 左侧与中间区域：应用图标与名称 (可安全拖拽窗口) -->
  <div
    data-tauri-drag-region
    role="presentation"
    onmousedown={(e) => {
      if (e.buttons === 1) {
        appWindow.startDragging();
      }
    }}
    class="flex items-center space-x-2 flex-1 h-full cursor-default"
  >
    <div class="flex items-center justify-center w-6 h-6 rounded-md bg-sky-500/20 text-sky-500 dark:text-sky-400 border border-sky-500/30 pointer-events-none">
      <Camera size={14} class="stroke-[2.5]" />
    </div>
    <span class="font-semibold tracking-wider text-[13px] text-[var(--text-primary)] pointer-events-none">GameShot</span>

    <!-- 动态实时 HDR / SDR 硬件色彩空间状态胶囊 (适配高对比度深浅色主题) -->
    {#if displayInfo}
      {#if displayInfo.is_hdr}
        <span
          class="text-[10px] px-2 py-0.5 rounded font-mono font-medium tag-amber pointer-events-none flex items-center space-x-1"
          title={`当前主显示器: ${displayInfo.monitor_name} (${displayInfo.color_space_name}, ${displayInfo.bits_per_color}-bit)`}
        >
          <span class="w-1.5 h-1.5 rounded-full bg-amber-500 dark:bg-amber-400"></span>
          <span>HDR ({displayInfo.bits_per_color}-bit)</span>
        </span>
      {:else}
        <span
          class="text-[10px] px-2 py-0.5 rounded font-mono font-medium tag-sky pointer-events-none flex items-center space-x-1"
          title={`当前主显示器: ${displayInfo.monitor_name} (${displayInfo.color_space_name}, ${displayInfo.bits_per_color}-bit)`}
        >
          <span class="w-1.5 h-1.5 rounded-full bg-sky-500 dark:bg-sky-400"></span>
          <span>SDR ({displayInfo.bits_per_color}-bit)</span>
        </span>
      {/if}
    {:else}
      <span class="text-[10px] px-1.5 py-0.5 rounded badge-tag font-mono font-medium pointer-events-none">
        检测中...
      </span>
    {/if}
  </div>

  <!-- 右侧：多主题切换与窗口操作控制 -->
  <div class="flex items-center h-full">
    <!-- 主题选择下拉框 -->
    <div class="relative mr-2">
      <button
        onclick={() => (isDropdownOpen = !isDropdownOpen)}
        title="切换外观主题"
        class="flex items-center space-x-1.5 px-2 py-1 rounded hover:bg-[var(--bg-interactive-hover)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] transition-colors cursor-pointer"
      >
        <Palette size={13} />
        <span class="text-[11px]">主题</span>
      </button>

      {#if isDropdownOpen}
        <!-- 点击背景遮罩关闭 -->
        <div
          class="fixed inset-0 z-40"
          onclick={() => (isDropdownOpen = false)}
          role="presentation"
        ></div>

        <div
          class="absolute right-0 top-8 w-56 glass-panel p-1.5 shadow-2xl z-50 flex flex-col space-y-1 text-xs border border-[var(--border-subtle)]"
        >
          <div class="px-2 py-1 text-[10px] text-[var(--text-muted)] font-medium uppercase tracking-wider">
            选择外观主题
          </div>
          {#each AVAILABLE_THEMES as theme}
            <button
              onclick={() => selectTheme(theme.id)}
              class="flex items-center justify-between w-full px-2.5 py-1.5 rounded text-left transition-colors hover:bg-[var(--bg-interactive-hover)] cursor-pointer {currentTheme === theme.id ? 'text-[var(--accent-text)] font-medium bg-[var(--bg-interactive)]' : 'text-[var(--text-secondary)]'}"
            >
              <div class="flex items-center space-x-2">
                <span
                  class="w-2.5 h-2.5 rounded-full"
                  style="background-color: {theme.badgeColor}"
                ></span>
                <span>{theme.name}</span>
              </div>
              {#if currentTheme === theme.id}
                <Check size={13} class="text-[var(--accent-text)]" />
              {/if}
            </button>
          {/each}
        </div>
      {/if}
    </div>

    <!-- 最小化按钮 (Windows 规范：48px 宽满高无缝矩形，深浅色自适应悬浮对比度) -->
    <button
      onclick={minimize}
      class="flex items-center justify-center w-12 h-full hover:bg-[var(--bg-interactive-hover)] active:bg-[var(--bg-interactive-active)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] transition-colors cursor-pointer"
      title="最小化"
    >
      <Minus size={14} />
    </button>

    <!-- 关闭按钮 (Windows 规范：48px 宽满高贴角，标准红底白字，根据配置提示不同行为) -->
    <button
      onclick={close}
      class="flex items-center justify-center w-12 h-full hover:bg-[#e81123] hover:text-white text-[var(--text-secondary)] transition-colors cursor-pointer"
      title={closeToTray ? "关闭 (最小化至系统托盘)" : "关闭软件 (彻底退出)"}
    >
      <X size={14} />
    </button>
  </div>
</header>
