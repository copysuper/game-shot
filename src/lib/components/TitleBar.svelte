<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { invoke } from "@tauri-apps/api/core";
  import { AVAILABLE_THEMES, themeManager } from "$lib/theme";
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

  let { currentTheme = "dark", onThemeChange }: { currentTheme?: string; onThemeChange?: (theme: string) => void } = $props();

  let isDropdownOpen = $state(false);

  const appWindow = getCurrentWindow();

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
  class="acrylic-bar flex items-center justify-between h-10 pl-3 pr-0 select-none relative z-50 text-xs"
>
  <!-- 左侧与中间区域：应用图标与名称 (可安全拖拽窗口) -->
  <div data-tauri-drag-region class="flex items-center space-x-2 flex-1 h-full cursor-default">
    <div class="flex items-center justify-center w-6 h-6 rounded-md bg-sky-500/20 text-sky-400 border border-sky-500/30 pointer-events-none">
      <Camera size={14} class="stroke-[2.5]" />
    </div>
    <span class="font-semibold tracking-wider text-[13px] text-[var(--text-primary)] pointer-events-none">GameShot</span>
    <span class="text-[10px] px-1.5 py-0.5 rounded badge-tag font-mono font-medium pointer-events-none">HDR PRO</span>
  </div>

  <!-- 右侧：多主题切换与窗口操作控制 -->
  <div class="flex items-center h-full">
    <!-- 主题选择下拉框 -->
    <div class="relative mr-2">
      <button
        onclick={() => (isDropdownOpen = !isDropdownOpen)}
        title="切换外观主题"
        class="flex items-center space-x-1.5 px-2 py-1 rounded hover:bg-white/10 text-[var(--text-secondary)] hover:text-[var(--text-primary)] transition-colors cursor-pointer"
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
          class="absolute right-0 top-8 w-56 glass-panel p-1.5 shadow-2xl z-50 flex flex-col space-y-1 text-xs"
        >
          <div class="px-2 py-1 text-[10px] text-[var(--text-muted)] font-medium uppercase tracking-wider">
            选择外观主题
          </div>
          {#each AVAILABLE_THEMES as theme}
            <button
              onclick={() => selectTheme(theme.id)}
              class="flex items-center justify-between w-full px-2.5 py-1.5 rounded text-left transition-colors hover:bg-white/10 cursor-pointer {currentTheme === theme.id ? 'text-[var(--accent-text)] font-medium bg-white/5' : 'text-[var(--text-secondary)]'}"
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

    <!-- 最小化按钮 (Windows 规范：48px 宽满高无缝矩形，悬浮与点击范围 100% 吻合) -->
    <button
      onclick={minimize}
      class="flex items-center justify-center w-12 h-full hover:bg-[var(--text-primary)]/10 text-[var(--text-secondary)] hover:text-[var(--text-primary)] transition-colors cursor-pointer"
      title="最小化"
    >
      <Minus size={14} />
    </button>

    <!-- 关闭按钮 (Windows 规范：48px 宽满高贴角，标准红底白字) -->
    <button
      onclick={close}
      class="flex items-center justify-center w-12 h-full hover:bg-[#e81123] hover:text-white text-[var(--text-secondary)] transition-colors cursor-pointer"
      title="关闭 (托盘常驻)"
    >
      <X size={14} />
    </button>
  </div>
</header>
