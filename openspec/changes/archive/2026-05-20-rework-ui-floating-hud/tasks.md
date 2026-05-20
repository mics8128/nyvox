## 1. macOS HUD Window PoC

- [x] 1.1 在 `src-tauri/tauri.conf.json` 加上第二個 window `hud`（`label: "hud"`, `decorations: false`, `transparent: true`, `alwaysOnTop: true`, `skipTaskbar: true`, `resizable: false`, `visible: false`, `width: 400`, `height: 96`, `url: "hud.html"`），確認 `tauri dev` 啟動時主視窗仍正常開啟、HUD 視窗預設不可見 — 同時把 main window 顯式 label 為 `main`、加上 `hud` 進 `capabilities/default.json`
- [x] 1.2 ~~寫臨時 PoC command~~ → 改以 Group 5 的真實 `show_hud`/`hide_hud` 與 `hud.html?debug=1` debug fixture 作為驗證載具（避免寫了又刪）；驗證步驟與 macOS checklist 寫入 notes
- [x] 1.3 在 `openspec/changes/rework-ui-floating-hud/notes/macos-hud-window.md` 記錄 macOS 視窗行為驗證計畫、checklist 與 fallback（`set_visible_on_all_workspaces` / `NSPanel` non-activating / `LSUIElement` 取捨）；實機觀測歸入 8.3 / 9.5 桌面冒煙

## 2. Frontend Multi-Entry Skeleton

- [x] 2.1 在 `ui/` 建立 `hud.html`（最小 React entry），調整 `ui/vite.config.ts` 的 `build.rollupOptions.input` 同時輸出 `index.html` 與 `hud.html`；`pnpm build` 確認產出 `dist/index.html` + `dist/hud.html` 兩個 bundle
- [x] 2.2 拆分 React entry：`ui/src/main.tsx` 掛載 settings root、新增 `ui/src/hud-main.tsx` 掛載 HUD root；建立 `ui/src/settings/`、`ui/src/hud/`、`ui/src/lib/` 目錄
- [ ] 2.3 （需 macOS GUI）`cargo tauri dev` 確認 HUD window 載入 `hud.html` 不 404、settings 走 `index.html`、兩視窗都能熱重載 — 待 user 實機驗證

## 3. Settings Shell Rewrite

- [x] 3.1 刪除 `ui/src/App.tsx`、`ui/src/App.css` 與 `ui/src/assets/`，新 settings entry 不再引用舊檔
- [x] 3.2 建立 `ui/src/settings/SettingsShell.tsx`：左側 sidebar（General / Recognition / Input / Output / Privacy / Diagnostics / About），右側一次顯示一個 section；selection state 於視窗 lifetime 內保留
- [x] 3.3 各 section 拆成獨立元件（`sections/*.tsx`）；`SettingsApp` 以 `Loadable<T>` 包住 `get_voice_input_settings` / `get_voice_input_diagnostics`，移除「都 ready」假 fallback，改 loading / error / 「unknown」badge
- [x] 3.4 Recognition：endpoint / model / credential source / partial toggle / upload encoder / provider capability 全顯示真實值；Input：hotkey / activation mode（唯讀）；Output：output mode + clipboard/insertion 行為；Privacy：disclosure / endpoint host / raw-audio retention / diagnostics policy；Diagnostics：permissions / provider / encoder / network / last-session（`none` → "no session yet"）；About：`@tauri-apps/api/app` getName/getVersion + 文件連結
- [x] 3.5 拔掉所有 mock/preview：`Preview *` 按鈕、`latestPartial` 範例句、硬編 preserved transcript textarea 全部移除（grep 驗證見 9.3）
- [x] 3.6 Settings bundle 不再含 HUD 區塊；HUD 樣式只在 `hud.css`（hud entry），settings 不 import — build 產出分離的 `main-*.css` 與 `hud-*.css`

## 4. Onboarding Wizard

- [x] 4.1 建立 `ui/src/settings/OnboardingWizard.tsx`：`SettingsApp` 在 `onboarding_complete === false` 時改渲染 wizard、蓋掉 sidebar/content（gate）
- [x] 4.2 Wizard 五步對齊 spec：disclosure（須勾選才能前進）→ recognition setup（顯示 endpoint/model/language + credential 狀態）→ permissions（mic/accessibility/input monitoring readiness + 系統設定面板路徑）→ hotkey → test dictation（指引按熱鍵試錄）。註：deep-link 以面板路徑文字呈現（避免無作用按鈕，opener 整合留待權限里程碑）
- [x] 4.3 「Set up later」按鈕 invoke `mark_onboarding_dismissed`（設 `onboarding_complete=true` 且記錄 `onboarding_dismissed=true`），backend 於 5.2 實作
- [x] 4.4 最後一步 invoke `mark_onboarding_complete` 後關閉 wizard、回傳新 settings 切到 sidebar shell

## 5. Rust Shell: Commands and HUD Lifecycle

- [x] 5.1 移除 `get_mock_session_events` command、`UiSessionEvent` struct 與其 handler 註冊（順手移除未用的 `greet`）；前端已無任何呼叫（grep 驗證見 9.3）
- [x] 5.2 新增 `mark_onboarding_complete` / `mark_onboarding_dismissed`：以 `PersistentSettingsStore`（app config dir）load→mutate→save；core 新增 `onboarding_dismissed` 欄位（含 serde roundtrip 與向後相容 `unwrap_or(false)`）；core 補 `settings_persist_*` 測試
- [x] 5.3 invoke handler 依視窗職責分組註冊（settings 群 / HUD 群，含註解）；`get_voice_input_settings` / `get_voice_input_diagnostics` 改吃持久化設定而非 hardcode default
- [x] 5.4 Rust HUD 顯隱管理：`dispatch_session_event` → `show_hud_window` / `hide_hud_window` / `schedule_hide`；`position_hud` 用 `current_monitor`/`primary_monitor` fallback，距底邊 120px 水平置中；show 不呼叫 `set_focus`（不偷 focus）。註：core 目前無 running SessionEvent stream，本函式為 future capture runtime 的 seam（見 design Decision 3 / notes）
- [x] 5.5 顯隱規則：`hud_visibility()` 純函式（recording/recognizing/inserting/failed-with-text→Show；success/cancelled/empty→HideSoon 600ms；idle→HideNow；其他→Keep）；`hide_gen` AtomicU64 token 讓新事件取消尚未執行的延遲 hide。含 4 個單元測試
- [x] 5.6 `dispatch_session_event` 以 `emit_to("hud", "session-event", payload)` 廣播；`SessionEventPayload`（sequence/kind/hud_state/text/normalized_level/error_code/endpoint_host/dropped_audio_level_events）對齊前端 TS 型別；不再倚賴 mock
- [x] 5.7 self-window-focus：見 Group 7。HUD 在 `cancel_active_session` 走 cancelled→自動 hide；rejection path 由 core `output_mode_for_focus(NyvoxWindow)` 既有邏輯保證

## 6. HUD React Window

- [x] 6.1 建立 `ui/src/hud/HudRoot.tsx`：`listen<SessionEventPayload>("session-event")`，以 reducer 維護 HUD view（idle/recording/recognizing/inserting/success/cancelled/empty/failed-with-text）
- [x] 6.2 HUD 視覺（`hud.css`）：透明背景 + 圓角 pill + 深色半透明 surface；狀態 indicator、audio-level waveform（讀 `audio-level`，drop-tolerant rolling 9 bars）、partial transcript（讀 `partial-transcript`，無資料顯示「辨識中…」而非固定範例句）、cancel 鈕
- [x] 6.3 失敗 recovery 卡：`failed-with-text` 時顯示 preserved transcript（read-only textarea）、error code、Copy / Retry Insert / Close。Copy 用 Web Clipboard API；Close 走 `invoke("dismiss_hud")` 觸發 hide（以 command 取代 `hud-dismissed` event，效果一致）
- [x] 6.4 Cancel 按鈕呼叫 `invoke("cancel_active_session")`；Rust 端 thin wrapper 已於 5.x 提供（目前 dispatch cancelled→hide，待 runtime 接 core cancel）
- [x] 6.5 HUD 無 `Preview *` 按鈕；debug fixture 僅 `hud.html?debug=1` 且以 `import.meta.env.DEV` + 動態 import gate，production build 已驗證不含 `debugFixture` chunk

## 7. Self-Window-Focus and Insertion Targeting

- [x] 7.1 新增 `focus_target_for_label()`（pub seam）：`main` / `hud` 兩個 label 皆映射為 `FocusTarget::NyvoxWindow`，外部 app→`ExternalApplication`，無 focus→`NoActiveTarget`；future runtime 以 OS-focused window label 呼叫即可讓任一 Nyvox 視窗都被排除於 insertion target
- [x] 7.2 加單元測試：`main`/`hud` focused→NyvoxWindow、外部→ExternalApplication、None→NoActiveTarget，並驗證 `output_mode_for_focus(AutoInsert, NyvoxWindow)==ClipboardOnly`（兩個 label 皆強制 clipboard-only，不回插自己）

## 8. App Lifecycle (Close vs Quit)

- [x] 8.1 `on_window_event`：`main` 視窗收到 `CloseRequested` 時 `prevent_close()` + `hide()`，不結束 process；Quit 留給 macOS 應用程式選單
- [x] 8.2 close handler 只 hide 不 destroy，背景 listener 與 HUD 視窗保持存活；macOS Dock 點 icon 會觸發 reopen（Tauri 預設 activate 行為 show 既有 main 視窗）。註：global hotkey 觸發本身待 capture runtime
- [ ] 8.3 （需 macOS GUI）桌面冒煙重複「關 settings → 按熱鍵 → HUD 出現 → session 結束 → HUD 消失 → 重開 settings」≥3 次無 panic / 無孤兒視窗 — 待 user 實機驗證（依賴 capture runtime 接上後才完整）

## 9. Cleanup, Docs, Validation

- [x] 9.1 `ARCHITECTURE.md` 新增「UI surface model」段：雙視窗（main settings + hud overlay）、HUD 由 session-event 驅動、無 mock command、capture runtime 為 seam
- [x] 9.2 新增 `ui/README.md`：multi-entry 對照表、目錄結構、HUD debug fixture（`hud.html?debug=1`，DEV-only、production 不含）
- [x] 9.3 grep 確認 `get_mock_session_events` / `Preview *` / 兩段範例句 皆已不存在於 `ui/src` 與 `src-tauri/src`（全部 clean）
- [x] 9.4 `openspec validate --strict` ✓；`pnpm --dir ui build` ✓（two bundles）；`cargo test --workspace` ✓（84 passed）；`cargo check --workspace` 無 warning
- [ ] 9.5 （需 macOS GUI）最終冒煙清單 (a)–(g) — 待 user 實機驗證；其中 (c)(e) 需 capture runtime 接上後才能端到端，HUD 視窗屬性 (d) 與 focus (e) 可先用 `show_hud` / `hud.html?debug=1` 觀測（見 notes checklist）

## 10. User-Editable Recognition Setup (endpoint / model / API key)

- [x] 10.1 Rust：新增 `KeyringApiKeyStore`（實作 core `ApiKeyStore`，以 `tauri-plugin-keyring` 的 `app.keyring()` 存取 macOS Keychain，service=`dev.nyvox.app` / user=`openai-api-key`）；`current_credential()` 以 `load_api_key_with_env_override` 串接（env 優先、否則 Keychain）
- [x] 10.2 Rust：`get_voice_input_diagnostics` 改用 `current_credential` → `credential_present` / `credential_source` 反映真實 Keychain 狀態（不再固定 `KeychainUnavailableStore`）
- [x] 10.3 Rust commands：`save_recognition_settings(endpoint_base_url, model)`（trim + 空值拒絕、持久化、回傳新 UiSettings）、`save_api_key(api_key)`（空字串→刪除；否則寫入 Keychain；回傳 credential present；明文不回傳 JS）、`delete_api_key()`；全部註冊於 settings handler 群
- [x] 10.4 前端：`ui/src/lib/api.ts` 加 `saveRecognitionSettings` / `saveApiKey` / `deleteApiKey`；新增共用元件 `ui/src/settings/RecognitionForm.tsx`（endpoint / model / API key password 欄；key 不預填、有 key 時顯示「已儲存（輸入以取代）」；儲存後回呼 reload）
- [x] 10.5 前端：onboarding wizard 的 recognition step 與 settings 的 Recognition section 皆改用 `RecognitionForm`（取代唯讀顯示與「設定 NYVOX_API_KEY」字樣）；儲存後刷新 settings 與 diagnostics 使 credential 狀態即時更新
- [x] 10.6 驗證：`pnpm --dir ui build` ✓、`cargo test -p nyvox-tauri` ✓、`cargo check --workspace` 無 warning；`openspec validate --strict` ✓
- [ ] 10.7 （需 macOS GUI）實機驗證：onboarding 輸入 endpoint/model/API key→儲存→Diagnostics 顯示 credential present；重開 app 後 key 仍在 Keychain（不依賴環境變數）— 待 user
