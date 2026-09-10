# GameShot (游戏快门) 📸🎮

高保真、手柄原生支持的 PC 游戏截图利器。专为游戏玩家打造，支持手柄原生截图键、DXGI 桌面复制 API (FP16 scRGB) 无损截图与 HDR AVIF / PNG 极速编码。

基于 **Tauri 2.x + Rust + Svelte 5 + Tailwind CSS v4** 构建。

## ✨ 特性路线图

- [x] **手柄物理截图键原生捕获** (绕过并接管 Windows Game Bar)
- [ ] **DXGI DDA 硬件级截图** (零拷贝 GPU 抓屏，原生支持 FP16 scRGB HDR 宽色域)
- [ ] **ACES Filmic 色调映射 & 10-bit HDR AVIF/PNG 编码**
- [ ] **零侵入悬浮快门反馈** (DirectX 顶层微型 OSD 闪烁与快门音效)
- [ ] **现代相册画廊** (Svelte 5 响应式时间线浏览与大图对比)

## 🛠️ 本地开发

```bash
# 安装依赖
pnpm install

# 运行手柄截图键沙盒测试
pnpm test:share

# 启动 Tauri 开发模式
pnpm tauri dev
```
