<script lang="ts">
  import type { SdrFormat, HdrSaveStrategy, TonemapAlgorithm } from "$lib/api/types";
  import { Image, Sliders, SunMedium, Layers, Sparkles } from "lucide-svelte";

  let {
    sdrFormat,
    quality,
    hdrStrategy,
    tonemapAlgorithm,
    onChangeSdrFormat,
    onChangeQuality,
    onChangeHdrStrategy,
    onChangeTonemapAlgorithm
  }: {
    sdrFormat: SdrFormat;
    quality: number;
    hdrStrategy: HdrSaveStrategy;
    tonemapAlgorithm: TonemapAlgorithm;
    onChangeSdrFormat: (format: SdrFormat) => void;
    onChangeQuality: (quality: number) => void;
    onChangeHdrStrategy: (strategy: HdrSaveStrategy) => void;
    onChangeTonemapAlgorithm: (algo: TonemapAlgorithm) => void;
  } = $props();
</script>

<div class="glass-panel p-5 space-y-4">
  <div>
    <h3 class="font-semibold text-sm text-[var(--text-primary)]">格式、画质与 HDR 策略 (Quality & HDR Strategy)</h3>
    <p class="text-xs text-[var(--text-secondary)] mt-0.5">
      配置 SDR 直出格式、图像压缩质量、HDR 双轨留存与色彩映射算法。
    </p>
  </div>

  <div class="grid grid-cols-2 gap-4">
    <!-- SDR 输出格式 -->
    <div class="space-y-1.5">
      <div class="text-[11px] font-medium text-[var(--text-secondary)]">SDR 输出格式</div>
      <div class="grid grid-cols-3 gap-1.5">
        <button
          onclick={() => onChangeSdrFormat("Png")}
          class="px-2 py-1.5 rounded-md text-xs font-medium border text-center transition-all {sdrFormat === 'Png' ? 'bg-sky-500/15 border-sky-500/50 text-sky-300' : 'bg-white/5 border-[var(--border-subtle)] text-[var(--text-secondary)] hover:bg-white/10'}"
        >
          PNG (无损)
        </button>
        <button
          onclick={() => onChangeSdrFormat("Jpeg")}
          class="px-2 py-1.5 rounded-md text-xs font-medium border text-center transition-all {sdrFormat === 'Jpeg' ? 'bg-sky-500/15 border-sky-500/50 text-sky-300' : 'bg-white/5 border-[var(--border-subtle)] text-[var(--text-secondary)] hover:bg-white/10'}"
        >
          JPEG
        </button>
        <button
          onclick={() => onChangeSdrFormat("Avif8")}
          class="px-2 py-1.5 rounded-md text-xs font-medium border text-center transition-all {sdrFormat === 'Avif8' ? 'bg-sky-500/15 border-sky-500/50 text-sky-300' : 'bg-white/5 border-[var(--border-subtle)] text-[var(--text-secondary)] hover:bg-white/10'}"
        >
          AVIF 8-bit
        </button>
      </div>
    </div>

    <!-- 压缩质量滑块 (针对 JPEG / AVIF) -->
    <div class="space-y-1.5">
      <div class="flex items-center justify-between">
        <label for="quality-slider" class="text-[11px] font-medium text-[var(--text-secondary)]">画质压缩系数 (Quality)</label>
        <span class="text-xs font-mono font-bold text-sky-400">{quality}</span>
      </div>
      <div class="flex items-center space-x-2 pt-1">
        <input
          id="quality-slider"
          type="range"
          min="1"
          max="100"
          value={quality}
          oninput={(e) => onChangeQuality(Number((e.target as HTMLInputElement).value))}
          class="w-full accent-sky-500 h-1.5 bg-white/10 rounded-lg cursor-pointer"
        />
      </div>
      <div class="flex justify-between text-[10px] text-[var(--text-muted)]">
        <span>1 (最小体积)</span>
        <span>90 (推荐平衡)</span>
        <span>100 (近无损)</span>
      </div>
    </div>
  </div>

  <!-- HDR 留存策略选项 -->
  <div class="space-y-1.5 pt-1 border-t border-[var(--border-subtle)]">
    <div class="text-[11px] font-medium text-[var(--text-secondary)] flex items-center space-x-1.5">
      <SunMedium size={13} class="text-amber-400" />
      <span>HDR 模式留存偏好策略</span>
    </div>
    <div class="grid grid-cols-3 gap-2">
      <button
        onclick={() => onChangeHdrStrategy("DualTrack")}
        class="p-2.5 rounded-lg border text-left transition-all {hdrStrategy === 'DualTrack' ? 'bg-amber-500/10 border-amber-500/40 text-amber-300' : 'bg-white/5 border-[var(--border-subtle)] text-[var(--text-secondary)] hover:bg-white/10'}"
      >
        <div class="text-xs font-semibold flex items-center justify-between">
          <span>双轨保存</span>
          <span class="text-[9px] px-1 rounded bg-amber-500/20 text-amber-300">推荐</span>
        </div>
        <div class="text-[10px] text-[var(--text-muted)] mt-1">
          同时保存 10-bit AVIF 原图 + AgX SDR 预览图
        </div>
      </button>

      <button
        onclick={() => onChangeHdrStrategy("HdrOnly")}
        class="p-2.5 rounded-lg border text-left transition-all {hdrStrategy === 'HdrOnly' ? 'bg-amber-500/10 border-amber-500/40 text-amber-300' : 'bg-white/5 border-[var(--border-subtle)] text-[var(--text-secondary)] hover:bg-white/10'}"
      >
        <div class="text-xs font-semibold">仅保存 10-bit HDR</div>
        <div class="text-[10px] text-[var(--text-muted)] mt-1">
          追求极限高光与最小硬盘占用
        </div>
      </button>

      <button
        onclick={() => onChangeHdrStrategy("SdrOnly")}
        class="p-2.5 rounded-lg border text-left transition-all {hdrStrategy === 'SdrOnly' ? 'bg-amber-500/10 border-amber-500/40 text-amber-300' : 'bg-white/5 border-[var(--border-subtle)] text-[var(--text-secondary)] hover:bg-white/10'}"
      >
        <div class="text-xs font-semibold">仅保存 AgX SDR</div>
        <div class="text-[10px] text-[var(--text-muted)] mt-1">
          不需要 HDR 原盘，方便社交直发
        </div>
      </button>
    </div>
  </div>

  <!-- 色调映射算法 -->
  <div class="space-y-1.5 pt-1">
    <div class="flex items-center justify-between">
      <div class="text-[11px] font-medium text-[var(--text-secondary)] flex items-center space-x-1.5">
        <Sparkles size={13} class="text-purple-400" />
        <span>HDR $\to$ SDR 色调映射算法</span>
      </div>
      <span class="text-[10px] text-[var(--text-muted)]">Blender 4.0 同级 AgX 拟合</span>
    </div>
    <div class="grid grid-cols-3 gap-2">
      <button
        onclick={() => onChangeTonemapAlgorithm("AgX")}
        class="p-2 rounded-lg border text-left transition-all {tonemapAlgorithm === 'AgX' ? 'bg-purple-500/10 border-purple-500/40 text-purple-300' : 'bg-white/5 border-[var(--border-subtle)] text-[var(--text-secondary)] hover:bg-white/10'}"
      >
        <div class="text-xs font-semibold">AgX (工业级无偏色)</div>
        <div class="text-[10px] text-[var(--text-muted)] mt-0.5">高光柔和滚降，保留纯色</div>
      </button>

      <button
        onclick={() => onChangeTonemapAlgorithm("Reinhard")}
        class="p-2 rounded-lg border text-left transition-all {tonemapAlgorithm === 'Reinhard' ? 'bg-purple-500/10 border-purple-500/40 text-purple-300' : 'bg-white/5 border-[var(--border-subtle)] text-[var(--text-secondary)] hover:bg-white/10'}"
      >
        <div class="text-xs font-semibold">Reinhard</div>
        <div class="text-[10px] text-[var(--text-muted)] mt-0.5">经典公式，高对比度</div>
      </button>

      <button
        onclick={() => onChangeTonemapAlgorithm("Linear")}
        class="p-2 rounded-lg border text-left transition-all {tonemapAlgorithm === 'Linear' ? 'bg-purple-500/10 border-purple-500/40 text-purple-300' : 'bg-white/5 border-[var(--border-subtle)] text-[var(--text-secondary)] hover:bg-white/10'}"
      >
        <div class="text-xs font-semibold">Linear (朴素截断)</div>
        <div class="text-[10px] text-[var(--text-muted)] mt-0.5">直接饱和截断，适合基准调试</div>
      </button>
    </div>
  </div>
</div>
