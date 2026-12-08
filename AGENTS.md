# AGENTS.md - GameShot 架构规范与 AI 协作准则 🤖📐

本文件是为所有参与本项目的 AI 编程助手（如 Antigravity、Cursor、Claude、Copilot 等）制定的**最高架构、模块拆分与代码执行指南**。
在阅读本项目的任何任务、生成新代码、重构既有模块或执行工程演进时，**必须无条件遵守**本规范。

---

## 🛠️ 1. 核心技术栈认知

* **桌面端与主控外壳**：[Tauri 2.x](https://v2.tauri.app/) + [Rust](https://www.rust-lang.org/)
* **前端视图层**：[Svelte 5](https://svelte.dev/) (强制使用 Runes 响应式语法) + [SvelteKit 2](https://kit.svelte.dev/) (纯静态 SPA 模式)
* **样式系统**：[Tailwind CSS v4](https://tailwindcss.com/) (现代原子化 CSS) + [lucide-svelte](https://lucide.dev/) (图标库)
* **前后端通信**：Tauri IPC 管道（`invoke` 命令调用 + `emit / listen` 双向事件总线）
* **底层驱动体系**：Win32 RawInput (`HID` + `HidP_GetUsages`) + DirectX 11 / DXGI DDA (显存直取) + Ultra HDR v1 (ISO 21496-1 增益图 + AgX 色调映射)

---

## 🏛️ 2. 后端核心架构：Cargo Workspace + 垂直切片双层解耦

本项目拒绝“大平铺水平三层架构”，也拒绝将所有底层硬件驱动与上层业务混杂在单个大包中。
后端架构划分为两层清晰的世界：

1. **底层基础设施与硬件驱动层**：以 **【Cargo Workspace 独立子 Crates】** 形式存在，100% 独立于 Tauri，无窗口依赖，可独立运行单元测试与 CLI；
2. **应用业务领域层**：以 **【垂直切片架构 (Vertical Slice)】** 存在于 Tauri 桌面壳子中，负责将底层硬件能力转化为前端业务接口。

### 2.1 目标工程目录骨架 (Target Workspace Layout)

```text
game-shot/
├── package.json                     # 🌟 前端依赖与工程脚本 (pnpm check / build / tauri / test:rust)
├── src/                             # 🌟 Svelte 5 前端 UI 源码 (Runes + AppState Store + CSS Design Tokens)
│
└── src-tauri/                       # 🌟 Rust Cargo Workspace & Tauri 桌面端集成壳
    ├── Cargo.toml                   # 🌟 工作空间顶层配置 + 集中依赖池 ([workspace.dependencies])
    ├── tauri.conf.json              # Tauri 桌面窗口、CSP 与构建配置
    ├── crates/                      # 🌟 纯系统级基础设施库 (零 Tauri 依赖，可独立测试与 CLI 调试)
    │   ├── gameshot-input/          # 🎮 手柄 RawInput/HidP + Gilrs + 键盘钩子嗅探库
    │   │   ├── Cargo.toml
    │   │   ├── src/
    │   │   └── examples/sniffer_cli.rs
    │   │
    │   └── gameshot-capture/        # 📸 DXGI DDA 显存直取 + AgX + Ultra HDR v1 编码库
    │       ├── Cargo.toml
    │       ├── src/
    │       └── examples/capture_cli.rs
    │
    └── src/
        ├── main.rs                  # 极简系统进程启动入口
        ├── lib.rs                   # 🌟 微内核装配中心 (挂载日志、媒体协议、领域插件与托盘)
        ├── logging.rs               # tracing 双写与单文件大小轮转
        ├── protocol.rs              # gameshot:// 原图与 gameshot-thumb:// 缩略图安全协议
        ├── tray.rs                  # 系统托盘、--silent 自启与窗口生命周期
        └── modules/                 # 🌟 业务领域垂直切片
            ├── capture/             # 📸 截屏调度、防覆盖持久化与磁盘相册扫描
            ├── config/              # ⚙️ JSON 配置持久化与事件总线热更新
            ├── input/               # 🎮 快捷键录制、热键同步与设备状态广播
            └── system/              # 🖥️ Opener 调起、COM 目录选择、自启与内存修剪
```

### 2.2 集中式依赖版本管理规范（Workspace Dependency Inheritance）

*(类比 Java Maven 父工程的 `<dependencyManagement>`)*

为杜绝多 Crate 之间的版本冲突与重复编译，**严禁在子模块的 `Cargo.toml` 中硬编码第三方库版本号**！
必须全部提升到**根目录 `Cargo.toml`** 统一收口：

```toml
# 根目录 Cargo.toml
[workspace]
members = ["src-tauri", "crates/*"]
resolver = "2"

# 🌟 全局依赖池：在此统一锁定版本、特性与本地子模块路径
[workspace.dependencies]
windows = { version = "0.62", features = ["Win32_Foundation", "Win32_UI_Input", "Win32_Graphics_Dxgi", "Win32_Graphics_Direct3D11"] }
gilrs = { version = "0.11", default-features = false, features = ["xinput"] }
ravif = { version = "0.13", default-features = false }
image = "0.25"
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
tokio = { version = "1.40", features = ["full"] }

# 本地子模块映射
gameshot-input = { path = "crates/gameshot-input" }
gameshot-capture = { path = "crates/gameshot-capture" }

[workspace.package]
version = "0.1.0"
edition = "2021"
authors = ["GameShot Team"]
license = "MIT"
```

各子 Crate（如 `crates/gameshot-input/Cargo.toml` 与 `src-tauri/Cargo.toml`）必须无条件使用继承语法：

```toml
# 子模块 Cargo.toml 示例
[package]
name = "gameshot-input"
version.workspace = true
edition.workspace = true

[dependencies]
windows.workspace = true # 👈 一句话继承父级锁定版本，禁止私写版本号！
gilrs.workspace = true
```

---

## 🔌 3. 领域插件化（Tauri Domain Plugins）规约

在 `src-tauri/src/modules/<feature_name>/` 中，各领域通过 TauriPlugin 实现**自产自销**与**权限物理级隔离**：

```rust
// 示例：src-tauri/src/modules/gamepad/mod.rs
use tauri::plugin::{Builder, TauriPlugin};
use tauri::Runtime;
use gameshot_input::GamepadSniffer; // 👈 引入底层驱动 Crate

mod commands;
mod service;
use service::GamepadService;

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    // 1. 实例化自身所需的驱动与 Service
    let sniffer = GamepadSniffer::new();
    let gamepad_service = GamepadService::new(sniffer);

    Builder::new("gamepad")
        // 2. 局部托管依赖，仅本模块可见
        .manage(gamepad_service)
        // 3. 注册本领域的命令接口
        .invoke_handler(tauri::generate_handler![
            commands::check_gamepad,
            commands::get_battery_level,
        ])
        .build()
}
```

### 3.1 严禁“上帝对象（God Object）”与权限隔离

* **【绝对禁止】** 创建一个包含所有 Service 的全局大一统 `AppState`。
* **【隔离原则】** 接口只允许注入自己领域的依赖（如 `tauri::State<PhotoService>`），杜绝跨域越权访问。
* **【跨模块通信】** 优先使用事件总线解耦：`app.emit("domain:event_name", payload)`。

---

## 🎨 4. 前端 Svelte 5 编写规约

### 4.1 强制使用 Svelte 5 Runes 语法

* 状态声明：`let count = $state(0);`
* 计算属性：`let double = $derived(count * 2);`
* 副作用监听：`$effect(() => { ... });`
* 组件入参接收：`let { title, count = 0, children } = $props();`
* **【严禁】** 编写已过时的 Svelte 4 语法（如 `export let`、`let:prop`、`$: double = ...` 等）。

### 4.2 纯静态 SPA 模式

* 根目录 [src/routes/+layout.ts](src/routes/+layout.ts) 必须始终保留 `export const ssr = false;`。
* 路由嵌套使用 `{@render children()}`，末端 `+page.svelte` 专注渲染自身。

### 4.3 前端 API 封装规范

* **【禁止裸调】** 禁止在具体页面组件中直接裸写字符串调用 `invoke("command_name")`；
* 必须在 `src/lib/api/<feature>.ts` 下对后端接口进行统一包装，定义完备的 TypeScript 请求与响应类型。

---

---

## 📝 5. 代码可读性、架构清晰度与注释规约

本项目代码不仅给机器执行，更需要让人（包括不同水平的开发者与未来的维护者）一眼看懂。所有编写的代码必须遵循以下规范：

### 5.1 结构清晰度与单一职责

* **函数体短小聚焦**：单个函数代码行数原则上控制在 50 行以内。复杂流程（如 DDA 纹理初始化、AVIF 元数据封装）必须拆解为具名私有辅助函数（如 `create_staging_texture`、`inject_cicp_boxes`），通过语义化函数名串联主干业务。
* **扁平化逻辑，拒绝深层嵌套**：优先使用 Rust `?` 操作符、`let-else`、早期返回（Guard Clause）将缩进控制在 3 层以内。
* **强类型语义建模**：避免使用晦涩的“魔法数字”或裸元组，为业务概念建立专属 `struct`、`enum` 或语义别名（如 `enum ScreenColorMode { SdrBgra8, HdrScRgbFp16 }`）。

### 5.2 注释规范与底层解释

* **公共模块与接口文档 (`///`)**：所有对外暴露的 `struct`、`enum`、`pub fn` 必须编写清晰的中文文档注释，明确说明：功能定位、入参含义、返回值以及潜在的错误类型。
* **硬件与底层 API 必须附带行内说明**：
  * 涉及 `unsafe` 指针解引用、Win32 API 调用（如 `OpenDesktopW`、`WS_EX_NOACTIVATE`）时，必须注明**调用原因与前置安全保证**；
  * 涉及硬件二进制报文（如手柄 HID `Byte #12: 0x08`）或图形格式（如 `DXGI_FORMAT_R16G16B16A16_FLOAT`），必须在代码上方标注物理含义；
  * 复杂数学变换（如 AgX 对数压缩、S-曲线多项式、CICP 盒结构），必须标注算法原理或数学公式出处。
* **代码意图注释**：避免无意义的字面复述（如 `// i 加 1`），重在解释 **“为什么要这么做 (Why)”** 和 **“边界约束 (Caveat)”**。

---

## 📡 6. 关键节点可观测性与日志规约 (Tracing & Logging)

为确保在无 UI、后台服务或用户遇到偶发故障时能够秒级定位问题，所有模块必须建立完备的结构化日志体系。

### 6.1 统一日志引擎

* **【严禁】** 在生产代码中使用 `println!` 或 `eprintln!`（测试沙箱 `src/bin` 除外）；
* 统一引入并使用 `tracing` 门面宏：`tracing::{trace, debug, info, warn, error}`；
* 日志输出需携带结构化键值（Structured Fields），方便后续接入本地日志轮转与前端 IPC 转发。

### 6.2 关键节点必须埋点 (Must-Log Checkpoints)

1. **硬件与驱动事件 (`info`)**：
   * 手柄设备插入/拔出，识别到的 VID/PID 与协议模式；
   * 活跃显卡适配器与显示器绑定检测结果（如独显 RTX 5070 vs 核显）。
2. **截屏核心流水线 (`info` / `debug`)**：
   * 收到按键信号（时间戳、按键源）；
   * DXGI DDA 抓帧成功，记录检测到的像素格式（SDR vs HDR）与分辨率；
   * 显存直取耗时、通道重排耗时、编码耗时（毫秒级耗时统计）；
   * 最终文件成功写入路径及体积。
3. **降级与异常分支 (`warn` / `error`)**：
   * 未开启 HDR 自动降级为 SDR 极速直出（`info` / `debug`）；
   * 桌面无刷新超时或 DDA 表面丢失（`warn`，记录重试次数）；
   * 所有的 `Result::Err` 返回点必须记录完整的错误链路与上下文（`error`）。

---

## ⚙️ 7. 配置驱动架构与零硬编码约束 (Config-Driven Architecture)

为保证 GameShot 拥有极高的灵活性与可定制性，所有模块必须遵守配置驱动设计准则：

### 7.1 核心原则：零硬编码 (Zero Hardcoding)
* **【严禁写死】** 严禁在代码中写死截图保存路径、文件命名模版、格式质量参数、固定按键码或固定主题。
* **类型安全模型**：所有可配置项必须收敛于统一、强类型的领域配置模型（如 `struct AppConfig`），实现 `Serialize`, `Deserialize`, `Default`。
* **热更新与响应式分发**：配置在本地以 JSON/TOML 持久化。前端设置修改后，后端应支持热重载（无需重启应用即可生效热键、存储路径与格式策略变更）。

### 7.2 统一按键触发抽象 (Unified Trigger Model)
* **手柄与键盘统一抽象**：在架构与数据结构层面，手柄按键与键盘快捷键必须统一收敛为通用触发器模型：
  ```rust
  #[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
  pub enum TriggerKey {
      Keyboard(String), // 如 "F12", "Ctrl+Shift+S"
      Gamepad {
          name: String,       // 如 "Xbox Share", "M1 (Back)"
          byte_offset: usize, // 报文偏移
          bit_mask: u8,       // 电平掩码
      },
  }
  ```
* **录制器设计**：前端提供统一的“设置快捷键”录制入口，后端根据当前捕获到的信号源（RawInput HID 还是键盘钩子）自动多态识别并持久化。

### 7.3 可扩展主题引擎架构 (Extensible Theme Engine)
* **【严禁布尔锁死】** 严禁使用 `is_dark: bool` 这种狭隘的二元开关设计主题系统！
* **标识符与设计令牌**：主题必须建模为开放的字符串标识符 `theme: String`（默认内置 `"dark"`, `"light"`, `"system"`，架构上天然预留未来新增 `"cyberpunk"`, `"nord"` 等主题的扩展能力）。
* **CSS 变量驱动**：前端必须基于 CSS Design Tokens（CSS 变量映射至 `<html data-theme="...">`），新增主题只需声明一组颜色变量，严禁在具体业务组件中使用 `isDark ? 'bg-black' : 'bg-white'` 散落硬编码判断。

---

## 🚫 8. 严苛的红线反模式（AI 必须避开的坑）

1. ❌ **禁止在 `lib.rs` 中堆砌业务**：`lib.rs` 仅做微内核装配，严禁直接在 `lib.rs` 内编写底层业务逻辑与散装 Command。
2. ❌ **禁止私自创建水平目录**：不要在根目录下建全局 `controllers/`、`services/`、`daos/`，必须按垂直切片收敛在 `modules/<feature>/` 中。
3. ❌ **禁止静默篡改系统或强行关机**：严禁在后台静默篡改注册表、执行 `taskkill` 强杀系统 Game Bar 进程或在程序内直接触发系统重启 (`shutdown`)；仅允许在提供系统设置跳转引导（`ms-settings:gaming-gamedvr`）的基础上，经用户显式点击授权后修改 `HKCU` 用户级键值并支持一键还原。
4. ❌ **禁止参数透传（Parameter Drilling）**：底层方法需要依赖时，应使用对象成员变量（`struct` + `&self` 构造注入），严禁通过方法入参一层层手动往下透传数据库或配置对象。
5. ❌ **禁止底层库耦合 Tauri**：`crates/` 目录下的纯底层基础设施库严禁引入 `tauri` 作为依赖，必须保持纯净。
6. ❌ **禁止子 Crate 私自硬编码依赖版本**：所有子模块必须通过 `xxx.workspace = true` 从父级继承，杜绝依赖分裂与重复编译。
7. ❌ **禁止在生产代码滥用 `println!`**：生产代码必须走统一的 `tracing` 结构化日志规范。
8. ❌ **禁止在业务代码中硬编码配置**：存储目录、快捷键、文件模版、主题名必须全部通过 `Config` 驱动。

---

## 🚀 9. Workspace 演进实施路线图 (AI Execution Recipe)

当后续用户要求你“将项目演进为 Cargo Workspace 多 Crate 架构”时，AI 必须严格按照以下 4 步无损迁移：

1. **Step 1: 建立工作空间根配置与依赖池**
   - 在项目根目录创建顶层 `Cargo.toml`，配置 `[workspace] members = ["src-tauri", "crates/*"]`；
   - 在 `[workspace.dependencies]` 中统一锁定 `windows`, `gilrs`, `ravif`, `image`, `serde` 等核心库版本及本地 Crate 路径。
2. **Step 2: 抽取 `crates/gameshot-input`**
   - 提取 `test_share_key.rs` 中的 Win32 RawInput 监听、手柄报文比对逻辑，封装为 `GamepadSniffer` 结构体；
   - `Cargo.toml` 中全部采用 `.workspace = true` 继承依赖；
   - 保持独立编译，添加 `examples/sniffer_cli.rs` 作为轻量验证终端。
3. **Step 3: 抽取 `crates/gameshot-capture`**
   - 提取 `probe_env.rs` 中的 DirectX 11 显卡与 DXGI 初始化逻辑，实现零拷贝 GPU 抓屏与 AVIF 编码器；
   - `Cargo.toml` 依赖统一继承自父级。
4. **Step 4: 装配回 `src-tauri`**
   - 在 `src-tauri/Cargo.toml` 中引入本地依赖：`gameshot-input.workspace = true`；
   - 在 `src-tauri/src/modules/` 下各领域模块中挂载调用，保持 `lib.rs` 极简装配。

---

## 📦 10. 版本号同步与 GitHub Actions 发布规范 (Release & Versioning)

每次升级版本号或执行发版任务时，AI **必须**严格遵守以下同步与发布流程：

### 10.1 三处版本号强一致约束
发版前必须将以下 3 个文件中的版本号同步修改为完全一致的 SemVer（如 `0.2.0`），并与即将推送的 Git Tag（`v0.2.0` 去掉前缀 `v`）保持一致：
1. `package.json` 中的 `"version"`（前端工程元信息）；
2. `src-tauri/Cargo.toml` 中 `[workspace.package]` 下的 `version`（决定 Windows `.exe` 文件属性版本及所有子 Crate 继承版本；如修改后 `src-tauri/Cargo.lock` 有变更需一并提交）；
3. `src-tauri/tauri.conf.json` 中的 `"version"`（决定 NSIS/MSI/便携版产物命名、Windows 已安装应用版本及 Tauri 运行时 `getVersion()`）。

### 10.2 自动打包与发版流程
* **CI 检查**：推送或 PR 到 `main` 时，`.github/workflows/ci.yml` 自动在 `windows-latest` 上执行 `pnpm check`、`pnpm build` 与 `cargo test --manifest-path src-tauri/Cargo.toml --workspace`。
* **正式发版**：确认三处版本号已提交并推送到 `main` 后，打上对应 Tag 并推送（如 `git tag v0.2.0 && git push origin v0.2.0`），`.github/workflows/release.yml` 将自动构建并发布 GitHub Release，产出：
  * NSIS 安装包（`*-setup.exe`）
  * MSI 安装包（`*.msi`）
  * 便携免安装版（`*-portable.zip`）
  * 校验文件（`SHA256SUMS.txt`）
* **预发布与试打包**：Tag 含连字符（如 `v0.2.0-beta.1`）会自动标记为 GitHub Prerelease；仅需验证打包不发 Release 时，可在 GitHub Actions 页面手动触发 `Release` 工作流并留空 `release_tag`。
