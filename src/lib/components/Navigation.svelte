<script lang="ts">
  import { LayoutDashboard, Images, Settings2 } from "lucide-svelte";

  export type ActiveTab = "dashboard" | "gallery" | "settings";

  let {
    activeTab,
    captureCount = 0,
    hasUpdate = false,
    onChangeTab
  }: {
    activeTab: ActiveTab;
    captureCount?: number;
    hasUpdate?: boolean;
    onChangeTab: (tab: ActiveTab) => void;
  } = $props();

  let tabs = $derived<Array<{ id: ActiveTab; label: string; icon: typeof LayoutDashboard; badge?: number }>>([
    { id: "dashboard", label: "控制台 (Dashboard)", icon: LayoutDashboard },
    { id: "gallery", label: "相册图库 (Gallery)", icon: Images, badge: captureCount },
    { id: "settings", label: "偏好设置 (Settings)", icon: Settings2 },
  ]);
</script>

<div class="flex items-center space-x-1.5 p-1 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)]">
  {#each tabs as tab}
    {@const Icon = tab.icon}
    {@const isActive = activeTab === tab.id}
    <button
      onclick={() => onChangeTab(tab.id)}
      class="flex items-center space-x-2 px-3.5 py-1.5 rounded-lg text-xs font-medium transition-all cursor-pointer relative {isActive ? 'bg-[var(--bg-card)] text-sky-500 dark:text-sky-400 font-semibold shadow-sm border border-[var(--border-active)]' : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)]'}"
    >
      <Icon size={14} class={isActive ? "text-sky-500 dark:text-sky-400" : "text-[var(--text-muted)]"} />
      <span>{tab.label}</span>
      {#if tab.id === 'gallery' && captureCount > 0}
        <span class="px-1.5 py-0.2 text-[10px] font-mono rounded-full {isActive ? 'bg-sky-500/20 text-sky-400 font-bold' : 'bg-[var(--bg-interactive)] text-[var(--text-muted)]'}">
          {captureCount}
        </span>
      {:else if tab.id === 'settings' && hasUpdate}
        <span
          class="w-2 h-2 rounded-full bg-amber-500 dark:bg-amber-400 animate-pulse"
          title="发现新版本"
        ></span>
      {/if}
    </button>
  {/each}
</div>
