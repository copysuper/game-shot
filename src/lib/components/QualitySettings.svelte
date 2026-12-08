<script lang="ts">
  import type { HdrFormat, HdrMode, SdrFormat } from "$lib/api/types";
  import { Image, Sliders, Sparkles, CheckCircle2, Layers, SunMedium } from "lucide-svelte";

  let {
    sdrFormat,
    hdrMode,
    hdrFormat,
    quality,
    onChangeSdrFormat,
    onChangeHdrMode,
    onChangeHdrFormat,
    onChangeQuality
  }: {
    sdrFormat: SdrFormat;
    hdrMode: HdrMode;
    hdrFormat: HdrFormat;
    quality: number;
    onChangeSdrFormat: (format: SdrFormat) => void;
    onChangeHdrMode: (mode: HdrMode) => void;
    onChangeHdrFormat: (format: HdrFormat) => void;
    onChangeQuality: (quality: number) => void;
  } = $props();

  const companionExt = $derived(sdrFormat === "Png" ? "png" : "jpg");
</script>

<div class="glass-panel p-5 space-y-5">
  <div>
    <h3 class="font-semibold text-sm text-[var(--text-primary)]">图片格式与 HDR 分流策略 (Output Formats & HDR Policy)</h3>
    <p class="text-xs text-[var(--text-secondary)] mt-0.5">
      针对 SDR 与 HDR 两种显存环境正交解耦配置。支持 Ultra HDR 单文件增益图、双轨并行保存与极速无损直出。
    </p>
  </div>

  <!-- 第一行：基础 SDR 输出格式与画质压缩滑块 -->
  <div class="grid grid-cols-2 gap-4">
    <div class="space-y-1.5">
      <div class="text-[11px] font-medium text-[var(--text-secondary)] flex items-center space-x-1">
        <Image size={13} class="text-sky-500" />
        <span>基础图像格式 (SDR 偏好)</span>
      </div>
      <div class="grid grid-cols-2 gap-2">
        <button
          onclick={() => onChangeSdrFormat("Png")}
          class="px-3 py-2 rounded-lg text-xs font-medium border text-left transition-all cursor-pointer {sdrFormat === 'Png' ? 'tag-sky font-semibold shadow-sm' : 'interactive-chip'}"
        >
          <div class="flex items-center justify-between">
            <span>PNG</span>
            {#if sdrFormat === "Png"}
              <CheckCircle2 size={13} class="text-sky-500" />
            {/if}
          </div>
          <div class="text-[10px] text-[var(--text-muted)] mt-0.5">100% 像素级无损清晰度</div>
        </button>

        <button
          onclick={() => onChangeSdrFormat("Jpeg")}
          class="px-3 py-2 rounded-lg text-xs font-medium border text-left transition-all cursor-pointer {sdrFormat === 'Jpeg' ? 'tag-sky font-semibold shadow-sm' : 'interactive-chip'}"
        >
          <div class="flex items-center justify-between">
            <span>JPEG</span>
            {#if sdrFormat === "Jpeg"}
              <CheckCircle2 size={13} class="text-sky-500" />
            {/if}
          </div>
          <div class="text-[10px] text-[var(--text-muted)] mt-0.5">紧凑体积，便捷社交分享</div>
        </button>
      </div>
      <p class="text-[10px] text-[var(--text-muted)] mt-1">
        SDR 游戏直出、或 HDR 降级/双轨伴随预览图时将采用此格式。
      </p>
    </div>

    <div class="space-y-1.5">
      <div class="flex items-center justify-between">
        <label for="quality-slider" class="text-[11px] font-medium text-[var(--text-secondary)] flex items-center space-x-1">
          <Sliders size={13} class="text-indigo-400" />
          <span>编码质量系数 (Quality)</span>
        </label>
        <span class="text-xs font-mono font-bold text-sky-500 dark:text-sky-400">{quality}</span>
      </div>
      <div class="flex items-center space-x-2 pt-1">
        <input
          id="quality-slider"
          type="range"
          min="1"
          max="100"
          value={quality}
          oninput={(e) => onChangeQuality(Number((e.target as HTMLInputElement).value))}
          class="w-full accent-sky-500 h-1.5 bg-[var(--bg-interactive)] rounded-lg cursor-pointer"
        />
      </div>
      <div class="flex justify-between text-[10px] text-[var(--text-muted)]">
        <span>1 (极度压缩)</span>
        <span>90 (推荐平衡)</span>
        <span>100 (近无损)</span>
      </div>
      <p class="text-[10px] text-[var(--text-muted)] mt-1">
        仅对 JPEG 与 Ultra HDR 主图生效；PNG 始终以纯无损位图极速直出。
      </p>
    </div>
  </div>

  <div class="h-px bg-[var(--border-subtle)] my-2"></div>

  <!-- 第二行：HDR 输出规则与原盘格式 -->
  <div class="space-y-3">
    <div class="space-y-1.5">
      <div class="text-[11px] font-medium text-[var(--text-secondary)] flex items-center space-x-1">
        <Layers size={13} class="text-amber-500" />
        <span>HDR 屏幕输出规则 (Mode)</span>
      </div>
      <div class="grid grid-cols-3 gap-2">
        <button
          onclick={() => onChangeHdrMode("DualTrack")}
          class="px-3 py-2 rounded-lg text-xs font-medium border text-left transition-all cursor-pointer {hdrMode === 'DualTrack' ? 'tag-sky font-semibold shadow-sm' : 'interactive-chip'}"
        >
          <div class="flex items-center justify-between">
            <span>双轨保存</span>
            {#if hdrMode === "DualTrack"}
              <CheckCircle2 size={13} class="text-sky-500" />
            {/if}
          </div>
          <div class="text-[10px] text-[var(--text-muted)] mt-0.5">Ultra HDR 原盘 + _SDR 预览</div>
        </button>

        <button
          onclick={() => onChangeHdrMode("HdrOnly")}
          class="px-3 py-2 rounded-lg text-xs font-medium border text-left transition-all cursor-pointer {hdrMode === 'HdrOnly' ? 'tag-sky font-semibold shadow-sm' : 'interactive-chip'}"
        >
          <div class="flex items-center justify-between">
            <span>仅保留 HDR 原盘</span>
            {#if hdrMode === "HdrOnly"}
              <CheckCircle2 size={13} class="text-sky-500" />
            {/if}
          </div>
          <div class="text-[10px] text-[var(--text-muted)] mt-0.5">仅输出高动态主文件</div>
        </button>

        <button
          onclick={() => onChangeHdrMode("SdrOnly")}
          class="px-3 py-2 rounded-lg text-xs font-medium border text-left transition-all cursor-pointer {hdrMode === 'SdrOnly' ? 'tag-sky font-semibold shadow-sm' : 'interactive-chip'}"
        >
          <div class="flex items-center justify-between">
            <span>仅转换为 SDR</span>
            {#if hdrMode === "SdrOnly"}
              <CheckCircle2 size={13} class="text-sky-500" />
            {/if}
          </div>
          <div class="text-[10px] text-[var(--text-muted)] mt-0.5">AgX 色调映射，纯 SDR 出图</div>
        </button>
      </div>
    </div>

    <div class="space-y-1.5">
      <div class="text-[11px] font-medium text-[var(--text-secondary)] flex items-center space-x-1">
        <SunMedium size={13} class="text-rose-500" />
        <span>HDR 图像原盘格式 (Master Format)</span>
      </div>
      <div class="grid grid-cols-3 gap-2">
        <button
          onclick={() => onChangeHdrFormat("UltraHdr")}
          class="px-3 py-2 rounded-lg text-xs font-medium border text-left transition-all cursor-pointer {hdrFormat === 'UltraHdr' || hdrFormat === 'Avif' || hdrFormat === 'Jxr' ? 'tag-sky font-semibold shadow-sm' : 'interactive-chip'}"
        >
          <div class="flex items-center justify-between">
            <span>Ultra HDR (.jpg)</span>
            <CheckCircle2 size={13} class="text-sky-500" />
          </div>
          <div class="text-[10px] text-[var(--text-muted)] mt-0.5">ISO 21496-1 单文件双模增益图</div>
        </button>

        <button
          type="button"
          disabled
          title="10-bit AV1 HDR 编码器开发中，敬请期待"
          class="px-3 py-2 rounded-lg text-xs font-medium border text-left interactive-chip opacity-50 cursor-not-allowed"
        >
          <div class="flex items-center justify-between">
            <span>AVIF (10-bit)</span>
            <span class="text-[9px] px-1.5 py-0.5 rounded bg-white/10 font-mono">敬请期待</span>
          </div>
          <div class="text-[10px] text-[var(--text-muted)] mt-0.5">高压缩比 10-bit PQ 原盘</div>
        </button>

        <button
          type="button"
          disabled
          title="Windows 原生 WIC JPEG XR 编码器开发中，敬请期待"
          class="px-3 py-2 rounded-lg text-xs font-medium border text-left interactive-chip opacity-50 cursor-not-allowed"
        >
          <div class="flex items-center justify-between">
            <span>JPEG XR (.jxr)</span>
            <span class="text-[9px] px-1.5 py-0.5 rounded bg-white/10 font-mono">敬请期待</span>
          </div>
          <div class="text-[10px] text-[var(--text-muted)] mt-0.5">Windows FP16 原生标准</div>
        </button>
      </div>
    </div>

    <div class="p-3 rounded-lg bg-[var(--bg-subtle)] border border-[var(--border-subtle)] text-[11px] text-[var(--text-muted)] flex items-start space-x-2.5">
      <Sparkles size={15} class="text-sky-400 shrink-0 mt-0.5" />
      <div class="space-y-1">
        {#if hdrMode === "SdrOnly"}
          <p>
            <strong class="text-[var(--text-secondary)]">当前规则：强制仅转 SDR。</strong>
            即使显示器处于 HDR 模式，管线也会读取系统 SDR 白点并用 AgX 色调映射，直接输出单份
            <span class="font-semibold text-[var(--accent-text)]">{sdrFormat}</span> 文件。
          </p>
        {:else}
          <p>
            <strong class="text-[var(--text-secondary)]">Ultra HDR (.jpg) 特性：</strong>
            内置完整 MPF 索引与独立 hdrgm 增益图。普通软件兼容打开呈现 AgX SDR；在 HDR 屏幕（Chrome/Edge/系统相册）自动激发峰值高光。
            {#if hdrMode === "DualTrack"}
              开启<strong>双轨保存</strong>时，将额外复用同一套 AgX 基底产出一份
              <span class="font-semibold text-[var(--accent-text)]">_SDR.{companionExt}</span> 伴随文件。
            {/if}
          </p>
        {/if}
      </div>
    </div>
  </div>
</div>
