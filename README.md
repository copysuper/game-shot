# GameShot (游戏快门) 📸🎮

高保真、手柄原生支持的 PC 游戏截图利器。专为游戏玩家打造，支持 Xbox Share 物理按键与手柄组合键捕获、DXGI Desktop Duplication (FP16 scRGB) 显存直取、AgX 色调映射以及 ISO 21496-1 Ultra HDR 单文件增益图编码。

基于 **Tauri 2.x + Rust + Svelte 5 + Tailwind CSS v4** 构建。

## ✨ 核心特性

详细功能规划与状态请参阅：👉 [**完整产品功能清单与演进路线图 (docs/FEATURES.md)**](docs/FEATURES.md)

- [x] **手柄物理按键与多键联动捕获** (Win32 RawInput + `HidP_GetUsages` 兼容 USB/蓝牙 Xbox Share 键 + Gilrs 手柄组合键)
- [x] **DXGI DDA 显存直取** (自动跟随前台游戏所在显示器，自适应 HDR FP16 scRGB 与 SDR 模式，并读取系统 SDR 白点亮度)
- [x] **Ultra HDR v1 + AgX 高保真管线** (MPF APP2 + 独立 `hdrgm` 增益图，支持“双轨保存 / 仅 HDR / 仅 SDR”)
- [x] **SDR 极速直出管线** (未开启 HDR 时跳过色调映射，Rayon 并行重排 + 快速 PNG / JPEG 编码)
- [x] **零焦点前台快门反馈** (Win32 `WS_EX_NOACTIVATE` 穿透微光 OSD + 可调音量机械快门音效)
- [x] **现代化多主题 UI 与持久化相册** (Tailwind CSS v4 Design Tokens + 4 套内置主题 + `gameshot://` 原图预览协议)

## 🛠️ 本地开发与验证

```powershell
# 安装前端依赖
pnpm install

# 运行前端类型检查与构建
pnpm check
pnpm build

# 运行 Rust Workspace 全量单元测试
pnpm test:rust

# 运行独立底层驱动 CLI 工具
cargo run --manifest-path src-tauri/Cargo.toml -p gameshot-capture --example capture_cli
cargo run --manifest-path src-tauri/Cargo.toml -p gameshot-input --example sniffer_cli

# 启动 Tauri 桌面端开发环境
pnpm tauri dev
```
