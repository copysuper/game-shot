<script lang="ts">
  import {
    Camera,
    Gamepad2,
    Sparkles,
    FolderHeart,
    Sliders,
    Monitor,
    CheckCircle2,
  } from "lucide-svelte";
  import { invoke } from "@tauri-apps/api/core";

  let statusMsg = $state("核心引擎就绪");
  let lastTestResult = $state("");

  async function testGreet() {
    try {
      const res = await invoke<string>("greet", { name: "GameShot Player" });
      lastTestResult = res;
    } catch (e) {
      lastTestResult = `调用失败: ${e}`;
    }
  }
</script>

<main class="min-h-screen bg-zinc-950 text-zinc-100 flex flex-col items-center justify-center p-8 selection:bg-amber-500 selection:text-black">
  <!-- Header Card -->
  <div class="w-full max-w-xl bg-zinc-900/60 backdrop-blur-xl border border-zinc-800/80 rounded-3xl p-8 shadow-2xl space-y-6">
    <!-- Title & Status -->
    <div class="flex items-center justify-between">
      <div class="flex items-center gap-3">
        <div class="w-12 h-12 rounded-2xl bg-gradient-to-tr from-amber-500 to-orange-600 flex items-center justify-center shadow-lg shadow-amber-500/20">
          <Camera class="w-6 h-6 text-zinc-950" />
        </div>
        <div>
          <h1 class="text-2xl font-bold tracking-tight bg-gradient-to-r from-white via-zinc-200 to-zinc-400 bg-clip-text text-transparent">
            GameShot
          </h1>
          <p class="text-xs text-zinc-400 font-medium">游戏快门 · 高性能游戏真 HDR 捕获工具</p>
        </div>
      </div>
      <span class="inline-flex items-center gap-1.5 px-3 py-1 rounded-full text-xs font-semibold bg-emerald-500/10 text-emerald-400 border border-emerald-500/20">
        <CheckCircle2 class="w-3.5 h-3.5" />
        {statusMsg}
      </span>
    </div>

    <!-- Tech Stack Pill Showcase -->
    <div class="grid grid-cols-3 gap-2.5 pt-2">
      <div class="bg-zinc-800/40 border border-zinc-800/60 rounded-xl p-3 flex flex-col items-center text-center gap-1">
        <Monitor class="w-4 h-4 text-amber-400" />
        <span class="text-xs font-semibold text-zinc-200">DXGI DDA 抓取</span>
        <span class="text-[10px] text-zinc-500">16-bit FP16 scRGB</span>
      </div>
      <div class="bg-zinc-800/40 border border-zinc-800/60 rounded-xl p-3 flex flex-col items-center text-center gap-1">
        <Sparkles class="w-4 h-4 text-orange-400" />
        <span class="text-xs font-semibold text-zinc-200">真 HDR AVIF</span>
        <span class="text-[10px] text-zinc-500">ACES Filmic 色调映射</span>
      </div>
      <div class="bg-zinc-800/40 border border-zinc-800/60 rounded-xl p-3 flex flex-col items-center text-center gap-1">
        <Gamepad2 class="w-4 h-4 text-cyan-400" />
        <span class="text-xs font-semibold text-zinc-200">手柄免重启接管</span>
        <span class="text-[10px] text-zinc-500">物理 Share 键 & 扳机马达</span>
      </div>
    </div>

    <!-- Feasibility Testing Notice -->
    <div class="bg-amber-500/10 border border-amber-500/20 rounded-2xl p-4 text-xs text-amber-300/90 leading-relaxed space-y-1">
      <div class="font-semibold flex items-center gap-1.5 text-amber-400">
        <Sliders class="w-4 h-4" /> 下一阶段：核心引擎可行性验证 (Phase 1)
      </div>
      <p class="text-zinc-400">
        已准备好独立的 CLI 测试沙盒。随后可通过独立的 Rust 脚本逐项验证 DirectX 显存直取、HDR 色彩导出与手柄接管。
      </p>
    </div>

    <!-- Action Button -->
    <div class="pt-2 flex items-center justify-between border-t border-zinc-800/60">
      <button
        onclick={testGreet}
        class="cursor-pointer px-4 py-2 rounded-xl text-xs font-medium bg-zinc-800 hover:bg-zinc-700 text-zinc-200 transition-all active:scale-95 flex items-center gap-1.5"
      >
        <FolderHeart class="w-3.5 h-3.5 text-zinc-400" />
        测试 Tauri IPC 管道通信
      </button>
      {#if lastTestResult}
        <span class="text-xs text-emerald-400 font-mono animate-fade-in">
          {lastTestResult}
        </span>
      {/if}
    </div>
  </div>
</main>
