# AGENTS.md - GameShot 架构规范与 AI 协作准则 🤖📐

本文件是为所有参与本项目的 AI 编程助手（如 Antigravity、Cursor、Claude、Copilot 等）制定的**最高架构、模块拆分与代码执行指南**。
在阅读本项目的任何任务、生成新代码、重构既有模块或执行工程演进时，**必须无条件遵守**本规范。

---

## 🛠️ 1. 核心技术栈认知

* **桌面端与主控外壳**：[Tauri 2.x](https://v2.tauri.app/) + [Rust](https://www.rust-lang.org/)
* **前端视图层**：[Svelte 5](https://svelte.dev/) (强制使用 Runes 响应式语法) + [SvelteKit 2](https://kit.svelte.dev/) (纯静态 SPA 模式)
* **样式系统**：[Tailwind CSS v4](https://tailwindcss.com/) (现代原子化 CSS) + [lucide-svelte](https://lucide.dev/) (图标库)
* **前后端通信**：Tauri IPC 管道（`invoke` 命令调用 + `emit / listen` 双向事件总线）
* **底层驱动体系**：Win32 RawInput (HID 硬件报文) + DirectX 11 / DXGI DDA (显存直取) + AVIF (HDR 编码)

---

## 🏛️ 2. 后端核心架构：Cargo Workspace + 垂直切片双层解耦

本项目拒绝“大平铺水平三层架构”，也拒绝将所有底层硬件驱动与上层业务混杂在单个大包中。
后端架构划分为两层清晰的世界：
1. **底层基础设施与硬件驱动层**：以 **【Cargo Workspace 独立子 Crates】** 形式存在，100% 独立于 Tauri，无窗口依赖，可独立运行单元测试与 CLI；
2. **应用业务领域层**：以 **【垂直切片架构 (Vertical Slice)】** 存在于 Tauri 桌面壳子中，负责将底层硬件能力转化为前端业务接口。

### 2.1 目标工程目录骨架 (Target Workspace Layout)

```text
game-shot-main/
├── Cargo.toml                       # 🌟 根工作空间 (Cargo Workspace 顶层配置 + 集中依赖池)
├── src/                             # 🌟 Svelte 5 前端 UI 源码
│
├── crates/                          # 🌟 纯系统级基础设施库 (零 Tauri 依赖，高内聚纯 Rust 驱动)
│   ├── gameshot-input/              # 🎮 手柄底层嗅探库 (原 test_share_key.rs 的工程化落地)
│   │   ├── Cargo.toml               # 仅声明 windows.workspace = true 与 gilrs.workspace = true
│   │   ├── src/lib.rs               # 导出 GamepadSniffer、按键指纹识别、事件监听器
│   │   └── examples/sniffer_cli.rs  # 供终端独立调试的轻量 CLI 测试工具
│   │
│   └── gameshot-capture/            # 📸 屏幕抓取与图形图像库 (原 probe_env.rs 的能力落地)
│       ├── Cargo.toml               # 依赖统一继承父级
│       ├── src/lib.rs               # 导出 DxgiCapturer (零拷贝 GPU 抓屏)、HdrEncoder (AVIF/PNG 编码)
│       └── examples/capture_cli.rs  # 独立抓屏测试脚本
│
└── src-tauri/                       # 🌟 桌面应用集成壳 (Tauri 胶水层与业务领域)
    ├── Cargo.toml                   # 依赖继承父级 gameshot-input.workspace = true 等
    ├── tauri.conf.json              # Tauri 桌面窗口与权限配置
    ├── src/
    │   ├── main.rs                  # 极简系统进程启动入口
    │   ├── lib.rs                   # 🌟 微内核装配中心 (只负责挂载领域插件，<30行代码)
    │   └── modules/                 # 🌟 业务领域垂直切片
    │       ├── photo/               # 📸 截图与相册业务 (调用 gameshot-capture 存库并暴露 IPC)
    │       │   ├── commands.rs
    │       │   ├── service.rs
    │       │   ├── repository.rs
    │       │   └── mod.rs           # 插件 init() 装配
    │       ├── gamepad/             # 🎮 手柄设置与热键管理 (调用 gameshot-input 驱动)
    │       └── settings/            # ⚙️ 系统配置领域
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

## 🚫 5. 严苛的红线反模式（AI 必须避开的坑）

1. ❌ **禁止在 `lib.rs` 中堆砌业务**：`lib.rs` 仅做微内核装配，严禁直接在 `lib.rs` 内编写底层业务逻辑与散装 Command。
2. ❌ **禁止私自创建水平目录**：不要在根目录下建全局 `controllers/`、`services/`、`daos/`，必须按垂直切片收敛在 `modules/<feature>/` 中。
3. ❌ **禁止暴力破坏操作系统**：本项目保持 100% 绿色软件属性，禁止在生产代码中执行 `taskkill` 强杀系统 Game Bar 进程或强行篡改注册表，采用系统设置跳转引导（`ms-settings:gaming-gamedvr`）与纯硬件流嗅探（RawInput HID）。
4. ❌ **禁止参数透传（Parameter Drilling）**：底层方法需要依赖时，应使用对象成员变量（`struct` + `&self` 构造注入），严禁通过方法入参一层层手动往下透传数据库或配置对象。
5. ❌ **禁止底层库耦合 Tauri**：`crates/` 目录下的纯底层基础设施库严禁引入 `tauri` 作为依赖，必须保持纯净。
6. ❌ **禁止子 Crate 私自硬编码依赖版本**：所有子模块必须通过 `xxx.workspace = true` 从父级继承，杜绝依赖分裂与重复编译。

---

## 🚀 6. Workspace 演进实施路线图 (AI Execution Recipe)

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
