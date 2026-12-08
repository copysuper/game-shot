//! 快捷键录制状态（以 Rust InputSniffer 为主，兼顾前台窗口 IME 兼容兜底与组合键实时反馈）

import type { TriggerKey } from "$lib/api/types";
import { cancelRecordingShortcut, startRecordingShortcut } from "$lib/api/input";

const DOM_CODE_MAP: Record<string, string> = {
  PrintScreen: "PrintScreen",
  Pause: "Pause",
  ScrollLock: "ScrollLock",
  CapsLock: "CapsLock",
  NumLock: "NumLock",
  ContextMenu: "Apps",
  Insert: "Insert",
  Delete: "Delete",
  Home: "Home",
  End: "End",
  PageUp: "PageUp",
  PageDown: "PageDown",
  ArrowLeft: "ArrowLeft",
  ArrowUp: "ArrowUp",
  ArrowRight: "ArrowRight",
  ArrowDown: "ArrowDown",
  Space: "Space",
  Enter: "Enter",
  NumpadEnter: "Enter",
  Tab: "Tab",
  Backspace: "Backspace",
  NumpadMultiply: "NumMultiply",
  NumpadAdd: "NumAdd",
  NumpadSubtract: "NumSubtract",
  NumpadDecimal: "NumDecimal",
  NumpadDivide: "NumDivide",
  Semicolon: ";",
  Equal: "=",
  Comma: ",",
  Minus: "-",
  Period: ".",
  Slash: "/",
  Backquote: "`",
  BracketLeft: "[",
  Backslash: "\\",
  BracketRight: "]",
  Quote: "'",
  IntlBackslash: "Oem102",
};

/**
 * 优先按物理扫描码 (`e.code`) 将 DOM KeyboardEvent 映射为与 Rust `mapping.rs` 100% 对齐的键名，
 * 避免中文输入法激活时 `e.key === "Process"` 导致无法录制。
 */
function normalizeDomKey(e: KeyboardEvent): string | null {
  const code = e.code;
  if (code) {
    if (DOM_CODE_MAP[code]) return DOM_CODE_MAP[code];
    if (code.startsWith("Key") && code.length === 4) {
      return code.slice(3).toUpperCase();
    }
    if (code.startsWith("Digit") && code.length === 6) {
      return code.slice(5);
    }
    if (code.startsWith("Numpad") && /^Numpad\d$/.test(code)) {
      return `Num${code.slice(6)}`;
    }
    if (/^F\d{1,2}$/.test(code)) {
      const fNum = Number(code.slice(1));
      if (fNum >= 1 && fNum <= 24) return code;
    }
  }

  const key = e.key;
  if (!key || key === "Process" || key === "Unidentified") return null;
  if (/^F\d{1,2}$/.test(key)) return key;
  if (key === " ") return "Space";
  if (key.length === 1) return key.toUpperCase();
  if (DOM_CODE_MAP[key]) return DOM_CODE_MAP[key];
  return null;
}

export class ShortcutRecorderState {
  isRecording = $state(false);
  recordingStatusText = $state("");

  async start() {
    this.isRecording = true;
    this.recordingStatusText = "请按下手柄按键或键盘快捷键 (按 Esc 取消)...";
    try {
      await startRecordingShortcut();
    } catch (err) {
      this.isRecording = false;
      this.recordingStatusText = `开启录制失败: ${err}`;
      console.error("开启录制失败:", err);
    }
  }

  async cancel(notifyBackend = true) {
    this.isRecording = false;
    this.recordingStatusText = "已取消快捷键录制";
    if (notifyBackend) {
      try {
        await cancelRecordingShortcut();
      } catch (err) {
        console.error("取消录制失败:", err);
      }
    }
  }

  finish(trigger?: TriggerKey) {
    this.isRecording = false;
    if (trigger) {
      const name = trigger.type === "Keyboard" ? trigger.value : trigger.value.name;
      this.recordingStatusText = `已成功录制快捷键: ${name}`;
    } else {
      this.recordingStatusText = "已完成录制";
    }
  }

  handleKeyDown(e: KeyboardEvent, onRecorded: (trigger: TriggerKey) => void) {
    if (!this.isRecording) return;
    e.preventDefault();
    e.stopPropagation();

    // 单独按下 Esc（无修饰键）直接取消录制
    if (
      (e.key === "Escape" || e.code === "Escape") &&
      !e.ctrlKey &&
      !e.altKey &&
      !e.shiftKey &&
      !e.metaKey
    ) {
      void this.cancel(true);
      return;
    }

    // 仅修饰键按下时实时反馈正在按住的组合前缀，不提前结束录制
    if (
      ["Control", "Shift", "Alt", "Meta"].includes(e.key) ||
      [
        "ControlLeft",
        "ControlRight",
        "ShiftLeft",
        "ShiftRight",
        "AltLeft",
        "AltRight",
        "MetaLeft",
        "MetaRight",
      ].includes(e.code)
    ) {
      const activeMods: string[] = [];
      if (e.ctrlKey) activeMods.push("Ctrl");
      if (e.altKey) activeMods.push("Alt");
      if (e.shiftKey) activeMods.push("Shift");
      if (e.metaKey) activeMods.push("Win");
      if (activeMods.length > 0) {
        this.recordingStatusText = `正在录制组合键: ${activeMods.join(" + ")} + ...`;
      }
      return;
    }

    const primaryKey = normalizeDomKey(e);
    if (!primaryKey) return;

    const parts: string[] = [];
    if (e.ctrlKey) parts.push("Ctrl");
    if (e.altKey) parts.push("Alt");
    if (e.shiftKey) parts.push("Shift");
    if (e.metaKey) parts.push("Win");
    parts.push(primaryKey);
    const combo = parts.join("+");

    const trigger: TriggerKey = { type: "Keyboard", value: combo };
    this.finish(trigger);
    cancelRecordingShortcut().catch(() => {});
    onRecorded(trigger);
  }

  handleKeyUp(e: KeyboardEvent, onRecorded: (trigger: TriggerKey) => void) {
    if (!this.isRecording) return;
    if (e.key === "PrintScreen" || e.code === "PrintScreen") {
      this.handleKeyDown(e, onRecorded);
    }
  }
}

export const shortcutRecorder = new ShortcutRecorderState();
