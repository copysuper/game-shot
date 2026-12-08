<script lang="ts">
  import { FileText, Tag, Sparkles } from "lucide-svelte";

  const DEFAULT_TEMPLATE = "{game}_{date}_{time}_{hdr}";

  let {
    template,
    previewExtension = "png",
    hdrExtension = "jpg",
    onChangeTemplate
  }: {
    template: string;
    previewExtension?: string;
    hdrExtension?: string;
    onChangeTemplate: (newTemplate: string) => void;
  } = $props();

  const TOKENS = [
    { token: "{game}", label: "前台游戏名", desc: "如 Cyberpunk2077" },
    { token: "{date}", label: "年月日", desc: "如 20261208" },
    { token: "{time}", label: "时分秒", desc: "如 201832" },
    { token: "{timestamp}", label: "毫秒时间戳", desc: "如 1757739870123" },
    { token: "{seq}", label: "序号", desc: "如 001" },
    { token: "{hdr}", label: "HDR 标记", desc: "HDR 时替换为 HDR，SDR 时自动隐藏并清理多余分隔符" },
  ];

  function isSeparator(ch: string | undefined): boolean {
    return ch === "_" || ch === "-" || ch === "." || ch === " ";
  }

  function applyHdrPlaceholder(tmpl: string, isHdr: boolean): string {
    if (isHdr) {
      return tmpl.replaceAll("{hdr}", "HDR");
    }
    const token = "{hdr}";
    let out = "";
    let rest = tmpl;
    while (true) {
      const idx = rest.indexOf(token);
      if (idx === -1) break;
      out += rest.slice(0, idx);
      const after = rest.slice(idx + token.length);
      const prevSep = out.length > 0 && isSeparator(out[out.length - 1]);
      const nextChar = after[0];
      const nextSep = isSeparator(nextChar);

      if (prevSep && (after.length === 0 || nextSep)) {
        out = out.slice(0, -1);
        rest = after;
      } else if (out.length === 0 && nextSep) {
        rest = after.slice(1);
      } else {
        rest = after;
      }
    }
    return out + rest;
  }

  function renderSample(tmpl: string, isHdr: boolean, ext: string): string {
    let s = applyHdrPlaceholder(tmpl || DEFAULT_TEMPLATE, isHdr);
    s = s.replaceAll("{game}", "Cyberpunk2077");
    s = s.replaceAll("{date}", "20261208");
    s = s.replaceAll("{time}", "201832");
    s = s.replaceAll("{timestamp}", "1757739870123");
    s = s.replaceAll("{seq}", "001");
    const finalName = s.trim() || "Cyberpunk2077_20261208_201832";
    return `${finalName}.${ext}`;
  }

  function insertToken(tok: string) {
    if (!template.includes(tok)) {
      onChangeTemplate(template + (template.endsWith("_") || template.length === 0 ? "" : "_") + tok);
    }
  }

  let sdrPreviewSample = $derived(renderSample(template, false, previewExtension));
  let hdrPreviewSample = $derived(renderSample(template, true, hdrExtension));
</script>

<div class="glass-panel p-5 space-y-3.5">
  <div>
    <h3 class="font-semibold text-sm text-[var(--text-primary)]">文件名模版 (Filename Templating)</h3>
    <p class="text-xs text-[var(--text-secondary)] mt-0.5">
      自由组合占位符构造截图命名规则，所有占位符均所见即所得（SDR 下自动隐去 {"{hdr}"} 与多余分隔符）。
    </p>
  </div>

  <div class="space-y-1.5">
    <div class="flex items-center space-x-2">
      <div class="flex-1 flex items-center px-3 py-1.5 rounded-md bg-[var(--input-bg)] border border-[var(--border-subtle)]">
        <FileText size={14} class="text-[var(--text-muted)] mr-2 shrink-0" />
        <input
          type="text"
          value={template}
          oninput={(e) => onChangeTemplate((e.target as HTMLInputElement).value)}
          placeholder={DEFAULT_TEMPLATE}
          class="w-full bg-transparent font-mono text-xs text-[var(--text-primary)] focus:outline-none"
        />
      </div>
      <button
        onclick={() => onChangeTemplate(DEFAULT_TEMPLATE)}
        class="interactive-chip px-2.5 py-1.5 rounded-md text-xs font-medium cursor-pointer shrink-0"
      >
        恢复默认
      </button>
    </div>
  </div>

  <div class="space-y-1.5">
    <div class="text-[11px] text-[var(--text-muted)] flex items-center space-x-1">
      <Tag size={11} />
      <span>点击快速追加占位符:</span>
    </div>
    <div class="flex flex-wrap gap-1.5">
      {#each TOKENS as item}
        <button
          onclick={() => insertToken(item.token)}
          title={item.desc}
          class="interactive-chip flex items-center space-x-1 px-2 py-1 rounded text-[11px] font-mono cursor-pointer"
        >
          <span class="text-sky-500 dark:text-sky-400 font-medium">{item.token}</span>
          <span class="text-[10px] text-[var(--text-muted)]">({item.label})</span>
        </button>
      {/each}
    </div>
  </div>

  <div class="p-2.5 rounded-md tag-sky flex flex-wrap items-center justify-between gap-2 text-xs">
    <div class="flex items-center space-x-2 font-medium shrink-0">
      <Sparkles size={13} class="text-sky-500 dark:text-sky-400" />
      <span>实时预览示例:</span>
    </div>
    <div class="flex flex-wrap items-center gap-3 font-mono text-[11px] select-text">
      <span><span class="opacity-70 mr-1">SDR:</span><strong class="font-semibold">{sdrPreviewSample}</strong></span>
      <span><span class="opacity-70 mr-1">HDR:</span><strong class="font-semibold">{hdrPreviewSample}</strong></span>
    </div>
  </div>
</div>
