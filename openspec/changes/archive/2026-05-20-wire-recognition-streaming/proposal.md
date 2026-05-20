## Why

`wire-hotkey-mic-capture` 已經能「按熱鍵 → 錄音 → HUD 波形 → 停止」並把擷取好的 `AudioSegment` 交給 `on_segment_captured` seam,但那個 seam 目前只印時長、**不會產生文字**。`nyvox-engine-openai` 早就把 batch 與 **SSE streaming**(`transcript.text.delta`/`.done`、429/5xx 退避、SSE 失敗自動 fallback 到 batch)都實作好了。現在要把 seam 接上 engine,讓使用者講完話 HUD 會即時顯示 partial transcript、最後顯示辨識結果。

文字插入(打到游標)留給下一個 change;本 change 先把「語音 → 文字」這段串起來並在 HUD 呈現。

## What Changes

- 新增 capability `voice-recognition-runtime`:定義「擷取完成的 segment 交給辨識 engine、串流 partial 餵 HUD、後處理產出最終文字、錯誤/取消處理」的執行期契約。
- 把 `on_segment_captured` 從「印時長」換成真正的辨識:用 settings + 憑證組 `OpenAiCompatibleEngine`,呼叫 `transcribe_stream`(partial callback 即時送 HUD `partial-transcript`),`settings.partial_transcripts === false` 時走 batch。
- 辨識在**獨立的 recognition thread** 執行,不卡 capture worker(可繼續按熱鍵/取消);用 generation/cancel token 處理「辨識中被取消或開新 session」的競態。
- 最終文字經 core 後處理(`TextPostProcessor::process_final`,繁中優先 + 中英混排)後,以 HUD `success` 狀態顯示辨識結果(短暫呈現後收起)。
- 錯誤(auth/網路/逾時/incompatible)→ HUD `failed-with-text` 顯示已產生的 partial(若有)+ stable error code;空辨識 → empty。
- 辨識計時/重試/降級等診斷取自 `engine.diagnostics()`。

## Capabilities

### New Capabilities
- `voice-recognition-runtime`: 把擷取 segment 接到 OpenAI-compatible engine、串流 partial 至 HUD、後處理產出最終文字、並處理取消/錯誤的執行期能力。

### Modified Capabilities
<!-- 無 requirement 變更。沿用 speech-recognition-engine(transcribe_batch/stream 行為)、text-post-processing、voice-input-hud-window(partial/recovery 呈現)既有契約;HUD 在 success 顯示最終文字屬本 capability 的呈現細節,不改 hud-window 既有 requirement。 -->

## Impact

- **Rust**：`src-tauri/src/capture.rs` 的 `on_segment_captured` 改為呼叫辨識;新增 recognition thread + cancel/generation token;`cancel_active_session` 額外取消進行中的辨識。組 engine config 的邏輯與 `test_recognition_connection` 共用(可抽小 helper)。
- **前端**：HUD `success` 狀態顯示最終文字(`HudRoot` 小調整;`SessionEventPayload.text` 既有欄位already 支援)。
- **行為**：本 change 後「講話 → HUD 即時 partial → 顯示最終文字」可端到端;**文字尚不會打到游標**(插入為下一個 change)。
- **非目標**：不做文字插入 / clipboard 輸出(下一個 change)、不接 Realtime WebSocket、不做本機辨識、不改 engine 內部。
- **相依**：無新增 crate(engine 已相依)。
