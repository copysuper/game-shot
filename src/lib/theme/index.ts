//! 可扩展多主题管理引擎 (Extensible Theme Engine)
//! 基于 CSS Design Tokens，严禁布尔值 is_dark 硬编码

export interface ThemeOption {
  id: string;
  name: string;
  description: string;
  badgeColor: string;
  icon: string;
}

export const AVAILABLE_THEMES: ThemeOption[] = [
  {
    id: "dark",
    name: "深色沉浸 (Dark)",
    description: "纯黑/深灰极客质感，针对 OLED 与电竞高刷屏调优，夜间柔和护眼",
    badgeColor: "#0284c7",
    icon: "Moon",
  },
  {
    id: "light",
    name: "高级透白 (Light)",
    description: "干净通透、呼吸感强的高级白灰，高对比度抗疲劳",
    badgeColor: "#f59e0b",
    icon: "Sun",
  },
  {
    id: "system",
    name: "跟随系统 (System Auto)",
    description: "自动监听 Windows 系统深浅偏好并无缝自适应切换",
    badgeColor: "#8b5cf6",
    icon: "Monitor",
  },
  {
    id: "cyberpunk",
    name: "赛博霓虹 (Cyberpunk)",
    description: "荧光粉紫高对比度，赛博朋克 2077 极客暗夜美学",
    badgeColor: "#ec4899",
    icon: "Zap",
  },
  {
    id: "nord",
    name: "北欧极光 (Nord)",
    description: "极地冷色系冷杉与冰蓝调，低饱和度高雅极简",
    badgeColor: "#88c0d0",
    icon: "Compass",
  },
];

class ThemeManager {
  // 当前配置的主题 ID ("dark", "light", "system", ...)
  configuredTheme: string = "dark";

  init(initialTheme: string = "dark") {
    this.configuredTheme = initialTheme;
    this.applyTheme(initialTheme);

    // 监听系统深浅色偏好变动 (当配置为 system 时自适应)
    if (typeof window !== "undefined") {
      const media = window.matchMedia("(prefers-color-scheme: dark)");
      media.addEventListener("change", () => {
        if (this.configuredTheme === "system") {
          this.applyTheme("system");
        }
      });
    }
  }

  setTheme(themeId: string) {
    this.configuredTheme = themeId;
    this.applyTheme(themeId);
  }

  private applyTheme(themeId: string) {
    if (typeof document === "undefined") return;

    let effectiveTheme = themeId;
    if (themeId === "system") {
      const prefersDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
      effectiveTheme = prefersDark ? "dark" : "light";
    }

    document.documentElement.dataset.theme = effectiveTheme;
  }
}

export const themeManager = new ThemeManager();
