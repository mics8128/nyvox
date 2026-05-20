## Context

`build-efficient-voice-input` 已經建立了 voice session、recognition、insertion 等 core 模組，並完成了一個 Tauri v2 + React/Vite shell。但 UI 是 GPT 一次性產生的「概念示意板」：

- 單一 800×600 主視窗把 HUD、onboarding、六張 settings 卡、四個 `Preview *` 按鈕全部塞在同一頁。
- HUD 是主視窗裡的一個 dark card，永遠可見，內容由 `useState` 與假按鈕切換，而非真實 session 事件。
- `get_mock_session_events` Tauri command 提供假的 partial transcript，預設就顯示在頁面上。
- onboarding 是一個 `<ol>` 列表卡，沒有 wizard 行為，沒有任何 gate。
- settings 是六張並排 grid，多半 read-only，沒有 sidebar/分頁，無法區分「真的設定」與「展示文字」。

實際使用上，使用者按下熱鍵時看不到任何浮動 HUD（因為 HUD 鎖在主視窗裡）；想找設定時又被一堆 demo 內容淹沒。core 已經完成的 session event stream / diagnostics / settings store 沒被 UI 真的接上，UI 是骨架而非產品。

利害關係人：唯一使用者（也是專案 owner）；目前沒有外部 beta 用戶。架構約束：必須繼續使用 Tauri v2 + React/Vite；不改 core crate；macOS 為優先平台。

## Goals / Non-Goals

**Goals:**

- 砍掉現有 `ui/src/App.tsx` 與 `App.css`，重寫成「settings shell + 浮動 HUD」雙視窗模型。
- HUD 變成獨立 Tauri window：borderless、transparent、always-on-top、不出現在 Dock/Alt-Tab，由 session events 控制顯隱。
- Settings 主視窗改為 sidebar IA（General / Recognition / Input / Output / Privacy / Diagnostics / About），onboarding 未完成時以 wizard 蓋住。
- 移除所有 mock/preview 表面：`get_mock_session_events` command、`Preview *` 按鈕、硬編 partial 字串、fallback dummy diagnostics 預設亮綠燈等。
- HUD 與 settings 視窗職責清楚切分；關閉 settings 視窗不影響背景熱鍵與 HUD。

**Non-Goals:**

- 不重寫 core crate（voice-capture-session / recognition / insertion / settings / diagnostics 行為不動）。
- 不引進 menu bar tray icon 的視覺設計（僅留 placeholder hook；icon 圖案後續處理）。
- 不導入 React Router 以外的大型框架（Vite + 兩個 entry 即可）。
- 不處理 Windows HUD 的特殊視窗行為（共用同一份 React，視窗屬性走 Tauri 抽象，Windows 缺的能力以 graceful degradation 處理）。
- 不重做 onboarding 的步驟內容（沿用 `voice-input-ui` 既有 onboarding 文案），只重做容器（wizard 而非 list card）。
- 不重新設計視覺主題；採取乾淨的 system-native 風格即可，留待後續美術階段。

## Decisions

### Decision 1: 用 Tauri 多視窗（HUD + settings）而非 single window + overlay div

採用：在 `tauri.conf.json` 宣告兩個 windows——`main`（settings，預設顯示）與 `hud`（預設隱藏）。HUD 用 Tauri Window API 控制 `show / hide / set_position`。

理由：
- HUD 需要跨應用程式 always-on-top、不搶 focus、不出現在 Dock；這些只能透過 OS 視窗屬性達成，single window + CSS overlay 做不到。
- 兩個視窗可以分別擁有自己的 React entry，避免 settings 的重 component tree 影響 HUD 的開啟/關閉延遲。
- Tauri v2 支援同一個 frontend dist 用 query/path 區分 entry，不必拆兩個 Vite project。

替代方案：
- 用 macOS NSPanel + WebView2 自行寫原生 overlay → 工程量過大、與 Tauri abstraction 衝突。
- single window，hotkey 觸發時把主視窗縮成 mini HUD → 仍會搶 focus，且關閉時 HUD 不可用。

### Decision 2: 兩個 React entry 共用同一份 dist，用 `?surface=hud|settings` 區分

採用：`ui/index.html` 改為 settings entry，新增 `ui/hud.html` 作為 HUD entry。Vite 設定 `rollupOptions.input` 同時編譯兩個 HTML。Tauri 兩個 window 分別載入 `index.html` / `hud.html`。

理由：
- 兩個 entry 各自只 import 自己需要的 component tree，HUD bundle 小（無 settings、無 onboarding wizard），冷啟快。
- 不必引入 React Router；用兩個 entry + 兩個 root 元件最直觀。
- 部署仍是一份 frontendDist，Tauri config 簡單。

替代方案：
- 單一 entry + URL hash → HUD 必須 import 整個 settings tree，bundle 大、啟動慢。
- 兩個獨立 Vite project → CI / 依賴管理變複雜，不划算。

### Decision 3: HUD 顯隱由 Rust 端 session event listener 直接驅動，而非 React 自己管理

採用：Tauri Rust 端訂閱 core 的 `SessionEvent` stream，對每個事件做兩件事：
1. `emit("session-event", payload)` 給 HUD window 的 React 顯示細節（waveform / partial text / 狀態）。
2. 根據 state transition 呼叫 `hud_window.show()` / `hud_window.hide()`：進入 `recording` show，進入 `success/cancelled/empty` 在 `~600ms` 收尾延遲後 hide，進入 `failed-with-text` 維持顯示直到使用者按關閉。

理由：
- React 端不掌握「應該顯示哪個視窗」的權威；顯隱屬於視窗層級操作，由 Rust 端集中決策最一致。
- 避免 React mount/unmount 與視窗顯隱競態。
- 為未來 Realtime / 多 session 取消保留集中點。

替代方案：
- 全由 React 透過 invoke 呼叫 show/hide → 時序仰賴 IPC 來回，初次 show 會慢。
- 用 Tauri event-only，React 控制 CSS opacity 假裝 HUD「不存在」→ 還是會搶 always-on-top、出現在 Mission Control。

### Decision 4: Onboarding 改為 wizard，未完成時蓋掉 sidebar

採用：settings React app 啟動時 invoke `get_voice_input_settings`，若 `onboarding_complete === false` 渲染 `<OnboardingWizard />`，完成才切到 `<SettingsShell />`。Wizard 步驟沿用既有的五步（disclosure / recognition setup / permissions / hotkey / test dictation）。

理由：
- 規格要求 onboarding 在完成前要 gate 住正常 UI；wizard 是直覺實作。
- 既有步驟內容已經由前一個 change 定義，只是被塞在一張 `<ol>` 卡裡，重新容器化即可。

替代方案：
- 把 onboarding 做成 sidebar 的一個 section、不強制 → 不符合 `voice-input-ui` 的 onboarding gate 要求。
- 直接複用既有 list 卡 → 沒解決「使用者搞不清楚要先做什麼」的問題。

### Decision 5: 移除 `get_mock_session_events` 與所有 `Preview *` 按鈕，不留 dev-only 開關

採用：直接刪 `get_mock_session_events` command 與相關 invoke handler 註冊；HUD 的 demo 按鈕全部刪除。需要本地 debug HUD 樣式時，透過 Vite dev server 直接打開 `hud.html?debug=1` 並由 React 端讀取 query 控制 fixture（純前端，不走 Tauri command）。

理由：
- 規格明確要求 production UI 不含 preview/demo 表面。
- 把 debug fixture 留在前端、不暴露成 Tauri command，避免 production 還能被觸發。

替代方案：
- 保留 mock command 但加 `cfg(debug_assertions)` → 仍會洩漏到 dev build，且需要 React 知道差異，複雜化。

### Decision 6: 視覺風格採系統原生為主，不導入大型 UI library

採用：手寫輕量 CSS（或 vanilla CSS modules），尺寸與字級對齊 macOS 系統設定。不引入 Tailwind / shadcn / Radix。

理由：
- 目標是「乾淨可用」，而非設計系統；現階段引入 UI lib 反而拉長 bundle 並綁定風格。
- HUD 視窗需要 transparent 與自訂 layout，多數 UI lib 預設樣式會打架。

替代方案：
- Tailwind → 配置與 transparent 視窗需額外處理，現階段過度。
- Radix Dialog 做 onboarding wizard → 我們的 wizard 是整視窗 takeover，不需要 dialog primitive。

### Decision 7: HUD 預設位置 bottom-center；位置不做使用者自訂（MVP）

採用：HUD 顯示時，用 Tauri `monitor()` 取得 active screen，定位於距底邊 `120px` 的水平置中位置。寬度固定（如 `360–420px`），高度依內容 auto。

理由：
- bottom-center 是 macOS dictation HUD 的習慣位置，使用者熟悉。
- MVP 不做拖曳/設定面板自訂，避免再開一個設定子表面。

替代方案：
- 跟隨 caret 位置 → 需要 Accessibility API 取得 caret rect，跨 app 不可靠。
- 螢幕角落 → 容易被通知中心 / Dock 蓋到。

## Risks / Trade-offs

- **[macOS transparent 視窗 + always-on-top 細節]** Tauri v2 在 macOS 上要做到 borderless + transparent + 不出現在 Dock，需要組合 `decorations: false`、`transparent: true`、`visibleOnAllWorkspaces`、以及在 Info.plist 或 Tauri config 設 `LSUIElement` 行為（後者影響整個 app dock 顯示）。→ Mitigation：在 task 拆解中安排一段「視窗屬性 PoC」，先驗證單一 HUD 視窗能符合要求再展開 React 工作；若 `LSUIElement` 會影響 settings window，改採只對 HUD window 套用 `set_visible_on_all_workspaces` + `skip_taskbar` 並接受 Dock 仍顯示主程式 icon。
- **[兩個 entry 與 dev server]** Vite multi-entry + Tauri devUrl 需要確認 dev server 同時提供 `/index.html` 與 `/hud.html`，並讓 Tauri 兩個 window 都能熱重載。→ Mitigation：tasks 包含 vite.config.ts 的 `rollupOptions.input` 設定與本機冒煙測試。
- **[session event → HUD 顯隱競態]** 連續快速 hotkey 觸發可能造成「上一個 session 還在 hide 延遲」就有新的 show 需求。→ Mitigation：HUD 顯隱管理用 Rust 端的單一 task/Mutex，hide 延遲若被新事件取消則直接保持顯示。
- **[現有 fallback 假資料]** App.tsx 內 `fallbackSettings` / `fallbackDiagnostics` 預設「都 ready、權限都過、network OK」，會誤導使用者。→ Mitigation：fallback 改為「unknown / blocked / 尚未檢查」語意，或在 UI 直接顯示 loading skeleton 直到真的拿到 Rust 回傳。
- **[沒有 menu bar tray 就無法重開 settings]** Settings 視窗關掉後若沒有 tray icon，使用者無法重新打開。→ Mitigation：MVP 先讓主程式關閉 settings window 時不 quit，但保留 macOS Dock icon 與 menu「Show Settings」項目；tray icon 的視覺設計留到後續 change。
- **[Decision 5 對 dev 體驗的影響]** 拔掉 mock command 後，沒有 Tauri build 也能跑的人就只能靠 `hud.html?debug=1` 看 HUD 樣式。→ Mitigation：在 README 或 ui/README 註記 debug entry 使用方式（純前端 fixture）。

## Migration Plan

1. PoC：在 feature branch 上先驗證 Decision 1 與 Risk 1（單一 HUD window 屬性）。若 macOS transparent + always-on-top + skip-dock 三者擇取不全，回頭調整 Decision 7 與 task 計畫。
2. 同 PR 中執行：拆 entry → 新 settings shell → 新 HUD window → 拔 mock command → 文件更新。中間 commit 可保留舊 App.tsx 直到新 shell 能 round-trip 真實 settings/diagnostics。
3. 由於還沒 release 給外部使用者，無需 rollout/feature flag；rollback 策略為 git revert（保留前一 commit 為可運作狀態）。
4. 上 change archive 之前，做一次 macOS 桌面冒煙測試：開 settings → 完成 onboarding → 按熱鍵 → HUD 出現 → 假 session 流程跑完 → HUD 自動收起 → 關閉 settings → 再按熱鍵 → HUD 仍出現。

## Open Questions

- **macOS 是否要採 `LSUIElement` 把 Nyvox 從 Dock 拿掉（變成純背景常駐）？** 目前先保留 Dock icon，等做 menu bar tray 時再一起評估。
- **HUD 視窗在多螢幕情境下要跟隨「主螢幕」、「滑鼠所在螢幕」還是「最近一次 active app 的螢幕」？** MVP 先用「最近 active screen」（透過 `Window::current_monitor()` 或事件當下 active app 的 screen），跨螢幕案例若不理想再調整。
- **Settings 視窗的「Quit Nyvox」入口要放哪？** 候選：應用程式選單（macOS 預設已有）/ About 分頁底部 / sidebar 底部。MVP 先沿用 macOS 應用程式選單，sidebar 不做自訂 Quit 按鈕。
