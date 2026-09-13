<script lang="ts">
  import { FileText, Tag, Sparkles } from "lucide-svelte";

  let {
    template,
    onChangeTemplate
  }: {
    template: string;
    onChangeTemplate: (newTemplate: string) => void;
  } = $props();

  const TOKENS = [
    { token: "{game}", label: "前台游戏名", desc: "如 Cyberpunk2077" },
    { token: "{date}", label: "年月日", desc: "如 20260913" },
    { token: "{time}", label: "时分秒", desc: "如 102430" },
    { token: "{timestamp}", label: "毫秒时间戳", desc: "如 1757739870000" },
    { token: "{seq}", label: "序号", desc: "如 001" },
    { token: "{hdr}", label: "HDR 标记", desc: "HDR 时附加 _HDR" },
  ];

  function insertToken(tok: string) {
    if (!template.includes(tok)) {
      onChangeTemplate(template + (template.endsWith("_") || template.length === 0 ? "" : "_") + tok);
    }
  }

  // 计算实时预览示例
  let previewSample = $derived.by(() => {
    let s = template;
    s = s.replace(/{game}/g, "Cyberpunk2077");
    s = s.replace(/{date}/g, "20260913");
    s = s.replace(/{time}/g, "102430");
    s = s.replace(/{timestamp}/g, "1757739870123");
    s = s.replace(/{seq}/g, "001");
    s = s.replace(/{hdr}/g, "_HDR");
    return s + ".avif";
  });
</script>

<div class="glass-panel p-5 space-y-3.5">
  <div>
    <h3 class="font-semibold text-sm text-[var(--text-primary)]">文件名模版 (Filename Templating)</h3>
    <p class="text-xs text-[var(--text-secondary)] mt-0.5">
      自由组合占位符构造截图命名规则，所见即所得。
    </p>
  </div>

  <!-- 模版输入与重置 -->
  <div class="space-y-1.5">
    <div class="flex items-center space-x-2">
      <div class="flex-1 flex items-center px-3 py-1.5 rounded-md bg-[var(--input-bg)] border border-[var(--border-subtle)]">
        <FileText size={14} class="text-[var(--text-muted)] mr-2 shrink-0" />
        <input
          type="text"
          value={template}
          oninput={(e) => onChangeTemplate((e.target as HTMLInputElement).value)}
          placeholder={`{game}_{date}_{time}{hdr}`}
          class="w-full bg-transparent font-mono text-xs text-[var(--text-primary)] focus:outline-none"
        />
      </div>
      <button
        onclick={() => onChangeTemplate("{game}_{date}_{time}{hdr}")}
        class="px-2.5 py-1.5 rounded-md text-xs font-medium bg-white/5 hover:bg-white/10 text-[var(--text-secondary)] hover:text-[var(--text-primary)] border border-[var(--border-subtle)] transition-colors shrink-0"
      >
        恢复默认
      </button>
    </div>
  </div>

  <!-- 占位符快捷标签池 -->
  <div class="space-y-1.5">
    <div class="text-[11px] text-[var(--text-muted)] flex items-center space-x-1">
      <Tag size={11} />
      <span>点击快速追加占位符:</span>
    </div>
    <div class="flex flex-wrap gap-1.5">
      {#each TOKENS as item}
        <button
          onclick={() => insertToken(item.token)}
          title="{item.desc}"
          class="flex items-center space-x-1 px-2 py-0.8 rounded text-[11px] font-mono bg-white/5 hover:bg-white/10 text-[var(--text-secondary)] hover:text-sky-300 border border-[var(--border-subtle)] transition-colors"
        >
          <span class="text-sky-400 font-medium">{item.token}</span>
          <span class="text-[10px] text-[var(--text-muted)]">({item.label})</span>
        </button>
      {/each}
    </div>
  </div>

  <!-- 实时预览条 -->
  <div class="p-2.5 rounded-md bg-sky-500/10 border border-sky-500/20 flex items-center justify-between text-xs">
    <div class="flex items-center space-x-2 text-sky-400 font-medium">
      <Sparkles size={13} />
      <span>实时预览生成示例:</span>
    </div>
    <div class="font-mono text-sky-300 select-text">
      {previewSample}
    </div>
  </div>
</div>
