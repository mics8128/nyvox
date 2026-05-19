# Nyvox Development Roadmap

## Phase 1: 核心引擎驗證 (PoC)
- [ ] 整合 `whisper.cpp` 與 Rust。
- [ ] 實作音訊流實時採樣模組。
- [ ] 達成 MacOS/Windows 基本文字模擬輸入 (Virtual Keyboard)。
- [ ] 基準測試：在 Apple M2/M3 與 Windows RTX 卡上的辨識延遲。

## Phase 2: 系統輸入法整合 (IME Integration)
- [ ] **MacOS:** 實作 IMK 基礎 Controller，成功將 Nyvox 加入系統輸入法清單。
- [ ] **Windows:** 實作 TSF 最小服務單元，達成全域輸入。
- [ ] 實作「語音懸浮窗」，顯示錄音狀態與即時候選文字。

## Phase 3: 功能完善 (Features & UX)
- [ ] 加入自動標點符號與語氣轉換。
- [ ] 實作多國語言切換（繁中、簡中、英、日）。
- [ ] 使用 Tauri 打造現代化的設定介面。
- [ ] 支援快捷鍵自定義（如：長按 CapsLock 開啟語音）。

## Phase 4: 優化與測試 (Release Preparation)
- [ ] 針對 MacOS ARM 指令集進行深度優化 (CoreML)。
- [ ] 實作本地詞庫自定義功能。
- [ ] 進行壓力測試與內存洩漏檢查。
- [ ] 釋出 Beta 版本。
