## Context

recognition thread(`src-tauri/src/capture.rs::run_recognition`)目前在成功時:`process_final` → dispatch HUD `success`(帶 text)。要在這裡插入文字。

`nyvox-platform-macos`(已實作):
- `MacosInsertionAdapter` 實作 `nyvox_core::insertion::TextInsertionAdapter`:
  - `insert_text(InsertionRequest { text, output_mode }) -> InsertionResult { status, preserved_text, elapsed }`。
  - `output_mode = AutoInsert` → `type_unicode_text`(CGEvent Unicode;內含 `IsSecureEventInputEnabled` 檢查 → `SecureInputBlocked`)。
  - `output_mode = ClipboardOnly` → `copy_to_clipboard`。
  - `status`:`Inserted` / `CopiedToClipboard` / `SkippedEmpty` / `Failed(StableErrorCode)`。
- `pasteboard_fallback_user_initiated(text) -> InsertionResult`:使用者觸發的 ⌘V fallback(含 clipboard save/restore 隔離)。
- `clipboard_diagnostics()` / `reset_clipboard_diagnostics()`。

core:`output_mode_for_focus(configured: OutputMode, focus: FocusTarget) -> OutputMode`(`NyvoxWindow → ClipboardOnly`,其餘沿用)。本 shell 已有 `focus_target_for_label(Option<&str>) -> FocusTarget`。

settings:`output_mode`(auto-insert / clipboard-only / preview-first[reserved])。

## Goals / Non-Goals

**Goals:**
- 辨識文字依 output mode 插入使用中 app。
- self-window 防護:Nyvox 視窗在前景時強制 clipboard-only,絕不打回自己。
- Secure Input / 插入失敗 → 保留文字 + HUD 救援(Copy / Retry)。
- 取消後不插入(沿用 recognition_gen token)。

**Non-Goals:**
- preview-first 編輯、Windows、IMK/TSF、多段插入。

## Decisions

### Decision 1: 插入在 recognition thread 成功路徑做
採用:`run_recognition` 在 `process_final` 後、token 仍有效時插入;不另開 thread(CGEvent/clipboard 都快)。
理由:已在 worker 之外;插入緊接辨識結果最自然。

### Decision 2: self-window 防護用「Nyvox 視窗是否在前景」
採用:插入前在主執行緒查詢 Nyvox 視窗 focus 狀態 —— `app.get_webview_window("main"/"hud").is_focused()`;任一為真 → `FocusTarget::NyvoxWindow`,否則 `ExternalApplication`。再 `output_mode_for_focus(settings.output_mode, target)` 得最終 mode。
理由:CGEvent 會打到前景 app;若 Nyvox 自己在前景(例如使用者在 settings 視窗按熱鍵),auto-insert 會打進 Nyvox。強制 clipboard-only 可避免,且符合既有 `focus_target_for_label`/`output_mode_for_focus` 契約。
注意:`is_focused()` 從 recognition thread 呼叫 —— Tauri window 查詢是 thread-safe(透過 AppHandle)。
替代:用 NSWorkspace frontmostApplication 比對 bundle id → 需額外原生碼;Tauri `is_focused()` 已足夠。

### Decision 3: 結果 → HUD
採用:
- `Inserted` → dispatch `success`(text + message「已插入」)。
- `CopiedToClipboard` → `success`(text + message「已複製到剪貼簿」)。
- `Failed(SecureInputBlocked)` → `failed-with-text`(preserved=text、message「偵測到安全輸入欄位,文字已保留」)。
- `Failed(other)` → `failed-with-text`(preserved=text、message 用 `connection_message`)。
- `SkippedEmpty` → `empty`。
理由:沿用既有 HUD 狀態與救援卡;失敗一律保留文字,使用者可 Copy/Retry。

### Decision 4: 救援卡 Retry = 使用者觸發 pasteboard fallback
採用:HUD 救援卡 Retry 按鈕呼叫 `retry_insertion(text)` command → `MacosInsertionAdapter::pasteboard_fallback_user_initiated(text)`(⌘V + clipboard save/restore);成功 → dispatch success「已插入」、失敗 → 仍 failed-with-text。Copy → 前端 Web Clipboard 複製 preserved。
理由:救援卡終於名副其實。pasteboard fallback 屬「使用者明確觸發」才動剪貼簿(符合 system-text-insertion 既有 Decision)。
注意:`retry_insertion` 改為帶 `text: String` 參數(現為無參 no-op seam)。

### Decision 5: 在 src-tauri 加 `nyvox-platform-macos` 相依
採用:`src-tauri/Cargo.toml` 新增 workspace path dep。非 macOS build 用 crate 既有 stub(回 `PlatformNotSupportedYet`)。
理由:command/recognition 需要 adapter 型別。

## Risks / Trade-offs

- **[Accessibility 權限]** CGEvent Unicode 注入需要 Accessibility 權限;未授權時 CGEventPost 靜默無效或失敗。Mitigation:onboarding 權限步驟已列 Accessibility;插入若無效,使用者可從救援卡 Copy。實機驗證列入 smoke;必要時偵測並提示。
- **[is_focused 時序]** 辨識需數秒,期間使用者可能切換視窗;插入當下的前景才是真正目標。用插入「當下」查詢 focus 最準。可接受。
- **[Secure Input 欄位]** 密碼欄等 → `SecureInputBlocked`,保留文字、不插入。已由 adapter 處理。
- **[clipboard-only 與剪貼簿]** clipboard-only 直接覆蓋使用者剪貼簿(預期行為);auto-insert 主路徑(CGEvent)不碰剪貼簿,只有 Retry 的 pasteboard fallback 才動且有 save/restore。

## Migration Plan

1. 加 `nyvox-platform-macos` 相依。
2. `run_recognition` 成功路徑:算 focus target → effective mode → `insert_text` → 依 status dispatch HUD。
3. `retry_insertion(text)` command 接 `pasteboard_fallback_user_initiated`;HUD 救援卡恢復 Retry。
4. success message 區分已插入/已複製。
5. 驗證:`cargo test`/`cargo check`/`pnpm build`/`openspec validate`;桌面冒煙(需 Accessibility 權限 + 真實 app,user)。
6. rollback = git revert。

## Open Questions

- **auto-insert 失敗(非 Secure Input)時要不要自動退 pasteboard?** MVP 不自動(避免未經同意動剪貼簿);留給使用者按 Retry。符合既有 insertion Decision。
- **clipboard-only 成功後要不要提示「已複製,請自行貼上」?** MVP success message 寫「已複製到剪貼簿」即可。
- **Accessibility 未授權的明確偵測?** MVP 先靠插入無效 + 救援卡;精準偵測(AXIsProcessTrusted)留待診斷強化。
