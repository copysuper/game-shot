//! 键盘按键与快捷键录制状态机

import type { TriggerKey } from "$lib/api/types";
import { cancelRecordingShortcut } from "$lib/api/input";

export class ShortcutRecorderState {
  isRecording = $state(false);
  recordingStatusText = $state("");

  start() {
    this.isRecording = true;
    this.recordingStatusText = "请按下键盘或手柄按键...";
  }

  cancel() {
    this.isRecording = false;
    this.recordingStatusText = "已取消快捷键录制";
    cancelRecordingShortcut().catch((err) => {
      console.error("取消录制失败:", err);
    });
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

    // 如果按下单独的 Escape 键 (无修饰键)，取消录制
    if (e.key === "Escape" && !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey) {
      this.cancel();
      return;
    }

    // 单独修饰键不结束录制，动态提示组合中
    if (["Control", "Shift", "Alt", "Meta"].includes(e.key)) {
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

    let primaryKey = "";
    if (e.key.startsWith("F") && !isNaN(Number(e.key.slice(1)))) {
      primaryKey = e.key; // F1 ~ F24
    } else if (e.key === "PrintScreen" || e.code === "PrintScreen") {
      primaryKey = "PrintScreen";
    } else if (e.key === " " || e.code === "Space") {
      primaryKey = "Space";
    } else if (e.key === "Enter") {
      primaryKey = "Enter";
    } else if (e.key === "Tab") {
      primaryKey = "Tab";
    } else if (e.key === "Backspace") {
      primaryKey = "Backspace";
    } else if (e.key === "Delete") {
      primaryKey = "Delete";
    } else if (e.key === "Insert") {
      primaryKey = "Insert";
    } else if (e.key === "Home") {
      primaryKey = "Home";
    } else if (e.key === "End") {
      primaryKey = "End";
    } else if (e.key === "PageUp") {
      primaryKey = "PageUp";
    } else if (e.key === "PageDown") {
      primaryKey = "PageDown";
    } else if (e.key.length === 1) {
      primaryKey = e.key.toUpperCase();
    } else {
      primaryKey = e.key;
    }

    if (primaryKey) {
      const parts: string[] = [];
      if (e.ctrlKey) parts.push("Ctrl");
      if (e.altKey) parts.push("Alt");
      if (e.shiftKey) parts.push("Shift");
      if (e.metaKey) parts.push("Win");
      parts.push(primaryKey);
      const combo = parts.join("+");

      const newTrigger: TriggerKey = { type: "Keyboard", value: combo };
      this.isRecording = false;
      this.recordingStatusText = `已成功录制快捷键: ${combo}`;
      cancelRecordingShortcut().catch(() => {});
      onRecorded(newTrigger);
    }
  }

  handleKeyUp(e: KeyboardEvent, onRecorded: (trigger: TriggerKey) => void) {
    if (!this.isRecording) return;
    // Chromium 在 Windows 下对 PrintScreen 仅发送 keyup
    if (e.key === "PrintScreen" || e.code === "PrintScreen") {
      this.handleKeyDown(e, onRecorded);
    }
  }
}

export const shortcutRecorder = new ShortcutRecorderState();
