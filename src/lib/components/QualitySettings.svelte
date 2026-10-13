<script lang="ts">
  import type { ImageFormat } from "$lib/api/types";
  import { Image, Sliders, Sparkles, CheckCircle2 } from "lucide-svelte";

  let {
    imageFormat,
    quality,
    onChangeImageFormat,
    onChangeQuality
  }: {
    imageFormat: ImageFormat;
    quality: number;
    onChangeImageFormat: (format: ImageFormat) => void;
    onChangeQuality: (quality: number) => void;
  } = $props();
</script>

<div class="glass-panel p-5 space-y-4">
  <div>
    <h3 class="font-semibold text-sm text-[var(--text-primary)]">图片格式与画质 (Image Format & Quality)</h3>
    <p class="text-xs text-[var(--text-secondary)] mt-0.5">
      选择截图输出编码格式。底层采用模块化 Pipeline 架构，单文件无损直出与未来 Ultra HDR 自由平滑扩展。
    </p>
  </div>

  <div class="grid grid-cols-2 gap-4">
    <!-- 截图输出格式 -->
    <div class="space-y-1.5">
      <div class="text-[11px] font-medium text-[var(--text-secondary)] flex items-center space-x-1">
        <Image size={13} class="text-sky-500" />
        <span>输出格式 (Format)</span>
      </div>
      <div class="grid grid-cols-2 gap-2">
        <button
          onclick={() => onChangeImageFormat("Png")}
          class="px-3 py-2 rounded-lg text-xs font-medium border text-left transition-all cursor-pointer {imageFormat === 'Png' ? 'tag-sky font-semibold shadow-sm' : 'interactive-chip'}"
        >
          <div class="flex items-center justify-between">
            <span>PNG</span>
            {#if imageFormat === 'Png'}
              <CheckCircle2 size={13} class="text-sky-500" />
            {/if}
          </div>
          <div class="text-[10px] text-[var(--text-muted)] mt-0.5">100% 无损原生清晰度</div>
        </button>

        <button
          onclick={() => onChangeImageFormat("Jpeg")}
          class="px-3 py-2 rounded-lg text-xs font-medium border text-left transition-all cursor-pointer {imageFormat === 'Jpeg' ? 'tag-sky font-semibold shadow-sm' : 'interactive-chip'}"
        >
          <div class="flex items-center justify-between">
            <span>JPEG</span>
            {#if imageFormat === 'Jpeg'}
              <CheckCircle2 size={13} class="text-sky-500" />
            {/if}
          </div>
          <div class="text-[10px] text-[var(--text-muted)] mt-0.5">体积小巧，社交分享</div>
        </button>
      </div>

      <!-- 预留扩展格式提示 -->
      <div class="mt-2 p-2.5 rounded-lg bg-[var(--bg-subtle)] border border-[var(--border-subtle)] text-[11px] text-[var(--text-muted)] flex items-start space-x-2">
        <Sparkles size={14} class="text-amber-400 shrink-0 mt-0.5" />
        <span>
          <strong class="text-[var(--text-secondary)]">架构扩展槽位就绪：</strong>
          底层 Pipeline 统一抽象已就绪，后续可无缝开启 <span class="font-mono text-sky-400">Ultra HDR (.jpg + 增益图)</span> 与 <span class="font-mono text-sky-400">HDR 双轨 (AVIF/JXR)</span>。
        </span>
      </div>
    </div>

    <!-- 压缩质量滑块 (针对 JPEG / 未来有损编码) -->
    <div class="space-y-1.5">
      <div class="flex items-center justify-between">
        <label for="quality-slider" class="text-[11px] font-medium text-[var(--text-secondary)] flex items-center space-x-1">
          <Sliders size={13} class="text-indigo-400" />
          <span>画质压缩系数 (Quality)</span>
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
        <span>1 (最小体积)</span>
        <span>90 (推荐平衡)</span>
        <span>100 (近无损)</span>
      </div>
      <p class="text-[10px] text-[var(--text-muted)] mt-1">
        仅对 JPEG 或有损格式生效；选择 PNG 时自动以纯无损位图直出。
      </p>
    </div>
  </div>
</div>
