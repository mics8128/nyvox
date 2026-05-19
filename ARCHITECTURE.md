# Nyvox Architecture — Concept Overview

> 這份文件是 Nyvox 的**概念性架構說明**，幫助新加入者建立心智模型。
> **實作的真實來源（source of truth）是 `openspec/`** 下的 spec 與 change proposals；當概念說明與 spec 衝突時，以 spec 為準。

## 1. 核心願景

Nyvox 想成為**高效率、低延遲、可長時間依賴**的系統級語音輸入軟體，跨 macOS 與 Windows 提供一致的核心體驗，再讓平台特定能力（IME、Accessibility、TSF）以 adapter 方式銜接。

## 2. 心智模型

Nyvox 由一個與平台無關的 Rust 核心，加上一層平台 adapter 與一個 Tauri 設定 UI 構成：

```
┌────────────────────────────────────────────┐
│           Tauri v2 Settings UI             │  ← 設定、權限引導、診斷、雲端揭露
└────────────────────────────────────────────┘
           │ 命令 / 狀態事件
┌────────────────────────────────────────────┐
│             nyvox-core (Rust)              │
│  ┌───────────────┐  ┌──────────────────┐   │
│  │ Capture       │→ │ Recognition      │   │
│  │ session FSM   │  │ engine (trait)   │   │
│  │  • mic/cpal   │  │  • OpenAI batch  │   │
│  │  • VAD        │  │  • OpenAI SSE    │   │
│  │  • buffer     │  │  • (future)      │   │
│  └───────────────┘  └──────────────────┘   │
│           │                  │             │
│           ▼                  ▼             │
│   Post-processing      Diagnostics         │
│   • zh-Hant default    • timings           │
│   • mixed zh/en        • permissions       │
│   • vocabulary         • provider caps     │
└────────────────────────────────────────────┘
           │ final / partial text
┌────────────────────────────────────────────┐
│   Platform insertion adapter (per OS)      │  ← macOS 優先；Windows / IME 後續
└────────────────────────────────────────────┘
```

關鍵原則：

- **Core-first**：所有狀態機與資料流都活在與平台無關的 Rust core，UI 只訂閱事件與下達指令。
- **每個邊界都是 trait**：辨識引擎、VAD、文字注入、credential store 都是可替換的介面，避免把 MVP 選型固化進核心。
- **失敗安全優先於完美**：辨識完成的最終文字必須能透過剪貼簿或重試還給使用者，永不靜默丟字。
- **隱私敘事跟著 backend 走**：當 MVP 採雲端辨識時，UI 與診斷必須明確揭露音訊去向；本機辨識上線後再調整敘事。

## 3. 技術選擇的設計理念

> 具體的版本、crate、API 與決策放在 spec 與 change proposal；這裡只說「為什麼這樣選」。

- **Rust 為核心語言**：輸入法是長時間常駐的系統級工具，需要低延遲與記憶體安全；Rust 同時能直接呼叫平台 C/C++ API 與未來的本機 STT runtime。
- **Tauri v2 為 UI 框架**：相比 Electron 大幅節省記憶體，使用平台原生 WebView，且能與 Rust core 共享同一個 process。
- **STT 採 engine trait**：第一版以 OpenAI-compatible endpoint 取得高準確度與快速迭代；本機辨識（Whisper.cpp / 平台原生 Speech framework）以同樣介面後續接入。
- **平台插入採 adapter**：macOS 先走 Accessibility/CGEvent 路線驗證體驗，IMK 與 Windows TSF 等到 MVP 體驗收斂後再進主線。

## 4. 主要組件

| 組件 | 角色 |
|---|---|
| `nyvox-core` | 音訊擷取、VAD、辨識引擎介面、後處理、session 狀態機、診斷。平台無關。 |
| `nyvox-platform-macos` | macOS adapter：global hotkey、Accessibility 注入、Keychain、TCC 權限檢查。 |
| `nyvox-platform-windows` | Windows adapter：MVP 為 stub；未來接 SendInput、TSF。 |
| `nyvox-ui` (Tauri) | 設定、權限引導、診斷、雲端揭露、partial transcript 顯示。 |
| `nyvox-sync` | 預留模組，端到端加密的本機詞庫同步；不在 MVP 範圍。 |

## 5. 平台整合策略

- **macOS（MVP 優先平台）**：先以 Accessibility-based 文字插入驗證端到端體驗，IMK 留作後續迭代以避免被 input source 註冊、bundle/entitlement、sandbox 等複雜度卡住。
- **Windows**：MVP 僅保留 stub adapter 與測試覆蓋。後續可從 SendInput + clipboard-safe 路徑切入，TSF 為長期目標。

## 6. 不在這份文件的內容

以下內容請以 OpenSpec 為準：

- 具體 API 端點、模型名稱、檔案大小限制、串流事件名稱 → `openspec/changes/build-efficient-voice-input/design.md` 與 `specs/`
- 任務拆解與里程碑 → `openspec/changes/build-efficient-voice-input/tasks.md`
- Capability 行為契約（什麼必須、什麼不可、什麼是例外） → `openspec/changes/build-efficient-voice-input/specs/`
- 已歸檔的決策 → `openspec/changes/archive/`
