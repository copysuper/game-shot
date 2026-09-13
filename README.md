# GameShot (游戏快门) 📸🎮

高保真、手柄原生支持的 PC 游戏截图利器。专为游戏玩家打造，支持手柄原生截图键、DXGI 桌面复制 API (FP16 scRGB) 无损截图与 HDR AVIF / PNG 极速编码。

基于 **Tauri 2.x + Rust + Svelte 5 + Tailwind CSS v4** 构建。

## ✨ 核心特性与功能清单

详细功能规划与实时进展请参阅：👉 [**完整产品功能清单与演进路线图 (docs/FEATURES.md)**](docs/FEATURES.md)

- [x] **手柄物理截图键原生捕获** (Win32 RawInput 后台直连，精准支持 Xbox Share 键)
- [x] **DXGI DDA 显存直取** (前台感知延迟 < 0.4ms，自动适配 HDR FP16 scRGB 与 SDR 模式)
- [x] **双轨高动态图像引擎** (10-bit 真 HDR AVIF 编码 + 工业级 AgX 色调映射 SDR 预览)
- [x] **SDR 极速直出管线** (未开启 HDR 时完全跳过数学运算，毫秒级快速落盘)
- [x] **零焦点前台快门微光** (Win32 WS_EX_NOACTIVATE 穿透 OSD 与 2.5ms 异步音效)
- [ ] **现代化高颜值 UI** (Tailwind CSS v4 + 毛玻璃质感 + 浅色/深色主题无缝切换)
- [ ] **现代相册画廊与对比器** (Svelte 5 响应式时间线浏览、大图缩放与 HDR 信息面板)
- [ ] **手柄按键学习与设置中心** (交互式按键映射、开机自启、系统托盘管理)

## 🛠️ 本地开发

```bash
# 安装前端依赖
pnpm install

# 运行全链路性能基准评测沙盒
cargo run --manifest-path src-tauri/Cargo.toml --bin test_pipeline_e2e

# 启动 Tauri 桌面端开发环境
pnpm tauri dev
```
