## Context

擷取鏈已完成(`src-tauri/src/capture.rs`):capture worker 停止錄音後組 `AudioSegment`,若有語音就呼叫 `on_segment_captured(&segment)`(目前只 `eprintln!` 時長)。HUD 由 `dispatch_session_event` 顯隱,已支援 `recognizing`(顯示 partial)、`failed-with-text`(救援卡)、`success`、`empty` 等狀態。

engine 端 `nyvox-engine-openai::OpenAiCompatibleEngine` 已具備:
- `transcribe_batch(&AudioSegment, &RecognitionOptions) -> Result<TranscriptResult, StableErrorCode>`
- `transcribe_stream(&AudioSegment, &RecognitionOptions, partial: &mut dyn FnMut(TranscriptResult)) -> Result<TranscriptResult, StableErrorCode>`
  - 內部:`stream=true` SSE,消費 delta/done;`partial_transcripts == false` 走 batch;SSE 失敗依情況 downgrade/recover 到 batch;429/5xx 退避;**阻塞**呼叫。
- `diagnostics() -> RecognitionDiagnosticsSnapshot`(重試、rate-limit、降級、batch-recovery)。

`TranscriptResult { text, finality, language, timing, model, .. }`。後處理:core `TextPostProcessor::process_final(&str, &TextProfile) -> PostProcessedText`(`BasicTextPostProcessor`)。

憑證/設定:`current_credential(app)`、`load_settings(app)`、`test_recognition_connection` 已示範如何組 `OpenAiCompatibleConfig`。

## Goals / Non-Goals

**Goals:**
- segment → engine 辨識;SSE partial 即時餵 HUD(`partial-transcript`)。
- 最終文字後處理後以 HUD `success` 呈現(讓「語音→文字」可端到端驗證)。
- 不卡 capture worker:辨識在獨立 thread;支援取消與「辨識中又開新 session」的競態。
- 錯誤/空輸入有穩定呈現;診斷可取。

**Non-Goals:**
- 文字插入 / clipboard(下一個 change)。
- Realtime WebSocket、本機辨識、改 engine 內部、麥克風裝置選擇。

## Decisions

### Decision 1: 辨識在獨立 recognition thread,不在 capture worker 內阻塞
採用:capture worker 在停止-有語音時:`session.stop()` → dispatch `recognizing` → **spawn 一條 recognition thread**(move：segment、AppHandle、settings 快照、generation token),worker 立刻回到可接指令狀態(下次按鍵會建新 session)。
理由:`transcribe_stream` 阻塞且含退避,可能數秒;在 worker 內跑會卡住取消與新 session。
替代:worker 內同步辨識 → 實作簡單但辨識期間 cancel 無效、UX 差。

### Decision 2: generation/cancel token 處理競態
採用:一個共享 `Arc<AtomicU64> recognition_gen`。spawn 前 `let gen = recognition_gen.fetch_add(1)+1`。recognition thread 在「dispatch partial / 最終結果」前比對 `recognition_gen.load() == gen`;不符就**安靜丟棄**(已被取消或被新 session 取代)。`cancel_active_session` 與 worker 開新 session 時都 bump `recognition_gen`(使進行中的辨識輸出失效),並由既有路徑 dispatch `cancelled`。
理由:engine 呼叫本身不可中斷(阻塞 HTTP);用 token 讓「過期」結果不污染 HUD,是最務實的取消語意。
注意:partial callback 在 engine thread 內被高頻呼叫,token 比對需便宜(atomic load)。

### Decision 3: 串流以 settings 決定;callback 直接 dispatch partial
採用:`options.partial_transcripts = settings.partial_transcripts`。呼叫 `transcribe_stream(segment, options, &mut |tr| { if gen 有效 { dispatch partial-transcript(tr.text) } })`。partial 不做後處理(避免中途忽明忽暗);只有最終文字做 `process_final`。
理由:符合 engine 既有「partial 穩定性」設計與 spec(partial 不可呈現不一致中間態)。

### Decision 4: 最終呈現走 HUD success + text;插入延後
採用:辨識成功 → `process_final` → dispatch `success` 帶 `text=最終文字`;`HudRoot` 的 success 狀態顯示該文字(短暫)後由既有 hide-soon 收起。本 change **不插入**。
理由:讓里程碑可獨立驗證(看得到辨識結果);插入是下一個 change,屆時把「success 顯示」換/補成實際輸出。
HUD 變更很小:success 狀態多顯示一行文字(payload.text 既有欄位)。

### Decision 5: 錯誤與空輸入
採用:`transcribe_stream` 回 `Err(code)`:若先前有 partial → dispatch `failed-with-text`(preserved = 最後 partial、error_code = code);若無 partial → 同樣 `failed-with-text` 帶 code、preserved 空(沿用 capture 失敗呈現)。engine 回成功但文字為空 → dispatch `empty`。錯誤碼→訊息沿用 `connection_message`。
理由:沿用既有 HUD 救援卡與錯誤碼語意,不另造。

### Decision 6: engine config 組裝共用
採用:抽 `build_engine_config(&settings, &credential) -> OpenAiCompatibleConfig` helper,給 `test_recognition_connection` 與辨識共用,確保測試連線與真實辨識用同一組裝(同 endpoint 推導、auth、language)。
理由:單一真實來源,避免兩處 drift。

## Risks / Trade-offs

- **[取消只能「丟棄結果」而非真停 HTTP]** engine 呼叫不可中斷 → 取消後請求仍在背景跑到結束(浪費一點用量)。Mitigation:token 讓 UI 立即回應(cancelled + hide),結果丟棄;可接受。未來 Realtime/可中斷傳輸再改善。
- **[recognition thread 與 app 生命週期]** 多次快速講話會 spawn 多條 thread。Mitigation:token 確保只有最新一條的輸出生效;thread 自然結束(短命)。量不大。
- **[partial callback 在 engine 執行緒]** dispatch 到 HUD 從非主執行緒 → Tauri emit/window 操作需 thread-safe(AppHandle 是)。已於 capture 驗證可行。
- **[後處理只做最終]** partial 不後處理,最終才轉繁中/排版 → partial 與最終可能略有差異(預期行為,spec 允許)。
- **[網路慢時 success 遲遲不來]** HUD 停在 recognizing(spinner)。Mitigation:engine 有 timeout;逾時走 failed-with-text。

## Migration Plan

1. 抽 `build_engine_config` helper(test-connection 改用,確認不回歸)。
2. `on_segment_captured` 改為 spawn recognition thread + token;接 `transcribe_stream`/batch。
3. partial → HUD;final → process_final → HUD success(text);error/empty 分支。
4. `cancel_active_session` + 開新 session bump token。
5. HudRoot：success 顯示文字。
6. 驗證:`cargo test`(token/分支純函式可測)、`cargo check`、`pnpm build`、`openspec validate --strict`;桌面冒煙(需真實 endpoint + 麥克風,user)。
7. rollback = git revert。

## Open Questions

- **success 顯示文字多久?** 沿用既有 ~600ms hide-soon 可能太短讀不完。MVP 先延長 success 的顯示(例如 1.5–2s)或在插入 change 才定;先用較長的固定值。
- **多段(VAD 分段)辨識?** 目前 capture 是整段單一 segment;多段串流辨識留待 VAD 分段里程碑。
- **vocabulary 來源?** MVP 用空 vocabulary(`BasicTextPostProcessor::default()`);使用者詞彙 UI 後續。
