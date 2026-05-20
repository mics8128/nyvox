## Context

Nyvox 目前處於架構規劃階段，既有文件已定調為 Rust 核心、Tauri v2 設定介面，以及 MacOS IMK / Windows TSF 的系統級輸入整合。這個變更將 MVP 辨識路徑改以 OpenAI-compatible endpoint 為主，本機 Whisper.cpp 延後；同時把「高效率語音輸入」拆成可實作、可替換、可測試的模組，而不是直接把錄音、辨識、後處理與文字注入耦合在單一流程裡。

主要限制：

- 必須低延遲，使用者按下快捷鍵後要很快進入錄音狀態。
- 必須清楚揭露遠端辨識：MVP 會把音訊送到使用者設定的 OpenAI-compatible endpoint，endpoint/API key/model 由使用者設定。
- 必須跨平台，但第一版允許用文字注入 MVP 驗證核心體驗，再逐步強化 IMK/TSF。
- 必須模組化，STT 引擎、VAD、後處理、平台輸入橋接都要能獨立替換。
- 需要保留技術選型討論空間，特別是 provider 相容性、API key 儲存、VAD、partial transcript、平台優先順序、本機辨識未來擴充。
- 所有外部接口與平台 API 在實作前必須對照官方文件或可信來源查證，包含 OpenAI-compatible transcription/realtime API、MacOS Accessibility/IMK、Windows SendInput/TSF、Tauri、OS keychain/credential store、音訊擷取與 VAD 依賴。

## Goals / Non-Goals

**Goals:**

- 建立端到端語音輸入 MVP：啟動錄音、停止錄音、辨識、後處理、插入目前游標位置。
- 建立 Rust core 的清楚模組邊界：capture session、recognition engine、post processor、insertion adapter、settings/diagnostics。
- 以 OpenAI-compatible endpoint 作為第一個 STT backend，同時用 trait/interface 保留未來本機 Whisper.cpp 或其他 backend 的替換能力。
- 預設支援繁體中文與中英文混輸，並提供可測量的延遲與錯誤診斷。
- 讓 MacOS 與 Windows 平台程式碼只負責權限、熱鍵與文字注入，不承擔辨識邏輯。

**Non-Goals:**

- 不在此變更完成完整 IMK/TSF 正式輸入法發佈流程。
- 不在此變更加入帳號系統、雲端同步或跨裝置詞庫同步。
- 不在此變更承諾所有語言、所有口音、所有應用程式都達到最佳辨識率。
- 不在此變更實作本機 Whisper.cpp 辨識 backend；只保留抽象介面與後續接入空間。

## Decisions

### 1. Core-first pipeline，而不是 UI-first 實作

建立 `nyvox-core` 作為狀態機與資料流主體：

`Hotkey/Event -> VoiceCaptureSession -> SpeechRecognitionEngine -> TextPostProcessor -> SystemTextInsertion`

理由：語音輸入的可靠度與效能主要取決於錄音、辨識與後處理；UI 只應顯示狀態與設定。Core-first 可讓 CLI/integration test 先驗證體驗，不必等待完整 Tauri UI。

替代方案：先做 Tauri UI demo。缺點是容易把核心流程綁進 UI command，之後難以測試與移植。

### 2. 使用明確的 session state machine

`Idle -> Starting -> Recording -> Recognizing -> Inserting -> Completed`，錯誤或取消走 `Failed` / `Cancelled`。每個狀態發出事件給 UI 與診斷模組。

理由：語音輸入牽涉麥克風權限、音訊串流、取消、逾時與非同步辨識；明確狀態機能避免重入、雙重錄音、殘留 buffer。

替代方案：用單一 async function 串到底。缺點是例外路徑難處理，UI 也不容易顯示精準狀態。

### 3. STT 採 engine trait，OpenAI-compatible endpoint 為第一個 backend

定義 `SpeechRecognitionEngine` 抽象，輸入音訊 segment 與 recognition options，輸出 transcript、language/metadata、timing metrics 與錯誤分類。第一版 backend 使用 OpenAI-compatible speech/transcription endpoint，設定包含 base URL、API key、model、language/profile、timeout 與 optional headers。

**第一版目標 provider（驗證 matrix）**：

| Provider | Endpoint | Model | Streaming | 備註 |
|---|---|---|---|---|
| OpenAI 官方 | `https://api.openai.com/v1/audio/transcriptions` | `gpt-4o-transcribe`、`gpt-4o-mini-transcribe`、`whisper-1` | gpt-4o 系列支援 SSE `stream=true`；`whisper-1` 不支援 | 預設首選；max 25 MB、99 語言、`prompt` 可做詞彙提示 |
| OpenAI Realtime | `wss://api.openai.com/v1/realtime?intent=transcription` | `gpt-4o-transcribe` 系列 | WebSocket 推 PCM16 24 kHz、收 `conversation.item.input_audio_transcription.delta/.completed` | 後續 partial transcript 路徑採此 |
| 自架 / 第三方 OpenAI-compatible | 使用者自填 base URL | 使用者自填 | 視 provider 而定 | 必須通過 capability smoke test，否則降級為 batch-only |

任何不在這份 matrix 的 provider 都要走 capability smoke test 才能列為可選，否則設定頁僅允許 batch path。

理由：先用 OpenAI-compatible endpoint 可最快取得高準確度與可調 provider 彈性，避免前期花太多時間處理本機模型下載、硬體加速、跨平台編譯與效能調校。trait 邊界則保留未來接 Whisper.cpp、本機模型、平台原生 API 或其他 provider 的能力。

替代方案：第一版直接做本機 Whisper.cpp。優點是隱私與離線能力強；缺點是初期工程量高、模型/硬體差異大、辨識率與延遲調校時間較長。依使用者決策，本機辨識延後。

### 4. VAD 先做可替換策略，不把模型選型寫死

`VoiceCaptureSession` 只依賴 `VoiceActivityDetector` 介面。第一版可用簡單能量門檻 + 最短/最長錄音限制，接著再比較 webrtc-vad、Silero VAD、Whisper segment 策略。

理由：VAD 會強烈影響「快速」與「不要漏字」。先保留策略插槽，可以用真實錄音基準測試選型。

替代方案：立刻導入複雜 VAD 模型。缺點是增加依賴與跨平台編譯風險，還沒證明對目標語言與麥克風環境有效。

### 5. 文字後處理獨立於辨識引擎

後處理負責繁中輸出、標點、空白、中英文混輸、口語 filler 修正、使用者詞彙。STT backend 不直接處理輸入格式規則。

理由：相同辨識結果可用不同 profile 產出不同文字風格，例如正式文件、聊天、程式碼註解。後處理獨立後也方便單元測試。

替代方案：全部靠 Whisper prompt。缺點是可控性不足，模型與語言切換時行為不穩定。

### 6. 文字插入先走 adapter MVP，再逐步接 IMK/TSF

定義 `TextInsertionAdapter`。第一版用平台可行的文字注入方式驗證端到端，例如 MacOS Accessibility paste/type、Windows SendInput/clipboard-safe path。正式輸入法整合在 adapter 後續替換，不改 core。

理由：IMK/TSF 複雜度高，若一開始就做完整輸入法，會延後驗證辨識與使用體驗。adapter MVP 能快速收集延遲、相容性、權限問題。

IME 困難點：MacOS IMK 牽涉 input source 註冊、bundle/entitlement、client composition lifecycle、candidate UI、sandbox/Accessibility 權限與不同 app 的文字系統差異；Windows TSF 牽涉 COM service registration、Text Store、composition、thread apartment、focus/document manager、32/64-bit 與安裝註冊流程。兩者都容易卡在「某些 app 可用、某些 app 不可用」與系統權限/簽章問題。

替代方案：直接實作 IMK/TSF。優點是架構最終型態較正確，缺點是前期風險與除錯成本高。

### 7. 外部接口查證 gate

每個外部接口在寫實作前先建立 verification note 或決策記錄，列出官方文件連結、版本/日期、能力限制、相容性差異、錯誤碼、權限要求與最小 smoke test。沒有查證的接口只能先寫 mock/stub，不直接進入產品路徑。

理由：此專案大量依賴平台 API 與 provider API，且 OpenAI-compatible 並不代表語音/串流 API 完全相容。先查證可避免用錯 endpoint、錯誤權限模型或過時 API。

替代方案：邊寫邊試。優點是快，缺點是容易累積隱性技術債，尤其 IME/TSF/IMK 後期修正成本高。

### 8. 診斷資料只記技術 metadata，預設不保存語音內容

診斷記錄包含 state transitions、latency、provider type、endpoint host、model、device、error code、平台權限狀態。預設不保存 raw audio、API key、完整 endpoint secret 或 transcript；如果未來要加入 debug audio dump，必須由使用者手動開啟並清楚顯示。

理由：MVP 使用遠端辨識，更需要避免在本機日誌外洩敏感資料，同時讓使用者知道音訊會送到指定 provider。

替代方案：完整保存音訊與 request/response 方便 debug。缺點是隱私與 API key 外洩風險高，也會影響使用者信任。

### 9. 第一個目標平台：macOS（Apple Silicon 優先）

MVP 把所有平台特定工作集中在 macOS：global hotkey、Accessibility 文字注入、Keychain API key 儲存、麥克風權限、Info.plist usage description。Windows adapter 在 core 介面保留 stub 與測試覆蓋，但不在此變更內驗證使用者實際體驗。

理由：

- macOS 端 Tauri v2、`tauri-plugin-global-shortcut`、`tauri-plugin-keyring`、`tauri-plugin-macos-permissions`、`cpal` CoreAudio 都已驗證有可用路徑。
- IMK 是 macOS 10.5 時代的 legacy framework，整合與簽章成本高；先用 Accessibility/CGEvent 路徑驗證體驗。
- 集中一個平台可以更快收斂端到端延遲與後處理規則，避免 Windows TSF/COM 議題拖慢辨識體驗驗證。

替代方案：雙平台並行。缺點是 TSF/COM 投入高且回饋慢，會掩蓋雲端 STT 的真實體驗瓶頸。

### 10. Partial transcript：第一版採 SSE streaming，Realtime WebSocket 列為下一階段

`speech-recognition-engine` 介面同時暴露 batch 與 streaming 兩條路徑：

- **MVP 預設**：呼叫 `/v1/audio/transcriptions` 並帶 `stream=true`（僅限 `gpt-4o-transcribe` / `gpt-4o-mini-transcribe`），接收 SSE `transcript.text.delta` / `transcript.text.done` 事件，於 `Recognizing` 狀態期間把 delta 推給 UI 顯示。
- **降級**：當 provider 不支援 streaming、回應 4xx 或 capability smoke test 失敗時，自動退回 batch transcription。
- **延後**：Realtime WebSocket（PCM16 24 kHz、partial 200–400 ms）需先處理 chunk encoding、turn detection 與重連，列為下一個 milestone。

理由：使用者體驗的「延遲感」主要來自結束說話到看到第一個字的時間；SSE streaming 可在不大幅改架構的情況下將首字延遲拉近 Realtime 等級，又共用 batch 路徑的權限與檔案上傳邏輯。Realtime 路徑需要額外的串流音訊管線變更，先以介面槽位保留。

替代方案：完全只做 batch。缺點是按下停止後仍要等完整音訊上傳與推論完成，與「高效率」目標衝突。

### 11. MVP 音訊傳輸策略：canonical PCM + 可替換 upload encoder，預設 WAV

- Capture：`cpal` 以裝置原生取樣率收音，core 層 resample 為 16 kHz 單聲道 `int16`。
- Core contract：capture/session 與 recognition engine 之間傳遞 canonical `AudioSegment`（16 kHz mono signed 16-bit PCM），不把 WAV/container 寫進 core 狀態機。
- Upload encoding：OpenAI-compatible batch / SSE path 透過 `UploadAudioEncoder` 把 canonical PCM 包成 provider 可接受的 multipart payload；MVP 唯一內建 encoder 是 16 kHz mono PCM WAV。
- Encoder metadata：encoder 回傳 content type、檔名/副檔名、encoded byte size、duration 與 codec/container metadata，供 diagnostics 與 provider capability 判斷使用。
- Future encoders：保留 WebM/Opus、M4A/AAC、MP3 或 provider-specific encoder 插槽，用於長段口述、低頻寬或 provider 偏好格式；不在 MVP 實作，需先通過 capability probe 與延遲/辨識率 benchmark。
- Realtime path（未來）：走獨立 streaming transport，直接推 PCM16 24 kHz chunk；它可重用 canonical audio / resampling 概念，但不等同 batch upload encoder。

理由：

- OpenAI Transcriptions 接受 `mp3 / mp4 / mpeg / mpga / m4a / wav / webm`，WAV 不需要編碼器、無損、debug 容易、跨 provider 相容性最佳。
- 16 kHz mono int16 PCM 約 32 KB/s；60 秒約 1.9 MB，遠低於 25 MB 限制，符合 MVP 預期短句/短段語音輸入。
- 把「core canonical audio」與「upload container」拆開，可以先用 WAV 降低工程風險，又避免未來省頻寬時重寫 capture/session/recognition 介面。
- 壓縮格式會引入 encoder 依賴、跨平台編譯、container/provider 相容性與可能的辨識率變化；應在真實資料上驗證後再開。

替代方案：

- 上傳原生 sample rate WAV。缺點是檔案較大且不同麥克風差異大，會干擾跨裝置基準測試。
- 第一版直接使用 WebM/Opus 或 M4A/AAC。優點是省頻寬；缺點是增加 encoder 與 provider 相容性風險，可能拖慢 MVP。
- 在 OpenAI backend 內直接硬寫 WAV serialization。缺點是讓 backend 與 container 綁死，未來切換壓縮格式會影響 recognition interface 與測試。

### 12. 失敗安全：插入失敗時最終文字必須回到 UI

`TextInsertionAdapter` 永不靜默丟字。當 insertion 失敗、目標 app 不可用、或使用者剛好切走焦點，core 必須把 final transcript 連同錯誤回送給 UI，由 UI 提供「複製到剪貼簿」與「重試插入」兩種補救動作。

理由：雲端 STT 已花了延遲與成本完成辨識，使用者最不能接受的是「講完了但字不見」。即使在 IME 整合完成前的 MVP，也必須先解決此體感問題。

替代方案：失敗時只顯示錯誤。缺點是使用者要重講一次，會直接讓人放棄這個工具。

### 13. HUD 與 first-run onboarding 是 MVP 產品面主路徑

語音輸入期間的主要介面不是設定頁，而是輕量 HUD/pill。HUD 必須承接 `VoiceCaptureSession` 事件，顯示錄音、辨識、插入、成功、取消與失敗救援狀態；first-run onboarding 必須在第一次正式使用前完成遠端辨識揭露、endpoint/API key、權限、熱鍵與 test dictation。

MVP UI 分層：

```text
HUD / Pill              → 語音輸入當下狀態與救援
Settings / Diagnostics → 設定、權限、provider、延遲與隱私狀態
Onboarding             → 第一次使用前建立信任與可用性
Deferred Advanced      → preview-first、debug retention、完整 vocabulary manager、advanced diagnostics
```

HUD MVP 狀態：

```text
Recording    → waveform/audio level、timer、endpoint host、cancel
Recognizing  → spinner/loading、partial transcript 或 batch-only waiting
Inserting    → target app name（可安全取得時）與插入狀態
Success      → inserted/copied toast
Failed       → final/partial text recovery card，提供 Copy / Retry Insert / Close
Cancelled    → 短暫取消提示，不插入文字
```

Onboarding MVP 步驟：

1. Remote recognition disclosure：音訊會送到設定的 endpoint、API key 存 Keychain、raw audio 預設不保存。
2. Recognition setup：base URL、API key、model、language profile、capability test。
3. Permissions：Microphone、Accessibility、Input Monitoring 與 remediation。
4. Hotkey setup：預設熱鍵與 MVP activation behavior。
5. Test dictation：實際走一次 HUD、capture、recognition、post-processing 與 output mode。

Output mode MVP：先支援 `auto-insert` 與 `clipboard-only`。`preview-first` 是未來模式，MVP 可預留 enum/UI 文案但不得假裝已有完整 preview editor。Debug retention、完整 vocabulary manager、advanced diagnostics 也列為 future/deferred；MVP 預設不保存 raw audio，只提供 vocabulary hook 與 basic diagnostics。

理由：語音輸入工具若沒有當下回饋，使用者無法判斷是否正在錄音、是否卡在 provider、文字是否插入成功或失敗後能否救回。Onboarding 則是雲端辨識 MVP 的信任入口，不能只把揭露藏在設定頁。

替代方案：只做 settings window 與系統通知。缺點是語音輸入期間缺少連續狀態、partial transcript 與救援入口，體驗更像背景腳本而不是可靠輸入工具。

### 14. Hotkey activation: support push-to-talk and toggle, default push-to-talk

The session state machine accepts two activation modes selected per user: push-to-talk (hold-to-talk; release stops capture) and toggle (press to start, press again to stop). The mode is part of the input settings; default is push-to-talk because it matches the "high-efficiency, low-latency" framing of the product and gives the clearest mental model for one-shot dictation. Mode changes apply only to subsequent sessions; in-flight sessions complete under the mode they started with.

Reason: Hotkey behavior is not just UI — it changes which events terminate a session. Specifying both modes up-front avoids re-litigating stop semantics when we later add streaming or long-form capture.

Alternative: Only support toggle. Lower complexity, but loses the "press and speak briefly" pattern that competing voice input tools have trained users on.

### 15. VAD does not override hotkey in push-to-talk; finalizes segments in toggle

In push-to-talk mode VAD silence finalizes the *current utterance segment* but does not stop the session — the user's release event is the only authoritative stop signal. In toggle mode VAD silence may finalize segments while recording continues; only the user's second toggle press or the max-duration limit stops capture. Post-roll is applied on every stop path so trailing audio is not clipped.

Reason: Holding the hotkey is the user's explicit signal that they still intend to speak; auto-stopping on VAD silence while held would feel like the tool cuts them off. In toggle mode the user has no continuous signal, so VAD is the only practical way to chunk segments without dropping audio.

Alternative: VAD always wins regardless of mode. Simpler, but contradicts the held-hotkey contract and would force users to babysit timing.

### 16. Capture session emits a single ordered event stream

The capture session exposes one ordered event stream (`SessionEvent`) carrying state transitions, audio level samples (during recording), and segment-ready notifications. Every event carries a monotonically increasing sequence number. Audio level events are drop-tolerant; state transitions and segment-ready events must not be dropped. The Tauri UI layer subscribes to this stream and is the only consumer that converts events into HUD updates.

Reason: HUD and diagnostics both depend on knowing exact session state. Modeling level/state/segment as separate channels invites ordering bugs and inconsistent HUD frames. A single ordered stream with explicit drop policy gives back-pressure semantics without bespoke per-event glue.

Alternative: Separate callbacks for level vs state. Slightly cheaper to wire on day one, but produces "HUD shows recording while session already failed" races as the system grows.

### 17. Pasteboard insertion paths must save and restore the clipboard

If the macOS insertion adapter chooses a pasteboard-based path (write text → simulate ⌘V → restore), it must snapshot the prior clipboard contents and restore them within a bounded window after the paste keystroke completes. Clipboard-only output mode is the only configuration in which the final text is allowed to remain on the clipboard intentionally. Non-pasteboard adapter paths (e.g., CGEvent Unicode keyboard event) must not touch the clipboard at all.

Reason: Silently overwriting the user's clipboard is a hostile side effect and creates a second exfiltration surface for the transcript. Save/restore keeps clipboard semantics user-owned and keeps clipboard-only mode the only intentional clipboard write.

Alternative: Document the side effect and move on. Rejected — most clipboard managers and password tools would surface the transient transcript value and undermine the "audio is not persisted by default" promise.

### 18. Block injection into Secure Input Fields

When the platform reports that secure event input or a secure text entry field is active at the moment of insertion, the adapter must abort automatic injection and return a stable `SecureInputBlocked` error. The final transcript is preserved and offered through the failure-recovery surface, but no clipboard handoff happens without an explicit user action.

Reason: Secure fields are the user's strongest signal that the text they are about to type should not leak to logs, accessibility, IME, or clipboard layers. Injecting through CGEvent or pasteboard there is exactly the kind of behavior that turns the tool into a leak.

Alternative: Inject anyway and rely on the user to delete. Rejected — silently writing voice transcripts into password fields is unacceptable even as a temporary MVP behavior.

### 19. Retry policy: bounded retries on transient errors, none on auth/quota

`speech-recognition-engine` defines a single retry policy used by both batch and SSE paths:

- 5xx and connection resets: bounded retry count with exponential backoff before the engine surfaces a stable error.
- 429 with retry hint: wait the hinted delay, bounded by a configured maximum.
- 429 without retry hint: apply the configured default rate-limit backoff.
- 401 / 403 / quota exhausted: do not retry; surface a credential or quota error with remediation metadata.
- SSE failure after partials delivered with retry budget exhausted: one batch fallback attempt on the same captured audio, preserving any partial transcript already delivered.

Retry attempts, hinted delays, and downgrades are recorded in diagnostics. The HUD surfaces rate-limit waits so the user is not left wondering why recognition is paused.

Reason: Cloud transcription will hit transient 5xx, network resets, and rate limits in normal use; without an explicit policy each backend implementation will improvise. Refusing to retry auth/quota failures is just as important — quiet auto-retries on 401 burn quota and confuse the user.

Alternative: Retry everything until it works. Rejected — burns paid quota and masks systemic problems.

### 20. Silence-only captures must not be sent to the recognition engine

`VoiceCaptureSession` short-circuits the recognition call when VAD reports no speech segments above the configured energy and minimum-duration thresholds. The session ends with an empty-input result, records the short-circuit in diagnostics, and does not consume provider quota. This is independent of the existing "too short recording" guard, which only checks total wall-clock duration.

Reason: The MVP runs on paid endpoints. Sending 30 seconds of silence to OpenAI on every fat-finger hotkey press is both a cost and a privacy regression. Local short-circuit also gives the HUD a clean "no speech detected" outcome instead of a hollow transcript.

Alternative: Always send. Cheaper to implement, but trains users to expect ghost transcripts and increases provider load for nothing.

### 21. Terminal states reset to idle within a bounded window

After the session reaches Failed or Cancelled and the UI has consumed the terminal event, the capture session releases resources, drops in-memory buffers (except those explicitly preserved for an in-session retry), and returns to Idle within a bounded reset window. If the reset window elapses with resources still held, the session forces release and records a stable reset-timeout error. Hotkey activations during reset are rejected with a transient busy error rather than queued.

Reason: Without an explicit reset contract, a stuck audio device or a slow IPC consumer can leave the session pinned in a terminal state and silently break subsequent activations. Bounding the reset window makes the failure mode loud (a logged timeout) instead of quiet (the hotkey just stops working).

Alternative: Reset only on next hotkey press. Subtle but breaks "hotkey is always responsive" — the first press after a failure becomes a wasted no-op.

### 22. macOS insertion path: CGEvent primary, pasteboard+restore fallback, AXUIElement deferred

Concrete MVP narrowing of Decision 6 for macOS:

- **Primary**: `CGEventCreateKeyboardEvent` + `CGEventKeyboardSetUnicodeString`, dispatched through the HID event tap. No clipboard side effect, works in most native and Electron apps.
- **Fallback**: Pasteboard write + synthesized ⌘V with clipboard snapshot/restore per Decision 17. Used when the primary path fails to deliver (e.g., apps that filter Unicode keyboard events or require IME-routed input).
- **Deferred**: Direct AXUIElement value/text injection via `kAXValueAttribute` / `kAXSelectedTextAttribute`. Unreliable across apps that expose AX roles but don't honor value writes; high investment for narrow gain. Verification note may still investigate it, but no MVP code path.
- **Fallback trigger (MVP)**: explicit user action on the HUD failure-recovery surface ("paste instead"). Auto-detection of failed CGEvent insertion is deferred — it requires per-app heuristics or pre/post AX value comparison and is not worth blocking MVP on.

Reason: The three candidates differ by clipboard side-effect and per-app compatibility. CGEvent is the lowest-side-effect path with broad compatibility; pasteboard with proper save/restore is the most universal escape hatch. AX direct injection is the option most likely to silently misbehave per app, so it stays out of MVP. Picking the order now lets the adapter implementation and the failure-recovery UI converge before benchmarking.

Alternative: Default to pasteboard for universal compatibility. Rejected — clipboard restore is best-effort and pasteboard managers/security tools may still see the transient transcript. Reserve it as the fallback the user opts into.

## Implementation Defaults

These defaults apply across modules so independent implementations stay consistent. Each is overridable in settings or via per-build tuning, but engineering must not silently pick different values per module.

| Setting | Default | Source spec/decision | Rationale |
|---|---|---|---|
| Activation mode | push-to-talk | Decision 14, voice-capture-session | Matches one-shot dictation framing |
| Default hotkey (macOS) | Right Option (⌥) | voice-input-ui | Avoids built-in Mac dictation (Fn) and shipping Cmd-key conflicts |
| Min recording duration | 300 ms | voice-capture-session "Too short recording" | Below this is almost always accidental |
| Max recording duration | 60 s | task 3.4 | Well under 25 MB upload limit at 16 kHz mono int16 |
| Pre-roll buffer | 200 ms | voice-capture-session "Speech segment detected" | Recovers leading consonants when VAD opens late |
| Post-roll buffer | 300 ms | Decisions 14 & 15 stop paths | Preserves trailing audio on hotkey release / VAD close |
| VAD silence end-of-utterance | 700 ms | voice-capture-session "Silence ends utterance" | Industry-typical range (500–1000 ms) |
| VAD initial energy threshold | -40 dBFS | task 3.5 | Conservative for typical desk mics; tunable per device later |
| Silence short-circuit min total speech | 200 ms | voice-capture-session "Silence-only short-circuit" | Even a single syllable should pass; pure silence won't |
| Audio level event cadence | 30 Hz (~33 ms) | voice-capture-session "Capture session event stream" | Smooth waveform without IPC flood |
| Terminal-state reset window | 500 ms | voice-capture-session "Terminal-state recovery" | Resource release should be fast; surface if not |
| Network reachability probe timeout | 2 s | voice-capture-session "Network reachability gating" | Fail fast before paying full request timeout |
| Batch HTTP request timeout | 30 s | speech-recognition-engine | Covers 60 s WAV upload (~1.9 MB) on slow links |
| Batch retry count | 2 retries (3 attempts total) | Decision 19 | Standard exponential backoff |
| Batch initial backoff | 500 ms | Decision 19 | Quick first retry |
| Batch max backoff | 4 s | Decision 19 | Cap before declaring failure |
| SSE mid-stream retry count | 1 | Decision 19 | One recovery attempt, then batch fallback |
| 429 default backoff (no hint) | 2 s | Decision 19 | Polite to provider, fast enough for user |
| 429 max honored wait | 30 s | Decision 19 | Beyond this surface paused-state and let user cancel |
| Pasteboard restore window | 500 ms after paste keystroke | Decision 17 | Time for receiving app to consume paste |
| Default output mode | auto-insert | voice-input-ui "MVP output mode UI" | Matches "voice input" framing; clipboard-only is opt-in |
| Default upload encoder | `wav-pcm16` | Decision 11 | Only encoder implemented in MVP |
| Default model | `gpt-4o-mini-transcribe` | Decision 3 | Best latency/cost balance for MVP |
| Default endpoint base URL | `https://api.openai.com` | Decision 3 | Verified provider |
| Default language profile | Traditional Chinese (zh-TW) primary, English secondary | text-post-processing "Traditional Chinese output profile" | Product targets Taiwan users |
| Partial transcript display | enabled | settings spec, voice-input-ui | Cuts perceived latency; user can disable |
| Raw audio retention | off | Decision 8 | Privacy default; debug retention is opt-in future |

Values flagged with "initial" (VAD threshold, silence end-of-utterance) are explicit benchmark targets in tasks 1.5 and 3.5; they may shift after real-microphone measurement, but the default goes in at code-in time so initial behavior is uniform.

## Risks / Trade-offs

- [OpenAI-compatible provider 不完全相容] → 將 endpoint 請求/回應 mapping 模組化，加入 provider capability test 與清楚錯誤訊息。
- [網路延遲或 provider rate limit 影響輸入速度] → 設定 timeout、retry policy、短音訊壓縮/格式選擇，診斷顯示 provider latency。
- [API key 外洩風險] → 使用 OS secure storage/keychain，日誌遮蔽 secret，匯出診斷時不包含 key。
- [VAD 漏切或誤切造成漏字] → 保留 pre-roll/post-roll buffer，加入可調靜音門檻與最短錄音時間。
- [文字注入在部分 app 不穩定] → adapter 回傳相容性錯誤，診斷記錄目標 app 類型，HUD 提供 final text copy/retry，後續針對 IMK/TSF 強化。
- [IME 實作成本與平台差異超出預期] → MVP 先用 insertion adapter；IMK/TSF 需完成官方文件查證、最小 PoC、安裝/權限/簽章驗證後才進主線。
- [外部接口假設錯誤] → 每個外部 API 先建立查證紀錄與 smoke test，版本變動需更新紀錄。
- [中英文混輸空白與標點不自然] → 後處理規則獨立測試，加入使用者詞彙與 prompt/profile 設定。
- [跨平台依賴編譯困難] → 先建立 feature flags，MacOS/Windows adapter 分開建置，core 保持平台無關。
- [技術選型過早定案] → 任務中加入 benchmark 與決策記錄，不把 VAD、模型大小、雲端 fallback 寫死。
- [UI scope 膨脹拖慢 MVP] → HUD 與 onboarding 做 MVP 必要狀態；preview-first、debug retention、完整 vocabulary manager、advanced diagnostics 僅預留邊界，不在此變更完整實作。

## Migration Plan

1. 建立 core crate/module skeleton 與共用型別，現有文件不需要遷移。
2. 實作 mock engine 與 mock insertion adapter，先讓端到端流程可測。
3. 接入 OpenAI-compatible endpoint backend、API key 儲存與基本音訊擷取。
4. 接入平台文字注入 MVP、HUD/pill、first-run onboarding 與 Tauri 設定/診斷 UI。
5. 用基準測試資料調整 provider、音訊格式、VAD、後處理、HUD 狀態與平台策略。

Rollback：此變更主要新增模組與規格；若某個 backend 或 adapter 不穩定，可用 feature flag 關閉，保留 mock path 與 core API。

## Resolved Decisions (recorded above)

- 平台優先 → macOS（Decision 9）。
- Partial transcript → SSE streaming 為 MVP，Realtime WebSocket 列為下一階段（Decision 10）。
- 音訊傳輸策略 → core canonical audio 為 16 kHz mono PCM；batch/SSE 透過可替換 `UploadAudioEncoder`，MVP 預設 16 kHz mono PCM WAV；壓縮格式保留未來插槽（Decision 11）。
- 預設 provider/model → OpenAI 官方 `gpt-4o-mini-transcribe` 為 default，可在設定切換 `gpt-4o-transcribe` / `whisper-1` 或自訂 base URL（Decision 3 matrix）。
- API key 儲存 → macOS Keychain via `tauri-plugin-keyring`，環境變數作為 dev override 但 UI 揭露來源，不寫入 plain config（Decision 8 + tasks 7.2）。
- UI 主路徑 → HUD/pill 與 first-run onboarding 是 MVP 必要；preview-first、debug retention、完整 vocabulary manager、advanced diagnostics 僅預留邊界（Decision 13）。
- Hotkey activation → 支援 push-to-talk 與 toggle 兩種模式，預設 push-to-talk（Decision 14）。
- VAD vs hotkey precedence → push-to-talk 模式下 VAD 只切段不停止；toggle 模式下 VAD 可切段，使用者再次觸發或達上限才停止（Decision 15）。
- Capture event 介面 → 單一有序事件流（state transitions、audio level samples、segment-ready），audio level 為 drop-tolerant，state/segment 不得丟（Decision 16）。
- Pasteboard 注入 → auto-insert 走 pasteboard fallback 時必須 snapshot/restore 原 clipboard；非 pasteboard adapter 不得碰 clipboard（Decision 17）。
- Secure input → 偵測到 secure event input 時 abort 注入並回傳 `SecureInputBlocked`，clipboard handoff 必須使用者明確操作（Decision 18）。
- Retry 政策 → 5xx/連線錯誤 bounded backoff、429 看 retry hint、401/403/quota 不重試、SSE 失敗 budget 用完降級為單次 batch（Decision 19）。
- Silence-only short-circuit → VAD 整段無 speech 時不送雲端、不記 transcript、記錄 diagnostics（Decision 20）。
- Terminal-state reset → Failed/Cancelled 後 bounded window 內回到 Idle，逾時強制釋放並記 reset-timeout（Decision 21）。
- macOS 注入路徑 → MVP primary 為 CGEvent Unicode keyboard，fallback 為 pasteboard + clipboard 還原；AXUIElement 直接寫入延後（Decision 22）。
- Implementation defaults → 集中於「Implementation Defaults」表，所有模組共用同一組數值預設。

## Open Questions（尚未鎖定）

- VAD 第一版採簡單能量門檻、`webrtc-vad`、`voice_activity_detector`（Silero V5 / ONNX），或 Whisper segment？需要在真實麥克風與環境噪音上 benchmark。
- macOS Accessibility 注入：採 `enigo` `Key::Unicode`、直接 CGEvent FFI（Unicode keyboard event），或 pasteboard + ⌘V？三者在 CJK 與不同 app 的可靠度差異需要 PoC。
- IMK 走 standalone IME bundle 還是延後到本機辨識上線後再做？
- 本機辨識之後要採 Whisper.cpp、faster-whisper，或平台原生 SpeechAnalyzer / Speech framework？
- Windows MVP 何時開動，是先 SendInput + clipboard-safe，還是直接 TSF？
