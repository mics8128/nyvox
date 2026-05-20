## Why

辨識鏈已完成:按熱鍵 → 錄音 → 串流 partial → HUD 顯示辨識文字。但文字**只停在 HUD 預覽,不會落到游標** —— 這是 MVP 最後一哩。`nyvox-platform-macos` 的插入 adapter 早就寫好(CGEvent Unicode 主路徑、pasteboard + ⌘V fallback、Secure Input 偵測、clipboard save/restore),只差把辨識結果接上去。

接上之後,「按熱鍵 → 講話 → 文字出現在你正在打字的地方」這條 MVP 核心路徑才真正成立。

## What Changes

- 新增 capability `voice-text-insertion-runtime`:定義「把辨識後文字依 output mode 插入使用中應用程式、self-window 防護、Secure Input 中止保留、失敗救援」的執行期契約。
- recognition thread 產出最終文字後,呼叫 `MacosInsertionAdapter::insert_text`(`InsertionRequest { text, output_mode }`)。
- output mode:`auto-insert` 走 CGEvent Unicode;`clipboard-only` 只複製。最終生效 mode 由 `output_mode_for_focus(settings.output_mode, focus_target)` 決定。
- self-window 防護:插入前判斷是否有 Nyvox 視窗(main/hud)在前景;若是 → `FocusTarget::NyvoxWindow` → 強制 clipboard-only,**絕不把文字打回 Nyvox 自己**。
- 插入結果驅動 HUD:`Inserted` → success「已插入」;`CopiedToClipboard` → success「已複製」;`Failed`(Secure Input / target lost / 其他)→ failed-with-text 保留文字 + 可讀訊息。
- HUD 救援卡的 **Copy / Retry 在此 change 才真正有用**:Copy → 複製保留文字;Retry → 走使用者觸發的 pasteboard fallback(`pasteboard_fallback_user_initiated`,含 clipboard save/restore)。
- `cancel`/新 session token 仍適用:取消後不插入。

## Capabilities

### New Capabilities
- `voice-text-insertion-runtime`: 把辨識後文字插入使用中應用程式的執行期能力(output mode、self-window 防護、Secure Input 處理、HUD 失敗救援與 retry)。

### Modified Capabilities
<!-- 無 requirement 變更。沿用 system-text-insertion(adapter 契約)、voice-input-hud-window(救援卡)既有契約;本 change 是把它們接到辨識結果的執行期。 -->

## Impact

- **Rust**：`src-tauri` 新增相依 `nyvox-platform-macos`;`capture.rs` recognition 成功路徑改為「插入 → 依結果 dispatch HUD」;新增/改寫 `retry_insertion` command 接 `pasteboard_fallback_user_initiated`;self-window 判斷用 Tauri `is_focused()` + `focus_target_for_label`。
- **前端**：HUD 救援卡恢復 Retry 按鈕(對辨識/插入失敗有意義時),Copy 既有;success toast 文案區分「已插入 / 已複製」。
- **行為**：本 change 後 MVP 核心路徑端到端可用(語音 → 游標處文字)。
- **非目標**：不做 preview-first 編輯模式、不接 Windows 插入、不做 IMK/TSF、不做多段插入。
- **相依**：`nyvox-platform-macos`(workspace path,已存在)。
