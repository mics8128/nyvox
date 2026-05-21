<div align="center">

# 🎙️ Nyvox

### 按下熱鍵 → 講話 → 文字落到游標位置，在任何 app 都行。

**快速、隱私、不妥協的全桌面語音輸入層。**

[English](./README.md) · 繁體中文 · [简体中文](./README.zh-CN.md) · [日本語](./README.ja.md) · [한국어](./README.ko.md) · [Español](./README.es.md)

![status](https://img.shields.io/badge/status-MVP-orange)
![platform](https://img.shields.io/badge/platform-macOS%20primary%20%7C%20Windows%20in%20progress-000000)
![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-1.85+-CE412B?logo=rust&logoColor=white)
![React](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=white)
![license](https://img.shields.io/badge/license-MIT-green)

</div>

---

## 這是什麼

Nyvox 讓你在**桌面上任何地方**用講的輸入文字。按住熱鍵說話，辨識結果直接打進游標所在的欄位 —— 編輯器、瀏覽器、聊天軟體、終端機都行。不必切視窗，不用複製貼上。

它是**以 CJK 為先**打造的：大多數聽寫工具把中日韓當配角，Nyvox 卻把中英混打做成一級、而且**忠實**的體驗 —— 絕不竄改你實際說出口的字。

底層是當成正經工具來打造的：**Rust 核心**搭配 **Tauri + React** 外殼，辨識、語音活動偵測（VAD）、文字注入、設定儲存全都是可替換的 trait。換辨識引擎或加新平台，都不必動到核心。

- ⚡ **即時** —— 串流 partial 邊講邊顯示，講完幾乎同時落字。
- 🀄 **忠實 CJK／中英混打** —— 自動繁⇄簡正規化（只換字體 —— 軟件還是軟件）、中文與英數之間自動補空白（`82% 中文`）、可選全形標點。它修的是空白與字體，不是你的用字。
- 🛟 **永不丟字** —— 辨識完成的文字**絕不靜默遺失**；插入失敗會保留文字並提供一鍵複製／重試。
- 🎯 **打在你要的地方** —— 以鍵盤事件直接插入游標處，絕不把文字打進自己的設定視窗。
- 🔒 **預設隱私** —— API key 存在 macOS Keychain，辨識端點由你自己決定，原始音訊辨識後即丟棄。
- 🌍 **說你的語言** —— 介面完整在地化為 **English、繁體中文、简体中文、日本語、한국어、Español**，跟隨系統語言並可手動覆寫。
- 🪶 **不擋路** —— 浮動 HUD 只在語音 session 期間出現，平時 Nyvox 安靜待在選單列。

## 為 CJK 打造 · 中英混打

這就是切入點。以英文散文為主的聽寫工具處理 code-switching 很弱：中文和英文之間不補空白、中文句子裡留著半形標點，或「自作聰明」把你的用詞換成地區慣用語。Nyvox 把忠實的 CJK 輸出當成正事在做：

- **忠實繁⇄簡** —— 由 OpenCC 驅動的字體正規化，並正確消歧（头发 → 頭髮 vs 发现 → 發現）。它換的是**字體**、不是**詞**：你說 軟件 就得到 軟件，即使在繁體模式下也一樣 —— Nyvox 絕不偷偷把 軟件／視頻 換成 軟體／影片。
- **中英之間自動空白** —— 你本來會手動敲的那個空白，自動補上：`用了 GPT 之後`、`82% 中文`、`C++ 很快`。
- **全形標點（可選）** —— 只在中文情境把 `,。?` 轉成全形，`3.14`、`12:30`、`Backbone.js` 維持原樣。
- **輸出字體是設定** —— 關閉／繁體／簡體，依 UI 語系預設；與辨識語言彼此獨立。
- **CJK 優先，不是只有中文** —— 中文現在內建這些規則；日文與韓文是一級的 UI／辨識語系，但預設**原樣通過**（不臆測字體／空白／敬語改寫），待母語審查的規則加入後才啟用。

> 核心原則：**語音輸入要忠實。** Nyvox 修的是空白、字體與標點寬度 —— 絕不靜默竄改你說出口的字。

## 運作方式

```mermaid
flowchart LR
    HK([全域熱鍵]) --> CAP[麥克風擷取<br/>cpal · VAD]
    CAP --> ENG[OpenAI-compatible<br/>辨識引擎<br/>SSE 串流 / batch]
    ENG --> POST[後處理<br/>標點 · 語言]
    POST --> OUT{輸出}
    OUT -->|auto-insert primary| CG[CGEvent / native input<br/>插入游標處]
    OUT -->|explicit recovery| CB[複製 / retry paste<br/>剪貼簿救援]
    CAP -. 音量/狀態 .-> HUD[[浮動 HUD]]
    ENG -. partial .-> HUD
```

## 特色

| | |
|---|---|
| 🧩 **模組化核心** | 辨識引擎、VAD、文字注入、設定儲存皆為可替換 trait，平台無關邏輯集中在 `nyvox-core`。 |
| 🔌 **辨識引擎可換** | MVP 採 OpenAI-compatible 雲端辨識（SSE streaming，弱 SSE 自動退回 batch）；本機辨識（Whisper.cpp 等）保留為後續。 |
| ⌨️ **彈性熱鍵** | 全平台支援組合鍵；macOS 還可用單一 **右 Command／右 Option／右 Control** 作為按住說話鍵。捕捉當下即驗證，擋掉不安全或易誤觸的綁定。 |
| 🖥️ **平台 adapter** | macOS 以 Accessibility / CGEvent direct insertion 為主；Windows 以 SendInput Unicode 路徑逐步驗證。 |
| 🛡️ **失敗安全** | Secure Input、插入失敗 → 保留文字 + HUD 救援卡（複製 / ⌘V 重試，含剪貼簿存還隔離）。 |
| 🪟 **浮動 HUD** | 獨立無邊框 always-on-top 視窗，只在語音 session 期間出現，顯示即時音量與辨識文字。 |
| 🀄 **忠實 CJK 輸出** | OpenCC 繁⇄簡（只換字體、不換用詞）、中英自動補空白、可選中文情境全形標點 —— 多數聽寫工具漏掉的中英混打切入點。 |
| 🌍 **六語言介面** | English、繁體中文、简体中文、日本語、한국어、Español —— 連選單列項目都在地化，跟隨系統語言並可手動覆寫。 |
| 🧭 **權限引導** | 互動式 onboarding：一鍵觸發系統授權 + 自動加入清單 + 直接開到對應隱私權面板。 |

## 架構

```
nyvox/
├── crates/
│   ├── nyvox-core/            # 平台無關核心:audio、VAD、engine trait、insertion、session、settings、post-processing
│   ├── nyvox-engine-openai/   # OpenAI-compatible 辨識引擎(SSE streaming + batch fallback)
│   └── nyvox-platform-macos/  # macOS adapter:CGEvent 文字插入、權限偵測/請求、剪貼簿隔離、麥克風
├── src-tauri/                 # Tauri shell:IPC commands、capture runtime、HUD 生命週期、全域熱鍵、選單列
├── ui/                        # React 19 前端:浮動 HUD + 側欄設定 + onboarding 精靈 + i18n catalog
└── openspec/                  # spec-driven 真實來源:capability 行為契約與變更
```

**技術棧:** Rust 1.85 · Tauri 2 · React 19 · TypeScript · Vite · cpal(音訊)· reqwest(HTTP/SSE)

## 開始開發

### 需求

- macOS(Apple Silicon 或 Intel)+ Xcode Command Line Tools
- Rust ≥ 1.85 · Node ≥ 20(建議 24)· pnpm ≥ 10

### 安裝與啟動

```bash
pnpm install          # 安裝 @tauri-apps/cli 與前端依賴(workspace)
pnpm tauri dev        # 啟動 Nyvox(前端 HMR + Rust 自動重建)
```

### 打包

```bash
pnpm tauri build      # 產出 .app / .dmg 於 src-tauri/target/release/bundle/
```

### 驗證

```bash
cargo test --workspace        # Rust 測試
cargo clippy --workspace      # lint(應 0 warning)
pnpm --dir ui build           # 前端型別檢查 + 打包
openspec validate --strict    # spec 契約驗證
```

## macOS 權限

| 權限 | 用途 | 必要性 |
|------|------|--------|
| **Microphone** | 擷取語音 | 必要 |
| **Accessibility** | 以 CGEvent 把文字插入使用中 app | auto-insert 必要(clipboard-only 不需要) |
| **Input Monitoring** | 低階熱鍵(如單一右側修飾鍵啟動) | 僅低階綁定需要 |

App 內的 onboarding 會引導你授權:按鈕會觸發系統提示**並把 Nyvox 自動加進清單**,你只要打開開關即可(現代 macOS 不需拖拉)。

> **開發小撇步:** `tauri dev` 跑的是 ad-hoc 簽章 binary,Accessibility 授權會隨每次 rebuild 失效。最省事的做法是把**終端機**加進「輔助功能」並從它啟動 `pnpm tauri dev`(子程序會繼承終端機的穩定授權)。Nyvox 的正常行為是 auto-insert first;剪貼簿只作為明確的 copy/retry recovery。

## 隱私

- API key 儲存在 **macOS Keychain**(release)/ 本機檔案(dev),不寫入一般設定檔。
- 音訊送往**你自己設定**的 OpenAI-compatible endpoint 進行辨識;UI 全程顯示經消毒的 endpoint host。
- 預設**不保存**原始音訊;診斷資料不含原始音訊、API key 或目標 app 內文。

## 專案狀態

MVP 核心路徑(熱鍵 → 錄音 → 串流辨識 → 插入游標處)以 macOS 為主要 release target;Windows 具備部分 adapter/runtime 能力但仍需 compatibility gate。**Non-goals(本階段不做):** IMK、本機辨識、preview-first 編輯、多段插入。

## Spec-driven 開發

實作的真實來源是 `openspec/`。每個能力都有行為契約(spec),每個變更走 proposal → design → tasks → specs delta 流程,合併後歸檔到 `openspec/specs/`。

## 文件

- [架構說明](./ARCHITECTURE.md)
- [開發路線圖](./ROADMAP.md)
- [OpenSpec 能力契約與變更](./openspec/)

## 授權

[MIT](./Cargo.toml)
