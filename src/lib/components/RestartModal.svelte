<script lang="ts">
  import { Power, Loader2, X } from "lucide-svelte";

  let {
    isOpen,
    isRestarting,
    onClose,
    onConfirmRestart
  }: {
    isOpen: boolean;
    isRestarting: boolean;
    onClose: () => void;
    onConfirmRestart: () => void;
  } = $props();
</script>

{#if isOpen}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/60 backdrop-blur-sm animate-fade-in">
    <div class="w-full max-w-md p-6 rounded-2xl bg-[var(--bg-card)] border border-[var(--border-active)] shadow-2xl space-y-4">
      <div class="flex items-start space-x-3">
        <div class="w-10 h-10 rounded-full bg-sky-500/15 border border-sky-500/30 flex items-center justify-center shrink-0 text-sky-400">
          <Power size={20} />
        </div>
        <div class="space-y-1 flex-1">
          <div class="flex items-center justify-between">
            <h3 class="text-sm font-semibold text-[var(--text-primary)]">
              注册表已更新，需要重启电脑生效
            </h3>
            <button onclick={onClose} class="text-[var(--text-muted)] hover:text-[var(--text-primary)] p-1 cursor-pointer">
              <X size={16} />
            </button>
          </div>
          <p class="text-xs text-[var(--text-secondary)] leading-relaxed">
            Windows Game Bar 的内核截图钩子深度驻留于系统进程。已为您修改系统注册表以屏蔽 GameDVR 拦截，重启计算机后方可 100% 独占手柄 Share 键。
          </p>
        </div>
      </div>

      <div class="flex items-center justify-end space-x-2.5 pt-2 border-t border-[var(--border-subtle)]">
        <button
          onclick={onClose}
          disabled={isRestarting}
          class="px-3.5 py-1.5 rounded-lg text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] transition-colors cursor-pointer disabled:opacity-50"
        >
          稍后自行重启
        </button>

        <button
          onclick={onConfirmRestart}
          disabled={isRestarting}
          class="flex items-center space-x-1.5 px-4 py-1.5 rounded-lg text-xs font-semibold text-white bg-sky-600 hover:bg-sky-500 shadow-md shadow-sky-600/30 transition-all cursor-pointer disabled:opacity-50"
        >
          {#if isRestarting}
            <Loader2 size={13} class="animate-spin" />
            <span>正在请求重启...</span>
          {:else}
            <Power size={13} />
            <span>立即重启电脑</span>
          {/if}
        </button>
      </div>
    </div>
  </div>
{/if}
