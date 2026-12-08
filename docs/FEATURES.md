# GameShot 产品功能清单与演进路线图 📋✨

本文档作为 **GameShot 桌面应用的产品需求规格（PRD）与功能演进单一事实来源（Single Source of Truth）**。
标识当前实现状态：`[x]` 已实现并纳入测试，`[ ]` 规划中或暂未启用。

---

## 🎨 一、 UI 现代化与多主题架构系统

- [x] **视觉设计语言与现代美学**
  - [x] **现代亚克力/毛玻璃质感**：基于 Tailwind CSS v4 与 CSS `backdrop-filter: blur()` 构建分层卡片与顶栏；
  - [x] **微交互与动效**：悬浮缩放、面板淡入 (`animate-fade-in`)、自动收起的 Toast 通知 (`animate-toast-in`)；
  - [x] **精致矢量图标**：全界面集成 `lucide-svelte`；
  - [x] **自定义现代化标题栏**：无边框窗口拖拽、实时 HDR/SDR 硬件与白点状态胶囊、最小化/关闭按钮。

- [x] **可扩展多主题引擎 (Theme Engine)**
  - [x] 基于 CSS Design Tokens (`html[data-theme="..."]`) 与 `@custom-variant dark` 构建，彻底杜绝布尔值硬编码；
  - [x] 内置主题：`dark`、`light`、`system`、`cyberpunk`、`nord`；
  - [x] 主题偏好持久化至本地 `config.json`。

---

## 📸 二、 核心截图引擎 (Capture Engine)

- [x] **底层显存直取 (DXGI DDA)**
  - [x] 穿透全屏独占与无边框窗口游戏，支持多显卡自适应与跟随前台窗口所在显示器；
  - [x] 自动释放交互桌面句柄 (`CloseDesktop`)，并在极端异常下无缝回退到多屏 GDI 兜底；
  - [x] 静止画面复用 GPU 暂存纹理，避免等待超时卡顿。
- [x] **色彩空间自适应与 Ultra HDR v1**
  - [x] **HDR 物理识别与白点读取**：读取 `DISPLAYCONFIG_SDR_WHITE_LEVEL` 归一化 scRGB 亮度；
  - [x] **AgX 色调映射**：内置 Inset/Outset 矩阵与平滑高光肩部曲线，Rayon 多线程并行计算；
  - [x] **Ultra HDR v1 单文件增益图**：完整生成主图 GContainer XMP + `APP2 MPF` 偏移索引表 + 自携带 `hdrgm` XMP 的半分辨率增益图；
  - [x] **SDR 极速直出**：自动跳过色调映射，支持快速 PNG (`CompressionType::Fast`) 与 JPEG。
- [ ] **扩展 HDR 容器格式**
  - [ ] 10-bit AV1 HDR (`.avif`) 编码器（UI 已预留禁用占位，后续接入）；
  - [ ] Windows 原生 WIC JPEG XR (`.jxr`) 编码器（UI 已预留禁用占位，后续接入）。
- [x] **零焦点前台快门反馈**
  - [x] 多显示器适配的 `WS_EX_NOACTIVATE | WS_EX_TRANSPARENT` 微光闪烁窗口（股票白色画刷，无悬空句柄）；
  - [x] WinMM 异步机械快门音效，支持 0%~100% 实时音量缩放。

---

## 🎮 三、 统一触发与输入设备生态 (Input & Devices)

- [x] **物理按键底层嗅探 (RawInput HID + HidP + Gilrs)**
  - [x] 全局后台监听（`RIDEV_INPUTSINK`），按设备 `hDevice` 隔离状态；
  - [x] 兼容 USB/GIP (`Byte #12: 0x08`) 与蓝牙 Consumer Usage (`0x0C / 0x00B2`) 的 Xbox Share 键；
  - [x] 基于 Gilrs 的多手柄独立状态机，支持 `LB + RB` 等组合按键联动与实时设备插拔状态同步；
  - [x] 原子缓存驱动的 `WH_KEYBOARD_LL` 全局键盘钩子（不拦截单键游戏输入）与带修饰键组合的 `RegisterHotKey` 双轨监听。
- [x] **统一快捷键多态录制**
  - [x] 单入口录制状态机（以后端 `InputSniffer` 为单一事实来源，按 `Esc` 安全取消）；
  - [x] 键盘与手柄统一建模为 `TriggerKey::Keyboard` 与 `TriggerKey::Gamepad`。
- [x] **系统 Game Bar 共存管理**
  - [x] 提供“打开 Windows 捕获设置 (`ms-settings:gaming-gamedvr`)”引导；
  - [x] 提供用户显式点击授权的 `HKCU` GameDVR 开关与手动恢复入口（不触发强制重启）。

---

## 🖼️ 四、 相册图库与高度可配置设置中心

- [x] **持久化相册与原生大图预览**
  - [x] 自动扫描截图目录（兼容平铺、按月、按游戏子目录）并配对展示 `_SDR` 伴随文件；
  - [x] 通过安全路径校验的 `gameshot://` 与 `gameshot-thumb://` 协议展示原分辨率预览与缩略图缓存。
- [x] **存储与命名规则**
  - [x] Win11 原生 COM (`IFileOpenDialog`) 文件夹选择器与一键打开截图/日志目录；
  - [x] 支持 `Flat` / `Month` / `Game` 三种目录归档（最低权限 `PROCESS_QUERY_LIMITED_INFORMATION` 兼容反作弊游戏）；
  - [x] 支持 `{game}` / `{date}` / `{time}` / `{timestamp}` / `{seq}` / `{hdr}` 模版及同秒连拍重名自动避让。
- [x] **系统托盘与自启动**
  - [x] 关闭窗口可选隐藏至托盘并修剪工作集内存；
  - [x] 开机自启与 `--silent` 静默后台启动。
