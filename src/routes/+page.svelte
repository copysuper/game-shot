<script lang="ts">
  import { onMount } from "svelte";
  import TitleBar from "$lib/components/TitleBar.svelte";
  import Navigation, { type ActiveTab } from "$lib/components/Navigation.svelte";
  import ImagePreviewModal from "$lib/components/ImagePreviewModal.svelte";
  import CaptureToast from "$lib/components/CaptureToast.svelte";

  import DashboardView from "$lib/views/DashboardView.svelte";
  import GalleryView from "$lib/views/GalleryView.svelte";
  import SettingsView from "$lib/views/SettingsView.svelte";

  import { appState } from "$lib/stores/appState.svelte";
  import { shortcutRecorder } from "$lib/stores/shortcutRecorder.svelte";
  import { updaterState } from "$lib/stores/updaterState.svelte";
  import { Loader2 } from "lucide-svelte";

  let activeTab = $state<ActiveTab>("dashboard");

  onMount(() => {
    appState.setWindowVisible(document.visibilityState === "visible");
    let cleanup: (() => void) | undefined;
    appState.init().then((fn) => {
      cleanup = fn;
    });
    return () => {
      if (cleanup) cleanup();
    };
  });
  function handleWindowSync() {
    if (document.visibilityState === "visible" && (appState.config?.gallery_auto_refresh ?? true)) {
      void appState.refreshCaptures(1500);
    }
  }
  function handleVisibilityChange() {
    const visible = document.visibilityState === "visible";
    appState.setWindowVisible(visible);
    if (visible) {
      handleWindowSync();
    }
  }
</script>

<svelte:window
  onkeydown={(e) => shortcutRecorder.handleKeyDown(e, (key) => appState.handleSetShortcut(key))}
  onkeyup={(e) => shortcutRecorder.handleKeyUp(e, (key) => appState.handleSetShortcut(key))}
  onfocus={handleWindowSync}
  onvisibilitychange={handleVisibilityChange}
/>

<div class="flex flex-col h-screen overflow-hidden bg-[var(--bg-base)] text-[var(--text-primary)]">
  <TitleBar
    currentTheme={appState.config?.theme ?? "dark"}
    closeToTray={appState.config?.close_to_tray ?? true}
    onThemeChange={(themeId) => appState.patchConfig({ theme: themeId })}
  />

  <div class="px-6 py-2.5 flex items-center justify-between border-b border-[var(--border-subtle)] bg-[var(--bg-card)] shrink-0">
    <Navigation
      {activeTab}
      captureCount={appState.recentCaptures.length}
      hasUpdate={updaterState.hasUnreadUpdate}
      onChangeTab={(tab) => (activeTab = tab)}
    />

    <div
      class="text-[11px] font-mono text-[var(--text-muted)] truncate max-w-[280px] select-text"
      title={appState.statusMessage}
    >
      {appState.statusMessage}
    </div>
  </div>

  <div class="flex-1 overflow-y-auto px-6 py-5">
    {#if appState.config}
      {#if activeTab === "dashboard"}
        <DashboardView />
      {:else if activeTab === "gallery"}
        <GalleryView />
      {:else if activeTab === "settings"}
        <SettingsView />
      {/if}
      <div class="h-6"></div>
    {:else}
      <div class="h-full flex flex-col items-center justify-center space-y-3 text-[var(--text-muted)]">
        <Loader2 size={24} class="animate-spin text-sky-400" />
        <span class="text-xs">正在装载 GameShot 模块与配置...</span>
      </div>
    {/if}
  </div>

  {#if appState.toastCapture}
    <CaptureToast payload={appState.toastCapture} onClose={() => (appState.toastCapture = null)} />
  {/if}

  <ImagePreviewModal
    capture={appState.previewCapture}
    onClose={() => (appState.previewCapture = null)}
  />
</div>
