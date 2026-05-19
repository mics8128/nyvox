# Nyvox

> **Next-Gen Voice Input for macOS & Windows**

Nyvox 是一款跨平台、模組化的語音輸入系統，目標是讓「按下熱鍵 → 講話 → 文字落到游標位置」這條路徑又快又可靠。

> **目前狀態：架構規劃階段。** 第一個 OpenSpec change 定義了 MVP capability、決策與任務拆解。實作的真實來源在 `openspec/`，這份 README 只給概念。

## 特色（規劃中）

- **核心模組化**：以 Rust 為核心，辨識引擎、VAD、文字注入、設定儲存都是可替換的 trait。
- **辨識引擎可換**：MVP 採 OpenAI-compatible 雲端辨識（含 SSE streaming）以快速取得高準確度；本機辨識（Whisper.cpp 等）保留為後續擴充。
- **平台 adapter**：MVP 以 macOS 為第一個目標平台，採 Accessibility-based 文字插入；Windows 與 IMK/TSF 後續迭代。
- **失敗安全**：辨識完成的文字永不靜默丟失，必要時可回到剪貼簿或重試。
- **混合輸入**：支援繁中為預設、中英文混輸、可設定使用者詞彙。

## 開始使用

目前處於架構規劃階段，尚無可執行的 binary。如果你想參與規劃或實作，請從 OpenSpec 開始：

```
openspec/
└── changes/
    └── build-efficient-voice-input/
        ├── proposal.md   ← 變更動機與範圍
        ├── design.md     ← 技術決策與替代方案
        ├── tasks.md      ← 工作項目
        └── specs/        ← capability 行為契約（source of truth）
```

## 文件

- [架構概念說明](./ARCHITECTURE.md)
- [開發路線圖](./ROADMAP.md)
- [實作真實來源 / OpenSpec changes](./openspec/changes/)
