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
</script>

<div class="glass-panel p-5 space-y-5">
  <!-- 标题说明 -->
  <div>
    <h3 class="font-semibold text-sm text-[var(--text-primary)]">图片格式与 HDR 分流策略 (Output Formats & HDR Policy)</h3>
    <p class="text-xs text-[var(--text-secondary)] mt-0.5">
      针对 SDR 与 HDR 两种显存环境正交解耦配置。支持单文件增益图兼容、双轨并行保存与极速无损直出。
    </p>
  </div>

  <!-- 第一行：基础 SDR 输出格式与画质压缩滑块 -->
  <div class="grid grid-cols-2 gap-4">
    <!-- SDR 输出格式 -->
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
            {#if sdrFormat === 'Png'}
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
            {#if sdrFormat === 'Jpeg'}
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

    <!-- 压缩质量滑块 (针对 JPEG / 有损编码) -->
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
        仅对 JPEG、Ultra HDR 及有损格式生效；PNG 始终自动以纯无损位图直出。
      </p>
    </div>
  </div>

  <div class="h-px bg-[var(--border-subtle)] my-2"></div>

  <!-- 第二行：HDR 输出规则 (Mode) 与 HDR 原盘格式 (Format) -->
  <div class="space-y-3">
    <!-- HDR 规则单选组 -->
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
            {#if hdrMode === 'DualTrack'}
              <CheckCircle2 size={13} class="text-sky-500" />
            {/if}
          </div>
          <div class="text-[10px] text-[var(--text-muted)] mt-0.5">HDR 原盘 + SDR 预览图</div>
        </button>

        <button
          onclick={() => onChangeHdrMode("HdrOnly")}
          class="px-3 py-2 rounded-lg text-xs font-medium border text-left transition-all cursor-pointer {hdrMode === 'HdrOnly' ? 'tag-sky font-semibold shadow-sm' : 'interactive-chip'}"
        >
          <div class="flex items-center justify-between">
            <span>仅保留 HDR 原盘</span>
            {#if hdrMode === 'HdrOnly'}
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
            {#if hdrMode === 'SdrOnly'}
              <CheckCircle2 size={13} class="text-sky-500" />
            {/if}
          </div>
          <div class="text-[10px] text-[var(--text-muted)] mt-0.5">忽略 HDR 色彩，纯直出</div>
        </button>
      </div>
    </div>

    <!-- HDR 原盘格式单选组 (保持自由可选) -->
    <div class="space-y-1.5">
      <div class="text-[11px] font-medium text-[var(--text-secondary)] flex items-center space-x-1">
        <SunMedium size={13} class="text-rose-500" />
        <span>HDR 图像原盘格式 (Master Format)</span>
      </div>
      <div class="grid grid-cols-3 gap-2">
        <button
          onclick={() => onChangeHdrFormat("UltraHdr")}
          class="px-3 py-2 rounded-lg text-xs font-medium border text-left transition-all cursor-pointer {hdrFormat === 'UltraHdr' ? 'tag-sky font-semibold shadow-sm' : 'interactive-chip'}"
        >
          <div class="flex items-center justify-between">
            <span>Ultra HDR (.jpg)</span>
            {#if hdrFormat === 'UltraHdr'}
              <CheckCircle2 size={13} class="text-sky-500" />
            {/if}
          </div>
          <div class="text-[10px] text-[var(--text-muted)] mt-0.5">单文件内嵌增益图 (推荐)</div>
        </button>

        <button
          onclick={() => onChangeHdrFormat("Avif")}
          class="px-3 py-2 rounded-lg text-xs font-medium border text-left transition-all cursor-pointer {hdrFormat === 'Avif' ? 'tag-sky font-semibold shadow-sm' : 'interactive-chip'}"
        >
          <div class="flex items-center justify-between">
            <span>AVIF</span>
            {#if hdrFormat === 'Avif'}
              <CheckCircle2 size={13} class="text-sky-500" />
            {/if}
          </div>
          <div class="text-[10px] text-[var(--text-muted)] mt-0.5">10-bit AV1 原盘 (预留扩展)</div>
        </button>

        <button
          onclick={() => onChangeHdrFormat("Jxr")}
          class="px-3 py-2 rounded-lg text-xs font-medium border text-left transition-all cursor-pointer {hdrFormat === 'Jxr' ? 'tag-sky font-semibold shadow-sm' : 'interactive-chip'}"
        >
          <div class="flex items-center justify-between">
            <span>JPEG XR (.jxr)</span>
            {#if hdrFormat === 'Jxr'}
              <CheckCircle2 size={13} class="text-sky-500" />
            {/if}
          </div>
          <div class="text-[10px] text-[var(--text-muted)] mt-0.5">Windows 原生标准 (预留扩展)</div>
        </button>
      </div>
    </div>

    <!-- 动态上下文提示说明条 -->
    <div class="p-3 rounded-lg bg-[var(--bg-subtle)] border border-[var(--border-subtle)] text-[11px] text-[var(--text-muted)] flex items-start space-x-2.5">
      <Sparkles size={15} class="text-sky-400 shrink-0 mt-0.5" />
      <div class="space-y-1">
        {#if hdrMode === 'SdrOnly'}
          <p>
            <strong class="text-[var(--text-secondary)]">当前规则：强制仅转 SDR。</strong>
            即使显示器输出 HDR 显存帧，截图流水线也会执行线性色彩映射，并直接使用上方所选的 <span class="font-semibold text-sky-400">{sdrFormat}</span> 输出单文件。HDR 原盘格式设定已就绪保存，随时切换生效。
          </p>
        {:else if hdrFormat === 'UltraHdr'}
          <p>
            <strong class="text-[var(--text-secondary)]">Ultra HDR (.jpg) 特性：</strong>
            符合 Google / ISO 21496-1 标准。普通相册打开呈现清晰 SDR；在支持 HDR 的屏幕或 Chrome/Edge 浏览器中自动激发真实峰值高光。
            {#if hdrMode === 'DualTrack'}
              当前开启了<strong>双轨保存</strong>，系统将额外产出一份独立的 <span class="font-semibold text-sky-400">_{sdrFormat}.{sdrFormat === 'Png' ? 'png' : 'jpg'}</span> 伴随预览图。
            {/if}
          </p>
        {:else}
          <p>
            <strong class="text-[var(--text-secondary)]">高保真 HDR 归档模式：</strong>
            已选定 {hdrFormat} 作为高动态主轨。
            {#if hdrMode === 'DualTrack'}
              同时将自动生成一份 <span class="font-semibold text-sky-400">_{sdrFormat}.{sdrFormat === 'Png' ? 'png' : 'jpg'}</span> SDR 伴随预览图，方便无需 HDR 映射支持的平台秒级预览。
            {:else}
              将仅生成单个原盘文件，体积精简专注收藏。
            {/if}
          </p>
        {/if}
      </div>
    </div>
  </div>
</div>
