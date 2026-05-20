## 1. Dependency

- [x] 1.1 `src-tauri/Cargo.toml` 新增 `nyvox-platform-macos`(workspace path dep);`cargo check -p nyvox-tauri` 通過

## 2. Insert on recognition success

- [x] 2.1 `capture.rs` recognition 成功(非空)路徑:`process_final` 後、token 仍有效時,計算 focus target —— 查 `main`/`hud` 視窗 `is_focused()`,任一真 → `FocusTarget::NyvoxWindow`,否則 `ExternalApplication`(用既有 `focus_target_for_label` 或等效）
- [x] 2.2 `let mode = output_mode_for_focus(settings.output_mode, target)`;`MacosInsertionAdapter.insert_text(InsertionRequest { text, output_mode: mode })`
- [x] 2.3 依 `InsertionResult.status` dispatch HUD:`Inserted` → success(text, message「已插入」);`CopiedToClipboard` → success(text, message「已複製到剪貼簿」);`SkippedEmpty` → empty
- [x] 2.4 `Failed(SecureInputBlocked)` → failed-with-text(preserved=text、message「偵測到安全輸入欄位,文字已保留」);`Failed(other)` → failed-with-text(preserved=text、message 用 `connection_message`)
- [x] 2.5 取消競態:插入前再次確認 token 有效;失效則不插入、不 dispatch

## 3. HUD recovery retry

- [x] 3.1 `retry_insertion` command 改為帶 `text: String` 參數 → `MacosInsertionAdapter::pasteboard_fallback_user_initiated(text)`;成功 → dispatch success「已插入」、失敗 → failed-with-text 保留文字
- [x] 3.2 HUD 救援卡恢復 Retry 按鈕:呼叫 `retryInsertion(preserved)`;Copy 既有(Web Clipboard 複製 preserved);`api.ts` 的 `retryInsertion` 改帶 text 參數
- [x] 3.3 success toast 顯示 message(已插入 / 已複製);沿用 success 顯示 text 與較長 hide 延遲

## 4. Validation

- [x] 4.1 `cargo test --workspace`、`cargo check --workspace` 無 warning
- [x] 4.2 `pnpm --dir ui build` 通過
- [x] 4.3 `openspec validate wire-text-insertion --strict`
- [x] 4.4 桌面冒煙(核心路徑):游標放文字編輯器 → 講話 → 文字插入(dev 期透過授權「終端機」輔助功能,讓 dev binary 繼承穩定授權,跨 rebuild 不掉)。clipboard-only / self-window / 密碼欄 SecureInputBlocked 救援等次要情境隨無障礙引導 change 一併驗證
