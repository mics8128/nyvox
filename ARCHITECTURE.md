# Nyvox Architecture & Technical Strategy

## 1. 核心願景 (Core Vision)
**Nyvox** 旨在成為次世代的系統級語音輸入軟體，提供極速、隱私、且深度整合的跨平台體驗。

## 2. 技術棧選型 (Tech Stack)

### 核心語言：Rust
*   **原因：** 
    *   **極低延遲：** 輸入法架構對 UI 響應與文字處理的延遲容忍度極低。
    *   **內存安全：** 作為常駐系統後台的軟體，穩定性是第一要務。
    *   **C 互操作性：** 能輕易調用 `whisper.cpp` 與系統級 C/C++ API。

### UI 框架：Tauri v2
*   **原因：**
    *   **輕量化：** 相比 Electron 節省 90% 以上的內存佔用。
    *   **系統原生：** 使用 MacOS 的 WKWebView 與 Windows 的 WebView2。
    *   **Rust 原生：** 完美對接後台邏輯。

### 語音識別 (STT)：Whisper.cpp (Local)
*   **原因：**
    *   **完全隱私：** 語音數據不離開用戶電腦。
    *   **硬體加速：** 支援 Apple Silicon (CoreML) 與 Windows (DirectCompute/NVIDIA)。
    *   **準確度：** 目前開源界最強大的語音轉文字模型。

---

## 3. 系統級整合方案 (System Integration)

由於 Windows 與 MacOS 的輸入法架構（IME）完全不同，我們將採取「跨平台核心 + 平台特定適配器」的設計：

### Windows 11: TSF (Text Services Framework)
*   **技術路徑：** 使用 Rust 調用 Win32 COM 接口實作 TSF Service。
*   **挑戰：** TSF API 複雜度高，需處理候選視窗與文字插入邏輯。

### MacOS (ARM): IMK (Input Method Kit)
*   **技術路徑：** 實作 `IMKInputController` 並註冊為系統輸入法。
*   **優勢：** MacOS 對 ARM 指令集優化極佳，語音辨識效率極高。

---

## 4. 架構組件 (Components)

1.  **nyvox-core (Rust):** 處理音訊流採樣、Whisper 模型管理、文字後處理（自動標點、語法修正）。
2.  **nyvox-ime-bridge:** 平台特定代碼，負責將 core 產出的文字推送到系統輸入框。
3.  **nyvox-ui (Tauri/TS):** 設定介面、快捷鍵管理、語音輸入時的懸浮提示窗格。
4.  **nyvox-sync:** 基於端到端加密的本地詞庫同步模組。
