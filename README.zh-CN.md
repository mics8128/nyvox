<div align="center">

# 🎙️ Nyvox

### 按下快捷键 → 说话 → 文字落到光标位置，在任何应用都行。

**快速、隐私、不妥协的全桌面语音输入层。**

[English](./README.md) · [繁體中文](./README.zh-TW.md) · 简体中文 · [日本語](./README.ja.md) · [한국어](./README.ko.md) · [Español](./README.es.md)

![status](https://img.shields.io/badge/status-MVP-orange)
![platform](https://img.shields.io/badge/platform-macOS%20primary%20%7C%20Windows%20in%20progress-000000)
![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-1.85+-CE412B?logo=rust&logoColor=white)
![React](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=white)
![license](https://img.shields.io/badge/license-MIT-green)

</div>

---

## 这是什么

Nyvox 让你在**桌面上任何地方**用说的输入文字。按住快捷键说话，识别结果直接输入到光标所在的字段 —— 编辑器、浏览器、聊天软件、终端都行。无需切换窗口，也不用复制粘贴。

它是**以 CJK 为先**打造的：大多数听写工具把中日韩当配角，Nyvox 却把中英混打做成一级、而且**忠实**的体验 —— 绝不篡改你实际说出口的字。

底层是按正经工具来打造的：**Rust 核心**搭配 **Tauri + React** 外壳，识别、语音活动检测（VAD）、文字注入、设置存储全是可替换的 trait。更换识别引擎或新增平台，都无需改动核心。

- ⚡ **即时** —— 流式 partial 边说边显示，说完几乎同时落字。
- 🀄 **忠实 CJK／中英混打** —— 自动繁⇄简正规化（只换字体 —— 软件还是软件）、中文与英数之间自动补空格（`82% 中文`）、可选全角标点。它修的是空格与字体，不是你的用词。
- 🛟 **永不丢字** —— 识别完成的文字**绝不静默丢失**；插入失败会保留文字并提供一键复制／重试。
- 🎯 **输入到你想要的位置** —— 以键盘事件直接插入光标处，绝不把文字输入到自己的设置窗口。
- 🔒 **默认隐私** —— API key 保存在 macOS Keychain，识别端点由你自己决定，原始音频识别后即丢弃。
- 🌍 **说你的语言** —— 界面完整本地化为 **English、繁體中文、简体中文、日本語、한국어、Español**，跟随系统语言并可手动覆盖。
- 🪶 **不挡路** —— 浮动 HUD 仅在语音会话期间出现，平时 Nyvox 安静地待在菜单栏。

## 为 CJK 打造 · 中英混打

这就是切入点。以英文散文为主的听写工具处理 code-switching 很弱：中文和英文之间不补空格、中文句子里留着半角标点，或「自作聪明」地把你的用词换成地区惯用语。Nyvox 把忠实的 CJK 输出当成正事在做：

- **忠实繁⇄简** —— 由 OpenCC 驱动的字体正规化，并正确消歧（头发 → 頭髮 vs 发现 → 發現）。它换的是**字体**、不是**词**：你说 软件 就得到 软件，即便在繁体模式下也一样 —— Nyvox 绝不偷偷把 软件／视频 换成 軟體／影片。
- **中英之间自动空格** —— 你本来会手动敲的那个空格，自动补上：`用了 GPT 之后`、`82% 中文`、`C++ 很快`。
- **全角标点（可选）** —— 只在中文语境把 `,。?` 转成全角，`3.14`、`12:30`、`Backbone.js` 维持原样。
- **输出字体是设置** —— 关闭／繁体／简体，依 UI 语系预设；与识别语言彼此独立。
- **CJK 优先，不是只有中文** —— 中文现已内建这些规则；日文与韩文是一级的 UI／识别语系，但默认**原样通过**（不臆测字体／空格／敬语改写），待母语审查的规则加入后才启用。

> 核心原则：**语音输入要忠实。** Nyvox 修的是空格、字体与标点宽度 —— 绝不静默篡改你说出口的字。

## 工作方式

```mermaid
flowchart LR
    HK([全局快捷键]) --> CAP[麦克风采集<br/>cpal · VAD]
    CAP --> ENG[OpenAI-compatible<br/>识别引擎<br/>SSE 流式 / batch]
    ENG --> POST[后处理<br/>标点 · 语言]
    POST --> OUT{输出}
    OUT -->|auto-insert primary| CG[CGEvent / native input<br/>插入光标处]
    OUT -->|explicit recovery| CB[复制 / retry paste<br/>剪贴板恢复]
    CAP -. 音量/状态 .-> HUD[[浮动 HUD]]
    ENG -. partial .-> HUD
```

## 特色

| | |
|---|---|
| 🧩 **模块化核心** | 识别引擎、VAD、文字注入、设置存储皆为可替换 trait，平台无关逻辑集中在 `nyvox-core`。 |
| 🔌 **识别引擎可换** | MVP 采用 OpenAI-compatible 云端识别（SSE streaming，弱 SSE 自动回退 batch）；本地识别（Whisper.cpp 等）作为后续。 |
| ⌨️ **灵活快捷键** | 全平台支持组合键；macOS 还可用单一 **右 Command／右 Option／右 Control** 作为按住说话键。捕获时即验证，拦截不安全或易误触的绑定。 |
| 🖥️ **平台 adapter** | macOS 以 Accessibility / CGEvent direct insertion 为主；Windows 以 SendInput Unicode 路径逐步验证。 |
| 🛡️ **失败安全** | Secure Input、插入失败 → 保留文字 + HUD 恢复卡（复制 / ⌘V 重试，含剪贴板存还隔离）。 |
| 🪟 **浮动 HUD** | 独立无边框 always-on-top 窗口，仅在语音会话期间出现，显示实时音量与识别文字。 |
| 🀄 **忠实 CJK 输出** | OpenCC 繁⇄简（只换字体、不换用词）、中英自动补空格、可选中文语境全角标点 —— 多数听写工具漏掉的中英混打切入点。 |
| 🌍 **六语言界面** | English、繁體中文、简体中文、日本語、한국어、Español —— 连菜单栏项目都本地化，跟随系统语言并可手动覆盖。 |
| 🧭 **权限引导** | 交互式 onboarding：一键触发系统授权 + 自动加入列表 + 直接打开对应隐私面板。 |

## 架构

```
nyvox/
├── crates/
│   ├── nyvox-core/            # 平台无关核心:audio、VAD、engine trait、insertion、session、settings、post-processing
│   ├── nyvox-engine-openai/   # OpenAI-compatible 识别引擎(SSE streaming + batch fallback)
│   └── nyvox-platform-macos/  # macOS adapter:CGEvent 文字插入、权限检测/请求、剪贴板隔离、麦克风
├── src-tauri/                 # Tauri shell:IPC commands、capture runtime、HUD 生命周期、全局快捷键、菜单栏
├── ui/                        # React 19 前端:浮动 HUD + 侧栏设置 + onboarding 向导 + i18n catalog
└── openspec/                  # spec-driven 真实来源:capability 行为契约与变更
```

**技术栈:** Rust 1.85 · Tauri 2 · React 19 · TypeScript · Vite · cpal(音频)· reqwest(HTTP/SSE)

## 开始开发

### 需求

- macOS(Apple Silicon 或 Intel)+ Xcode Command Line Tools
- Rust ≥ 1.85 · Node ≥ 20(建议 24)· pnpm ≥ 10

### 安装与启动

```bash
pnpm install          # 安装 @tauri-apps/cli 与前端依赖(workspace)
pnpm tauri dev        # 启动 Nyvox(前端 HMR + Rust 自动重建)
```

### 打包

```bash
pnpm tauri build      # 产出 .app / .dmg 于 src-tauri/target/release/bundle/
```

### 验证

```bash
cargo test --workspace        # Rust 测试
cargo clippy --workspace      # lint(应 0 warning)
pnpm --dir ui build           # 前端类型检查 + 打包
openspec validate --strict    # spec 契约验证
```

## macOS 权限

| 权限 | 用途 | 必要性 |
|------|------|--------|
| **Microphone** | 采集语音 | 必要 |
| **Accessibility** | 以 CGEvent 把文字插入使用中的 app | auto-insert 必要(clipboard-only 不需要) |
| **Input Monitoring** | 低级快捷键(如单一右侧修饰键启动) | 仅低级绑定需要 |

应用内的 onboarding 会引导你授权:按钮会触发系统提示**并把 Nyvox 自动加入列表**,你只需打开开关即可(现代 macOS 无需拖拽)。

> **开发小贴士:** `tauri dev` 运行的是 ad-hoc 签名 binary,Accessibility 授权会随每次 rebuild 失效。最省事的做法是把**终端**加入「辅助功能」并从它启动 `pnpm tauri dev`(子进程会继承终端的稳定授权)。Nyvox 的正常行为是 auto-insert first;剪贴板仅作为明确的 copy/retry recovery。

## 隐私

- API key 保存在 **macOS Keychain**(release)/ 本地文件(dev),不写入普通设置文件。
- 音频发送到**你自己设定**的 OpenAI-compatible endpoint 进行识别;UI 全程显示经脱敏的 endpoint host。
- 默认**不保存**原始音频;诊断数据不含原始音频、API key 或目标 app 内容。

## 项目状态

MVP 核心路径(快捷键 → 录音 → 流式识别 → 插入光标处)以 macOS 为主要 release target;Windows 具备部分 adapter/runtime 能力但仍需 compatibility gate。**Non-goals(本阶段不做):** IMK、本地识别、preview-first 编辑、多段插入。

## Spec-driven 开发

实现的真实来源是 `openspec/`。每个能力都有行为契约(spec),每个变更走 proposal → design → tasks → specs delta 流程,合并后归档到 `openspec/specs/`。

## 文档

- [架构说明](./ARCHITECTURE.md)
- [开发路线图](./ROADMAP.md)
- [OpenSpec 能力契约与变更](./openspec/)

## 许可

[MIT](./Cargo.toml)
