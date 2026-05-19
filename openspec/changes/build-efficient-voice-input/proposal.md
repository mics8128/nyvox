## Why

Nyvox 的目標是成為高效率、低延遲、可長時間依賴的系統級語音輸入軟體；目前專案仍在架構規劃階段，需要先建立清楚的產品與技術契約，避免一開始就被單一平台或單一 STT 實作綁死。

這個變更要定義第一個可實作版本：快速啟動錄音、透過 OpenAI-compatible endpoint 進行高準確度辨識、輸出可直接輸入的文字、保留可替換辨識引擎與平台輸入橋接，並把需要跟使用者討論的技術選項保留成可驗證決策。

### 產品定位轉向（重要）

舊版 `ARCHITECTURE.md` 將 Whisper.cpp 本機辨識列為 MVP 與「完全隱私」核心賣點。本變更明確調整定位：

- **MVP 不採隱私優先路線**，第一版以 OpenAI-compatible 雲端辨識為主，以最快取得高準確度體驗。
- 本機辨識（Whisper.cpp 或其他）退為**未來擴充**，僅在 engine trait 層保留替換點，不在此變更實作。
- 使用者面向 UI 必須明確揭露音訊會送往設定的雲端 endpoint，避免延續舊文件造成的隱私期待。
- `ARCHITECTURE.md` 與 `ROADMAP.md` 同步改為概念性說明，**spec 為實作真實來源**。

## What Changes

- 新增語音輸入核心能力：快捷鍵/按住說話啟動錄音，停止後把辨識文字送到目前游標位置。
- 新增串流音訊管線：負責麥克風擷取、VAD/靜音切段、音訊緩衝、取消與逾時控制。
- 新增可替換 STT 引擎介面：第一版以 OpenAI-compatible speech/transcription endpoint 為主要 backend；core 使用 16 kHz mono PCM canonical audio，透過可替換 upload encoder 上傳，MVP 預設 WAV；本機 Whisper.cpp 與壓縮傳輸格式僅保留未來擴充邊界。
- 新增文字後處理能力：支援繁中優先、中英文混輸、基本標點、空白與常見口語修正。
- 新增平台輸入橋接抽象：第一版以 macOS 為優先平台，採用 Accessibility-based 文字注入 MVP；Windows 與 IMK/TSF 後續迭代。
- 新增設定與診斷基礎：OpenAI-compatible endpoint base URL、API key（macOS Keychain）、model、語言偏好、熱鍵、延遲/錯誤紀錄、權限狀態。
- 新增語音輸入 HUD 與 first-run onboarding：HUD 作為錄音/辨識/插入/失敗救援的主要當下介面；onboarding 負責遠端辨識揭露、endpoint/API key、權限、熱鍵與 test dictation。
- 明確列出剩餘需要驗證的技術採用點：provider 相容性 matrix、partial transcript 體驗細節、VAD 模型最終選型、IMK/TSF 未來路徑、本機辨識未來擴充規劃。

## Capabilities

### New Capabilities
- `voice-capture-session`: 管理語音輸入工作階段，包含啟動/停止、麥克風擷取、VAD 切段、取消、逾時與狀態事件。
- `speech-recognition-engine`: 定義 STT 引擎抽象與 OpenAI-compatible endpoint backend，要求低延遲、可替換、高準確度，並保留未來本機辨識 backend 擴充點。
- `text-post-processing`: 將辨識結果轉成可直接輸入的文字，包含繁中優先、中英文混輸、基本標點與使用者詞彙入口。
- `system-text-insertion`: 將處理後文字插入目前作用中的輸入欄位，先以 macOS Accessibility MVP 驗證，再擴展到 Windows 與 IMK/TSF。
- `voice-input-settings-diagnostics`: 提供設定、權限檢查、模型狀態與效能診斷，支援後續調校辨識率與速度。
- `voice-input-ui`: 定義 HUD/pill、first-run onboarding、settings information architecture、output mode UI、failure recovery card 與 deferred advanced UI 邊界。

### Modified Capabilities

## Impact

- 影響核心模組：新增 `nyvox-core` 的音訊管線、STT engine trait、upload audio encoder 邊界、文字後處理與事件狀態模型。
- 影響平台模組：新增 macOS 文字插入橋接抽象（優先），Windows adapter 以 stub 起步，後續接 IMK/TSF。
- 影響 UI/設定：新增 Tauri 設定頁、first-run onboarding、HUD/pill、熱鍵設定、模型管理、權限/診斷狀態顯示、雲端辨識揭露、output mode 與失敗救援卡。
- 可能新增依賴：OpenAI-compatible HTTP client（reqwest）、`cpal` 音訊擷取、WAV encoding helper、Silero/WebRTC VAD crate、`tauri-plugin-global-shortcut`、`tauri-plugin-keyring`、`tauri-plugin-macos-permissions`、`enigo` 或 CGEvent FFI；WebM/Opus、M4A/AAC、MP3 encoder 與本機 Whisper.cpp/Rust binding 延後評估。
- 非目標：此變更不承諾一次完成完整 IME 商店級發佈、不承諾雲端同步、不承諾本機辨識、不承諾所有語言完整最佳化、不承諾 Windows MVP 完整可用。
