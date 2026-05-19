# Nyvox Roadmap — Concept Phases

> 這份 Roadmap 是**概念性階段地圖**，描述產品演進的大方向，不對應具體 sprint 或日期。
> 實際的工作項目與順序以 `openspec/changes/` 下尚未歸檔的 change proposal 為準（每個 phase 之內仍可能拆成多個 OpenSpec change）。

## Phase 0 — 規劃與契約（進行中）

建立可實作、可測試的契約，避免一開始就被單一 STT 或單一平台綁死。

- 完成第一個 OpenSpec change（`build-efficient-voice-input`），鎖定 MVP 的 capability 邊界。
- 對齊產品定位：MVP 採雲端辨識路線，本機辨識列為未來擴充。
- 鎖定 macOS 為首個目標平台。
- 對所有外部 API（OpenAI Audio、Tauri 平台 plugin、macOS TCC、cpal、VAD）建立 verification note。

## Phase 1 — 端到端 MVP（macOS、雲端辨識）

證明「快捷鍵 → 錄音 → 雲端辨識 → 文字注入」的核心體驗能令人滿意地在常用 app 中運作。

- macOS Apple Silicon 上達成端到端可用流程。
- 整合 OpenAI-compatible 雲端辨識的 batch 與 SSE streaming 路徑。
- 文字注入採 Accessibility/CGEvent MVP 路徑，IMK 暫不導入。
- Tauri 設定 UI 涵蓋 endpoint、API key（Keychain）、模型、熱鍵、權限引導、雲端揭露。
- 提供基本診斷：權限、provider capability、stage 延遲、首字延遲。

## Phase 2 — 體驗與可靠度

讓 Nyvox 從「能用」走向「可長時間依賴」。

- Partial transcript 顯示打磨：穩定、不閃爍、不退字。
- VAD 從能量門檻升級為可選的 Silero / WebRTC 模型，依基準測試決定預設。
- 文字後處理擴充：使用者詞彙、語境化標點、混語規則精修。
- Realtime WebSocket 辨識路徑（PCM16 24 kHz）並列為可選 backend。
- 失敗補救流程完整化：剪貼簿 fallback、重試、目標 app 相容性回報。

## Phase 3 — 平台延伸

把核心體驗推到第二個作業系統，並開始系統級輸入法整合。

- macOS IMK：以最小可用 input method 形式上架，並評估與 Accessibility 路徑的取捨。
- Windows：先做 SendInput / clipboard-safe MVP，後續逐步走向 TSF。
- 設定與診斷 UI 對應雙平台行為差異。

## Phase 4 — 本機辨識與隱私模式

把產品定位中的「本機辨識／隱私優先」實際做出來。

- 評估 Whisper.cpp、faster-whisper、平台原生 Speech framework 等候選。
- 在同一個 engine trait 下接入本機 backend，使用者可在設定切換。
- 重新整理隱私敘事與 UI 揭露，與雲端 backend 並存呈現。

## Phase 5 — 進階體驗與生態

- 自定義熱鍵（含長按、雙擊 CapsLock）、語音指令、自動標點/語氣切換。
- 本機詞庫（端到端加密同步） via `nyvox-sync`。
- 多國語言預設值與切換。
- 效能 / 記憶體基準測試套件。
- Beta 釋出。

## 不在 Roadmap 內

- 雲端帳號系統、跨裝置同步（除本機加密詞庫外）。
- 與第三方助理／LLM agent 的整合（保留為長期可選方向，不列為承諾項）。

## 與 OpenSpec 的關係

- 一個 phase 通常對應一個或多個 OpenSpec change。
- Change 的具體 capability、scenario、tasks 都寫在 `openspec/changes/<change-id>/`。
- 已完成的 change 會搬到 `openspec/changes/archive/`，並把該 change 的 spec 合併到 `openspec/specs/`。
