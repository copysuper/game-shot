<script lang="ts">
  import type { InstallKind, UpdateChannel } from "$lib/api/types";
  import { updaterState } from "$lib/stores/updaterState.svelte";
  import {
    RefreshCw,
    Download,
    ExternalLink,
    CheckCircle2,
    AlertTriangle,
    Sparkles,
    SkipForward,
    ShieldAlert,
    Loader2
  } from "lucide-svelte";

  let {
    autoCheckUpdate,
    updateChannel,
    ignoredVersion,
    onToggleAutoCheck,
    onChangeChannel,
    onIgnoreVersion
  }: {
    autoCheckUpdate: boolean;
    updateChannel: UpdateChannel;
    ignoredVersion: string | null;
    onToggleAutoCheck: (enabled: boolean) => void;
    onChangeChannel: (channel: UpdateChannel) => void;
    onIgnoreVersion: (version: string | null) => void;
  } = $props();

  const runtime = $derived(updaterState.runtimeInfo);
  const status = $derived(updaterState.status);
  const available = $derived(updaterState.availableUpdate);
  const progress = $derived(updaterState.progress);

  const isBusy = $derived(
    status === "checking" ||
      status === "downloading" ||
      status === "verifying" ||
      status === "installing"
  );

  function formatInstallKindLabel(kind: InstallKind | undefined): string {
    if (kind === "Nsis") return "NSIS 安装版";
    if (kind === "Msi") return "MSI 安装版";
    return "便携版";
  }

  function formatBytesMb(bytes: number): string {
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }

  function formatPubDate(iso: string | null): string | null {
    if (!iso) return null;
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return iso;
    return d.toLocaleDateString();
  }

  function handleChannelSwitch(channel: UpdateChannel) {
    if (channel === updateChannel) return;
    onChangeChannel(channel);
    void updaterState.checkForUpdate(channel, { silent: false });
  }
</script>

<div class="glass-panel p-5 space-y-4">
  <div class="flex items-start justify-between gap-3">
    <div class="space-y-1">
      <div class="flex items-center space-x-2">
        <h3 class="font-semibold text-sm text-[var(--text-primary)]">
          应用更新 (Software Update)
        </h3>
        {#if runtime}
          <span class="px-2 py-0.5 rounded text-[10px] font-mono bg-[var(--bg-subtle)] border border-[var(--border-subtle)] text-[var(--text-secondary)] select-text">
            v{runtime.current_version}
          </span>
          <span class="px-2 py-0.5 rounded text-[10px] font-medium tag-sky">
            {formatInstallKindLabel(runtime.install_kind)}
          </span>
        {/if}
      </div>
      <p class="text-xs text-[var(--text-secondary)]">
        从官方 GitHub Releases 检查并安装签名更新，支持稳定版与测试版通道切换。
      </p>
    </div>

    <button
      type="button"
      disabled={isBusy}
      onclick={() => updaterState.checkForUpdate(updateChannel, { silent: false })}
      class="interactive-chip flex items-center space-x-1.5 px-3 py-1.5 rounded-lg text-xs font-medium cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed shrink-0"
    >
      <RefreshCw size={13} class={status === "checking" ? "animate-spin text-sky-400" : ""} />
      <span>{status === "checking" ? "检查中..." : "检查更新"}</span>
    </button>
  </div>

  <!-- 自动检查与通道选择 -->
  <div class="grid grid-cols-1 md:grid-cols-2 gap-3">
    <label class="flex items-center justify-between p-3 rounded-lg bg-[var(--input-bg)] border border-[var(--border-subtle)] cursor-pointer">
      <div class="space-y-0.5 pr-3">
        <div class="text-xs font-medium text-[var(--text-primary)]">启动时自动检查更新</div>
        <div class="text-[11px] text-[var(--text-muted)]">应用启动后延迟静默检查，不打扰游戏画面</div>
      </div>
      <input
        type="checkbox"
        checked={autoCheckUpdate}
        onchange={(e) => onToggleAutoCheck((e.target as HTMLInputElement).checked)}
        class="accent-sky-500 w-4 h-4 cursor-pointer shrink-0"
      />
    </label>

    <div class="p-3 rounded-lg bg-[var(--input-bg)] border border-[var(--border-subtle)] flex items-center justify-between gap-2">
      <div class="space-y-0.5">
        <div class="text-xs font-medium text-[var(--text-primary)]">更新通道</div>
        <div class="text-[11px] text-[var(--text-muted)]">
          {updateChannel === "Stable" ? "仅接收正式发布版本" : "包含 beta / rc 测试版本"}
        </div>
      </div>

      <div class="flex items-center p-0.5 rounded-lg bg-[var(--bg-subtle)] border border-[var(--border-subtle)] shrink-0">
        <button
          type="button"
          disabled={isBusy}
          onclick={() => handleChannelSwitch("Stable")}
          class="px-2.5 py-1 rounded-md text-[11px] font-medium transition-all cursor-pointer disabled:opacity-50 {updateChannel === 'Stable' ? 'bg-[var(--bg-card)] text-sky-500 dark:text-sky-400 shadow-sm border border-[var(--border-active)]' : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'}"
        >
          稳定版
        </button>
        <button
          type="button"
          disabled={isBusy}
          onclick={() => handleChannelSwitch("Prerelease")}
          class="px-2.5 py-1 rounded-md text-[11px] font-medium transition-all cursor-pointer disabled:opacity-50 {updateChannel === 'Prerelease' ? 'bg-[var(--bg-card)] text-amber-500 dark:text-amber-400 shadow-sm border border-[var(--border-active)]' : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'}"
        >
          测试版
        </button>
      </div>
    </div>
  </div>

  <!-- 状态提示与新版本面板 -->
  {#if status === "up-to-date"}
    <div class="p-3 rounded-lg bg-[var(--tag-emerald-bg)] border border-[var(--tag-emerald-border)] flex items-center justify-between text-xs">
      <div class="flex items-center space-x-2 text-emerald-600 dark:text-emerald-300 font-medium">
        <CheckCircle2 size={15} class="shrink-0" />
        <span>当前已是最新版本（{updateChannel === "Stable" ? "稳定版" : "测试版"}通道）</span>
      </div>
      {#if updaterState.lastCheckedAt}
        <span class="text-[11px] font-mono text-[var(--text-muted)]">
          上次检查 {updaterState.lastCheckedAt}
        </span>
      {/if}
    </div>
  {:else if status === "error" && updaterState.errorMessage}
    <div class="p-3 rounded-lg bg-red-500/10 border border-red-500/30 flex items-start justify-between gap-3 text-xs">
      <div class="flex items-start space-x-2 text-red-500 dark:text-red-300">
        <AlertTriangle size={15} class="shrink-0 mt-0.5" />
        <span class="leading-relaxed select-text">{updaterState.errorMessage}</span>
      </div>
      <button
        type="button"
        onclick={() => updaterState.openRelease()}
        class="interactive-chip flex items-center space-x-1 px-2.5 py-1 rounded-md text-[11px] font-medium shrink-0 cursor-pointer"
      >
        <ExternalLink size={12} />
        <span>GitHub Releases</span>
      </button>
    </div>
  {/if}

  {#if available}
    <div class="p-3.5 rounded-lg bg-[var(--bg-subtle)] border border-[var(--border-active)] space-y-3">
      <div class="flex items-center justify-between gap-2">
        <div class="flex items-center space-x-2">
          <Sparkles size={16} class="text-sky-400 shrink-0" />
          <span class="text-xs font-semibold text-[var(--text-primary)] select-text">
            发现新版本 v{available.version}
          </span>
          {#if available.is_prerelease}
            <span class="px-1.5 py-0.5 rounded text-[10px] font-semibold bg-amber-500/20 text-amber-500 dark:text-amber-300 border border-amber-500/30">
              测试版
            </span>
          {/if}
          {#if ignoredVersion === available.version}
            <span class="px-1.5 py-0.5 rounded text-[10px] bg-[var(--bg-interactive)] text-[var(--text-muted)]">
              已跳过提醒
            </span>
          {/if}
        </div>
        {#if formatPubDate(available.pub_date)}
          <span class="text-[11px] font-mono text-[var(--text-muted)]">
            {formatPubDate(available.pub_date)}
          </span>
        {/if}
      </div>

      <div class="p-2.5 rounded-md bg-[var(--code-bg)] border border-[var(--border-subtle)] text-[11px] leading-relaxed text-[var(--text-secondary)] max-h-36 overflow-y-auto whitespace-pre-wrap select-text">
        {available.notes}
      </div>

      {#if !available.can_auto_install}
        <div class="p-2.5 rounded-md tag-sky text-[11px] flex items-center space-x-2">
          <ShieldAlert size={14} class="shrink-0" />
          <span class="select-text">当前为便携版运行模式，请前往 GitHub Release 下载新版便携包覆盖替换，以保留便携配置目录。</span>
        </div>
      {:else if runtime && !runtime.pubkey_configured}
        <div class="p-2.5 rounded-md bg-amber-500/10 border border-amber-500/30 text-amber-600 dark:text-amber-300 text-[11px] flex items-center space-x-2">
          <ShieldAlert size={14} class="shrink-0" />
          <span class="select-text">当前构建尚未注入更新签名公钥 (pubkey)，无法直接校验安装，请前往 GitHub Release 下载。</span>
        </div>
      {/if}

      {#if status === "downloading" || status === "verifying" || status === "installing"}
        <div class="space-y-1.5">
          <div class="flex items-center justify-between text-[11px]">
            <span class="flex items-center space-x-1.5 text-sky-400 font-medium">
              <Loader2 size={12} class="animate-spin" />
              <span>
                {#if status === "downloading"}
                  正在下载更新包...
                {:else if status === "verifying"}
                  正在校验数字签名...
                {:else}
                  正在启动安装程序并准备重启...
                {/if}
              </span>
            </span>
            {#if progress}
              <span class="font-mono text-[var(--text-muted)]">
                {formatBytesMb(progress.downloaded)}{progress.total ? ` / ${formatBytesMb(progress.total)}` : ""}
                {progress.percent !== null ? ` (${progress.percent.toFixed(0)}%)` : ""}
              </span>
            {/if}
          </div>
          <div class="w-full h-1.5 rounded-full bg-[var(--bg-interactive)] overflow-hidden">
            <div
              class="h-full bg-sky-500 transition-all duration-150"
              style="width: {progress?.percent ?? (status === 'downloading' ? 10 : 100)}%"
            ></div>
          </div>
        </div>
      {/if}

      <div class="flex items-center justify-end space-x-2 pt-0.5">
        {#if ignoredVersion === available.version}
          <button
            type="button"
            disabled={isBusy}
            onclick={() => onIgnoreVersion(null)}
            class="interactive-chip px-3 py-1.5 rounded-md text-xs font-medium cursor-pointer disabled:opacity-50"
          >
            取消跳过
          </button>
        {:else}
          <button
            type="button"
            disabled={isBusy}
            onclick={() => onIgnoreVersion(available.version)}
            class="interactive-chip flex items-center space-x-1 px-3 py-1.5 rounded-md text-xs font-medium cursor-pointer disabled:opacity-50"
          >
            <SkipForward size={13} />
            <span>跳过此版本</span>
          </button>
        {/if}

        <button
          type="button"
          onclick={() => updaterState.openRelease()}
          class="interactive-chip flex items-center space-x-1.5 px-3 py-1.5 rounded-md text-xs font-medium cursor-pointer"
        >
          <ExternalLink size={13} />
          <span>查看发行说明</span>
        </button>

        {#if available.can_auto_install}
          <button
            type="button"
            disabled={isBusy || (runtime !== null && !runtime.pubkey_configured)}
            onclick={() => updaterState.installUpdate()}
            class="btn-primary flex items-center space-x-1.5 px-3.5 py-1.5 rounded-md text-xs font-semibold cursor-pointer shadow-sm disabled:opacity-50 disabled:cursor-not-allowed"
          >
            <Download size={13} />
            <span>立即更新并重启</span>
          </button>
        {:else}
          <button
            type="button"
            onclick={() => updaterState.installUpdate()}
            class="btn-primary flex items-center space-x-1.5 px-3.5 py-1.5 rounded-md text-xs font-semibold cursor-pointer shadow-sm"
          >
            <ExternalLink size={13} />
            <span>前往 GitHub 下载便携版</span>
          </button>
        {/if}
      </div>
    </div>
  {/if}
</div>
