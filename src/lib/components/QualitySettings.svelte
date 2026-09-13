<script lang="ts">
  import type { SdrFormat, HdrFormat, HdrSaveStrategy, TonemapAlgorithm } from "$lib/api/types";
  import { Image, Sliders, SunMedium, Layers, Sparkles, Zap } from "lucide-svelte";

  let {
    sdrFormat,
    hdrFormat = "Jxr",
    quality,
    hdrStrategy,
    tonemapAlgorithm,
    onChangeSdrFormat,
    onChangeHdrFormat,
    onChangeQuality,
    onChangeHdrStrategy,
    onChangeTonemapAlgorithm
  }: {
    sdrFormat: SdrFormat;
    hdrFormat?: HdrFormat;
    quality: number;
    hdrStrategy: HdrSaveStrategy;
    tonemapAlgorithm: TonemapAlgorithm;
    onChangeSdrFormat: (format: SdrFormat) => void;
    onChangeHdrFormat: (format: HdrFormat) => void;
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
          class="px-2 py-1.5 rounded-md text-xs font-medium border text-center transition-all cursor-pointer {sdrFormat === 'Png' ? 'tag-sky font-semibold shadow-sm' : 'interactive-chip'}"
        >
          PNG (无损)
        </button>
        <button
          onclick={() => onChangeSdrFormat("Jpeg")}
          class="px-2 py-1.5 rounded-md text-xs font-medium border text-center transition-all cursor-pointer {sdrFormat === 'Jpeg' ? 'tag-sky font-semibold shadow-sm' : 'interactive-chip'}"
        >
          JPEG
        </button>
        <button
          onclick={() => onChangeSdrFormat("Avif8")}
          class="px-2 py-1.5 rounded-md text-xs font-medium border text-center transition-all cursor-pointer {sdrFormat === 'Avif8' ? 'tag-sky font-semibold shadow-sm' : 'interactive-chip'}"
        >
          AVIF 8-bit
        </button>
      </div>
    </div>

    <!-- 压缩质量滑块 (针对 JPEG / AVIF) -->
    <div class="space-y-1.5">
      <div class="flex items-center justify-between">
        <label for="quality-slider" class="text-[11px] font-medium text-[var(--text-secondary)]">画质压缩系数 (Quality)</label>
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
    </div>
  </div>

  <!-- HDR 原图格式与留存策略选项 -->
  <div class="space-y-3 pt-1 border-t border-[var(--border-subtle)]">
    <!-- HDR 编码格式选择 -->
    <div class="space-y-1.5">
      <div class="flex items-center justify-between">
        <div class="text-[11px] font-medium text-[var(--text-secondary)] flex items-center space-x-1.5">
          <Zap size={13} class="text-amber-500 dark:text-amber-400" />
          <span>HDR 原图存储格式 (HDR Format)</span>
        </div>
        <span class="text-[10px] text-[var(--text-muted)]">在 HDR 显示模式下捕获时生效</span>
      </div>
      <div class="grid grid-cols-2 gap-2">
        <button
          onclick={() => onChangeHdrFormat("Jxr")}
          class="p-2.5 rounded-lg border text-left transition-all cursor-pointer {hdrFormat === 'Jxr' ? 'tag-amber shadow-sm' : 'interactive-chip'}"
        >
          <div class="text-xs font-semibold flex items-center justify-between">
            <span>JPEG XR (.jxr)</span>
            <span class="text-[9px] px-1 rounded tag-amber font-medium">推荐 · 对标 Game Bar</span>
          </div>
          <div class="text-[10px] opacity-80 mt-1">
            Windows 11 原生硬件 SIMD 瞬发编码 (~15ms)，系统照片库即开即看
          </div>
        </button>

        <button
          onclick={() => onChangeHdrFormat("Avif")}
          class="p-2.5 rounded-lg border text-left transition-all cursor-pointer {hdrFormat === 'Avif' ? 'tag-amber shadow-sm' : 'interactive-chip'}"
        >
          <div class="text-xs font-semibold flex items-center justify-between">
            <span>AVIF HDR10 (.avif)</span>
            <span class="text-[9px] px-1 rounded tag-sky font-medium">Web 跨平台</span>
          </div>
          <div class="text-[10px] opacity-80 mt-1">
            10-bit Rec.2020 PQ 广色域，现代浏览器与主流设计工具兼容
          </div>
        </button>
      </div>
    </div>

    <!-- HDR 留存策略 -->
    <div class="space-y-1.5">
      <div class="text-[11px] font-medium text-[var(--text-secondary)] flex items-center space-x-1.5">
        <SunMedium size={13} class="text-amber-500 dark:text-amber-400" />
        <span>HDR 模式留存偏好策略</span>
      </div>
      <div class="grid grid-cols-3 gap-2">
        <button
          onclick={() => onChangeHdrStrategy("DualTrack")}
          class="p-2.5 rounded-lg border text-left transition-all cursor-pointer {hdrStrategy === 'DualTrack' ? 'tag-amber shadow-sm' : 'interactive-chip'}"
        >
          <div class="text-xs font-semibold flex items-center justify-between">
            <span>双轨保存</span>
            <span class="text-[9px] px-1 rounded tag-amber font-medium">推荐</span>
          </div>
          <div class="text-[10px] opacity-80 mt-1">
            同时保存 HDR 原图 ({hdrFormat === 'Jxr' ? '.jxr' : '.avif'}) + SDR 预览图
          </div>
        </button>

        <button
          onclick={() => onChangeHdrStrategy("HdrOnly")}
          class="p-2.5 rounded-lg border text-left transition-all cursor-pointer {hdrStrategy === 'HdrOnly' ? 'tag-amber shadow-sm' : 'interactive-chip'}"
        >
          <div class="text-xs font-semibold">仅保存 HDR 原图</div>
          <div class="text-[10px] opacity-80 mt-1">
            保留高光原盘 ({hdrFormat === 'Jxr' ? '.jxr' : '.avif'})，节省硬盘占用
          </div>
        </button>

        <button
          onclick={() => onChangeHdrStrategy("SdrOnly")}
          class="p-2.5 rounded-lg border text-left transition-all cursor-pointer {hdrStrategy === 'SdrOnly' ? 'tag-amber shadow-sm' : 'interactive-chip'}"
        >
          <div class="text-xs font-semibold">仅保存 SDR</div>
          <div class="text-[10px] opacity-80 mt-1">
            色调映射为标准动态范围，方便普通显示器直发
          </div>
        </button>
      </div>
    </div>
  </div>

  <!-- 色调映射算法 -->
  <div class="space-y-1.5 pt-1">
    <div class="flex items-center justify-between">
      <div class="text-[11px] font-medium text-[var(--text-secondary)] flex items-center space-x-1.5">
        <Sparkles size={13} class="text-purple-500 dark:text-purple-400" />
        <span>HDR &rarr; SDR 色调映射算法</span>
      </div>
      <span class="text-[10px] text-[var(--text-muted)]">3A 游戏工业级色彩映射与白点保真</span>
    </div>
    <div class="grid grid-cols-3 gap-2">
      <button
        onclick={() => onChangeTonemapAlgorithm("GameBar")}
        class="p-2.5 rounded-lg border text-left transition-all cursor-pointer {tonemapAlgorithm === 'GameBar' ? 'tag-purple shadow-sm' : 'interactive-chip'}"
      >
        <div class="text-xs font-semibold flex items-center justify-between">
          <span>GameBar (原生对标)</span>
          <span class="text-[9px] px-1 rounded tag-purple font-medium">强烈推荐</span>
        </div>
        <div class="text-[10px] opacity-80 mt-1">微软摄影色调映射，零过曝，深邃通透暗部</div>
      </button>

      <button
        onclick={() => onChangeTonemapAlgorithm("Dice")}
        class="p-2.5 rounded-lg border text-left transition-all cursor-pointer {tonemapAlgorithm === 'Dice' ? 'tag-purple shadow-sm' : 'interactive-chip'}"
      >
        <div class="text-xs font-semibold flex items-center justify-between">
          <span>DICE (寒霜引擎)</span>
          <span class="text-[9px] px-1 rounded tag-purple font-medium">3A工业</span>
        </div>
        <div class="text-[10px] opacity-80 mt-1">SDR 标定纸白直通，软肩高光保真</div>
      </button>

      <button
        onclick={() => onChangeTonemapAlgorithm("Bt2408")}
        class="p-2.5 rounded-lg border text-left transition-all cursor-pointer {tonemapAlgorithm === 'Bt2408' ? 'tag-purple shadow-sm' : 'interactive-chip'}"
      >
        <div class="text-xs font-semibold">ITU-R BT.2408</div>
        <div class="text-[10px] opacity-80 mt-1">国际电信联盟电视广播级 MaxRGB 标准</div>
      </button>

      <button
        onclick={() => onChangeTonemapAlgorithm("Aces")}
        class="p-2.5 rounded-lg border text-left transition-all cursor-pointer {tonemapAlgorithm === 'Aces' ? 'tag-purple shadow-sm' : 'interactive-chip'}"
      >
        <div class="text-xs font-semibold">ACES Filmic</div>
        <div class="text-[10px] opacity-80 mt-1">好莱坞电影工业胶片质感，高反差层次</div>
      </button>

      <button
        onclick={() => onChangeTonemapAlgorithm("AgX")}
        class="p-2 rounded-lg border text-left transition-all cursor-pointer {tonemapAlgorithm === 'AgX' ? 'tag-purple shadow-sm' : 'interactive-chip'}"
      >
        <div class="text-xs font-semibold">AgX (柔和高光)</div>
        <div class="text-[10px] opacity-80 mt-0.5">Blender 对数高光滚降拟合</div>
      </button>

      <button
        onclick={() => onChangeTonemapAlgorithm("Reinhard")}
        class="p-2 rounded-lg border text-left transition-all cursor-pointer {tonemapAlgorithm === 'Reinhard' ? 'tag-purple shadow-sm' : 'interactive-chip'}"
      >
        <div class="text-xs font-semibold">Reinhard</div>
        <div class="text-[10px] opacity-80 mt-0.5">经典有理曲线，高对比度</div>
      </button>

      <button
        onclick={() => onChangeTonemapAlgorithm("Linear")}
        class="p-2 rounded-lg border text-left transition-all cursor-pointer {tonemapAlgorithm === 'Linear' ? 'tag-purple shadow-sm' : 'interactive-chip'}"
      >
        <div class="text-xs font-semibold">Linear (朴素截断)</div>
        <div class="text-[10px] opacity-80 mt-0.5">硬截断基准调试</div>
      </button>
    </div>
  </div>
</div>
