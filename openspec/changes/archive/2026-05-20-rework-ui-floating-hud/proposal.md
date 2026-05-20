## Why

目前的 Tauri/React UI 是 GPT 一次性產生出來的「示意板」：所有東西（HUD、onboarding、六張 settings 卡、preview 按鈕、mock session events）都塞在同一個 800×600 視窗裡，預設打開就是一坨 demo。使用者根本不知道哪些是真的設定、哪些是 "Preview rate-limit" 之類的假按鈕，也沒辦法在實際工作時「按熱鍵 → 看到 HUD → 講話」——因為 HUD 是主視窗裡的一個區塊，不是浮動 overlay。

要讓 MVP 接近可用，必須把 UI 砍掉重做：HUD 變成獨立的、熱鍵啟動的浮動視窗；主視窗瘦身成一個真正的 settings app；所有 mock/preview 表面都拔掉。

## What Changes

- **BREAKING** 重寫 `ui/src/App.tsx` 與 `App.css`：移除目前的單頁式 HUD + onboarding + settings 大雜燴，主視窗只剩下 settings shell（含 onboarding 流程進入點）。
- **BREAKING** HUD 改為獨立的 Tauri 視窗（borderless、transparent、always-on-top、不在 Dock/工作切換器顯示），預設隱藏；只有在語音 session 進入 `recording`/`recognizing`/`inserting`/`failed` 等狀態時才顯示，session 結束（或被取消）就自動收起。
- **BREAKING** 移除 `get_mock_session_events` Tauri command 與 UI 的 `Preview recording / Preview partials / Preview rate limit / Preview recovery` 按鈕，以及任何「示意」用的硬編 partial 字串。HUD 只反映真實 session 狀態。
- 新增 HUD 視窗生命週期 Tauri command 與事件：依 core session events 顯示/更新/隱藏 HUD，並把 settings 視窗與 HUD 視窗的 invoke handler 分開。
- 重新規劃 settings shell 的 information architecture：以左側 sidebar + 右側內容分頁取代目前一頁六張卡的 grid，分頁順序對齊 spec（General / Recognition / Input / Output / Privacy / Diagnostics / About），onboarding 在未完成時以強制 modal/wizard 蓋住分頁。
- HUD 視窗在主程式關閉（quit 行為改成 close-to-tray / menu bar 常駐）後仍能持續監聽熱鍵；settings 視窗可關閉但不殺背景。
- 文件同步：更新 `ARCHITECTURE.md` 對 UI surface 的描述，使其與新的雙視窗模型一致。

## Capabilities

### New Capabilities

- `voice-input-hud-window`: HUD 作為獨立的浮動視窗（非主視窗區塊），由 voice session 事件驅動顯示/隱藏，涵蓋視窗屬性、定位、顯隱時機、與 settings 視窗的隔離規則。
- `voice-input-settings-shell`: 主視窗的 information architecture 與互動規範——sidebar 分頁、onboarding gate、移除所有 mock/preview 表面、settings 與 HUD 視窗職責切分。

### Modified Capabilities

<!-- 注意：上一個 change（build-efficient-voice-input）尚未 archive，其 `voice-input-ui` 規格仍在 change 目錄而非 openspec/specs/，因此此處不以 OpenSpec 的「modified」機制處理；本次新增的兩個 capability 將在該 change archive 後成為 `voice-input-ui` 的事實接續，並覆寫其中關於 HUD「作為主視窗區塊」與 settings IA 的隱含假設。Impact 一節說明替換關係。 -->

## Impact

- **UI 程式碼**：`ui/src/App.tsx` 與 `App.css` 幾乎全部重寫；新增 HUD 路由/獨立 entry（可走 query param 區分 settings vs hud window，或拆成兩個 React entry），新增 sidebar layout、分頁元件、onboarding wizard 元件。
- **Tauri shell**：`src-tauri/tauri.conf.json` 新增第二個 window 定義（HUD），主視窗尺寸與行為調整；`src-tauri/src/lib.rs` 移除 `get_mock_session_events`，新增 `show_hud` / `hide_hud` / `update_hud_state` 或對應 event emit，並把 settings/HUD command 分組註冊。
- **與 core 的介接**：HUD 視窗訂閱 `SessionEvent` stream（含目前 `recording / recognizing / partial-transcript / inserting / failed / cancelled / success`），不再依賴 mock。設定面則持續呼叫既有 `get_voice_input_settings` / `get_voice_input_diagnostics`。
- **與前一 change 的關係**：本 change 在語意上取代 `build-efficient-voice-input` 中 `voice-input-ui` capability 對「HUD 為主視窗區塊」「settings 為單頁示意」的隱含 IA；其他 spec（failure recovery card、onboarding 步驟內容、output mode 文案等）行為仍然延用，只是改為在新視窗/分頁中呈現。
- **非目標**：不重寫核心（voice-capture-session、recognition、insertion 等 crate 不動）；不改變 hotkey 行為與語音管線；不新增本機辨識或 Realtime；不處理 Windows HUD 視窗實作（macOS 優先，Windows 採同一份 React 程式但視窗屬性 fallback 到 always-on-top）；不做 menu bar tray icon 的圖示設計（僅留 placeholder）。
- **相依**：可能需要 `tauri-plugin-positioner` 或自行用 `Window::set_position` 安排 HUD 螢幕位置；HUD 透明化需確認 Tauri v2 `transparent: true` + macOS vibrancy 設定。
