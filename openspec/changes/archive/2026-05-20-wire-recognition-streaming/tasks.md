## 1. Shared engine config helper

- [x] 1.1 抽 `build_engine_config(settings: &VoiceInputSettings, credential: &ApiKeyCredential) -> OpenAiCompatibleConfig`(endpoint/model/api_key/language 對齊),放在可被 `test_recognition_connection` 與辨識共用之處
- [x] 1.2 `test_recognition_connection` 改用 `build_engine_config`(行為不變,確認不回歸)

## 2. Recognition runtime in capture worker

- [x] 2.1 在 capture worker 加共享 `Arc<AtomicU64> recognition_gen`(cancel/generation token);worker 開新 session(begin_recording)與 `on_cancel` 時 `fetch_add` 使進行中辨識失效
- [x] 2.2 `cancel_active_session` 路徑同樣 bump token(經 worker 的 Cancel 指令）
- [x] 2.3 停止-有語音路徑:`session.stop()` → dispatch `recognizing` → spawn recognition thread(move segment、AppHandle、settings 快照、credential、gen token),worker 立即回到可接指令

## 3. Engine call + HUD streaming

- [x] 3.1 recognition thread:`build_engine_config` → `OpenAiCompatibleEngine::new`;缺設定/憑證 → dispatch failed-with-text(`ConfigurationMissing`/`CredentialMissing`)
- [x] 3.2 `options.partial_transcripts = settings.partial_transcripts`;呼叫 `transcribe_stream(&segment, &options, &mut partial_cb)`;partial_cb 在 token 仍有效時 dispatch `partial-transcript`(帶 `text`),不做後處理
- [x] 3.3 成功:`process_final`(`BasicTextPostProcessor::default()` + `TextProfile` 由 language 決定)→ 若 token 有效 dispatch `success`(帶最終 `text`);空文字 → dispatch `empty`
- [x] 3.4 失敗:`Err(code)` → token 有效時 dispatch `failed-with-text`(preserved=最後 partial 或空、`error_code`=code、message 用 `connection_message`)
- [x] 3.5 token 失效(被取消/新 session)時,partial 與最終/錯誤一律安靜丟棄,不碰 HUD
- [x] 3.6 記錄 `engine.diagnostics()` 結果(eprintln 或既有診斷出口),不含音訊/secret
- [x] 3.7 （實測修正）`transcribe_stream` 回 `StreamingFailed` 時自動退回 `transcribe_batch` 一次再判定,避免串流不佳的 provider/model 直接死路;失敗 payload 帶可讀 `message`(`connection_message`),HUD recovery 卡改顯示真實原因而非寫死「插入失敗」,無 preserved 文字時不顯示空白可複製框

## 4. HUD success shows text

- [x] 4.1 `HudRoot`:`success` 狀態顯示 `view`(最終 transcript text);沿用 reducer 既有 `partial`/text 流(success payload 帶 text)
- [x] 4.2 success 顯示時間:延長至約 1.5–2s 再收(避免太快讀不到)— 由 Rust `schedule_hide` 延遲或前端呈現決定,擇一並註明

## 5. Validation

- [x] 5.1 `cargo test --workspace`(token/分支等純函式可測)、`cargo check --workspace` 無 warning
- [x] 5.2 `pnpm --dir ui build` 通過
- [x] 5.3 `openspec validate wire-recognition-streaming --strict`
- [x] 5.4 桌面冒煙:講話 → HUD 顯示辨識文字（含 StreamingFailed→batch 退回)— user 實機確認 happy path OK（2026-05-20)；其餘分支(cancel/empty/關 partial)留待後續隨插入 change 一併再測
