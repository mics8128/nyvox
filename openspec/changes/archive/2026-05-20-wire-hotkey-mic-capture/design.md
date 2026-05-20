## Context

core(`nyvox-core`)已是「contract + 純邏輯」齊備但**沒有執行期**:

- `CoreVoiceCaptureSession`(`session/mod.rs`):狀態機,`start`/`stop`/`handle_hotkey_pressed`/`handle_hotkey_released`/`emit_audio_level`/`vad_silence_finalizes_segment`/`complete_silence_only`/`fail`/`cancel`/`begin_reset`…,事件透過內部 queue + `next_event()` 取出(`SessionEvent { sequence, session_id, kind }`)。
- `audio.rs`:`BoundedAudioBuffer`(min/max/pre-roll/post-roll、`push_samples`、`segment_with_context`)、`normalize_to_canonical_audio(id, interleaved_i16, CapturedAudioFormat{sample_rate_hz, channels})`(downmix + 線性 resample 到 16 kHz mono i16)、`rms_dbfs`。
- `vad.rs`:`EnergyVoiceActivityDetector` / `EnergyVadConfig` / `VoiceActivity`。
- 設定:`VoiceInputSettings { activation_mode, hotkey, capture_limits, … }`,持久化已可用。

Tauri 端(`src-tauri/src/lib.rs`)已有 HUD 顯隱與廣播 seam:`dispatch_session_event(&AppHandle, SessionEventPayload)`(依 `hud_state` show/hide + `emit_to("hud","session-event")`)、`cancel_active_session`、`focus_target_for_label`。目前 `cancel_active_session` 只是 dispatch 一個 cancelled;沒有真的 session 在跑。

缺的是「驅動者」:全域熱鍵 + 麥克風串流 + 一個持有 session 的 worker。

## Goals / Non-Goals

**Goals:**
- 按下設定的熱鍵 → 啟動 `CoreVoiceCaptureSession` → HUD 顯示 recording。
- cpal 擷取麥克風,轉 canonical 16 kHz mono i16,餵 buffer;即時音量(`rms_dbfs` 正規化)節流送 HUD 波形。
- push-to-talk(按住錄/放開停)與 toggle(按一下開/再按關)兩種模式皆可。
- 停止時組 `AudioSegment`,進入 recognizing,呼叫 `on_segment_captured` seam(本 change 收尾、不辨識)。
- `cancel_active_session` 真的取消進行中的 session。
- 缺麥克風權限時走 `PermissionMicrophoneMissing`,HUD/診斷可見。

**Non-Goals:**
- 不呼叫辨識 endpoint(下一個 change:把 `on_segment_captured` 接到 `nyvox-engine-openai`)。
- 不做文字插入(再下一個 change)。
- 不實作「按住右 Option」修飾鍵 push-to-talk(需 CGEvent flagsChanged tap;future)。
- 不做麥克風裝置選擇 UI、不支援 Windows。

## Decisions

### Decision 1: 熱鍵抽成可換層,MVP 用組合鍵實作
採用:定義一個 `HotkeySource` 介面(emit `HotkeyIntent::{Pressed, Released}`,worker 再依 `activation_mode` 轉成 Start/Stop/Toggle),把「怎麼偵測熱鍵」與「偵測到之後做什麼」徹底解耦。
- **本 change 的實作**:`GlobalShortcutHotkeySource` —— 用官方 `tauri-plugin-global-shortcut`(底層 global-hotkey crate)註冊 accelerator,handler 把 `ShortcutState::Pressed/Released` 轉成 `HotkeyIntent`。
- global-hotkey **不支援單一修飾鍵**(現有預設 `RightOption` 無法註冊)→ MVP `DEFAULT_HOTKEY` 改為可註冊組合鍵(`CmdOrCtrl+Shift+Space`);push-to-talk 靠「按住組合鍵」(Released 事件)。
- **後續 change** 只要新增 `CGEventTapHotkeySource`(flagsChanged 偵測右 Option,需 Input Monitoring)實作同一個 `HotkeySource` 介面,即可換成「按住右 Option 講話」,**不動 worker / cpal / session / HUD**。
理由:使用者要的修飾鍵 UX 終究要做,但它只是「最前端、可抽換的一小塊」;先用零額外權限的組合鍵把整條 capture→HUD 打通,並用介面把換手成本壓到最低(換實作而非改架構)。
替代:現在就做 CGEvent tap → 多扛 FFI + CFRunLoop + 開發期 TCC 重勾的麻煩,且會拖慢這個 change 的驗證。

### Decision 2: 單一 capture worker thread 擁有 session/buffer/VAD
採用:啟動時 spawn 一條長駐 worker thread,持有 `CoreVoiceCaptureSession` + `BoundedAudioBuffer` + VAD;對外用 `mpsc::Sender<CaptureCommand>` 溝通(`Start`/`Stop`/`Cancel`/`AudioFrame(Vec<i16>, format)`)。worker 是唯一改 session 狀態的地方,避免鎖競爭。
理由:cpal callback、hotkey handler、cancel command 來自不同執行緒;集中到單一 owner 最單純、最不易出 race。
替代:`Arc<Mutex<Session>>` 多方共改 → 鎖與事件順序難維護。

### Decision 3: cpal callback 只搬資料,不碰 session
採用:cpal input stream 的 callback 把樣本(轉成 i16)透過 channel 丟給 worker;不在 callback 內做 VAD/狀態轉換(callback 是即時執行緒,不能阻塞/鎖)。
worker 收到 frame → `normalize_to_canonical_audio` → `push_samples` → 累積到一個「level 視窗」算 `rms_dbfs` → 節流(如每 ~50–80ms)`emit_audio_level` → `dispatch_session_event`。
理由:符合即時音訊執行緒守則;音量事件本就 drop-tolerant(core 已支援)。

### Decision 4: SessionEvent → SessionEventPayload 映射在 worker
採用:worker 每次操作後 drain `session.next_event()`,把 core `SessionEventKind` 映射成既有 `SessionEventPayload`(`hud_state` 由狀態/事件種類推導),呼叫 `dispatch_session_event`。
- `StateTransition{to: Recording}` → `recording`(show)
- `AudioLevel{normalized_level}` → `audio-level`(帶 normalized_level)
- `StateTransition{to: Recognizing}` → `recognizing`
- `StateTransition{to: Completed}`(本 change 的空辨識收尾)→ `empty` 或 `success`(hide-soon)
- `StateTransition{to: Cancelled}` → `cancelled`;`Failed` → `failed-with-text`(無文字時 `empty`)
理由:HUD 端已能吃這些 `hud_state`;映射集中在 worker,單一真實來源。

### Decision 5: 停止後 `on_segment_captured` seam,本 change 不辨識
採用:停止路徑 → `buffer.segment_with_context(...)` 產生 `AudioSegment` → `session` 進入 recognizing → 呼叫 `on_segment_captured(segment)`;本 change 的實作只記錄 segment 時長/取樣數到診斷,然後讓 session `complete`(辨識為空)→ HUD 顯示「已擷取 Xs(辨識待接)」短暫提示後收起。
理由:讓「熱鍵+擷取」成為可獨立驗證、可 demo 的里程碑;下一個 change 把 seam 換成真正呼叫 engine,不動擷取碼。
替代:等辨識一起做 → change 過大、不好驗證。

### Decision 6: 權限與 readiness
採用:`tauri.conf.json` bundle 加 `NSMicrophoneUsageDescription`;啟動 session 前用 core `ReadinessReport`/權限檢查;cpal 開串流失敗(無裝置/未授權)→ `PermissionMicrophoneMissing` 或 `DeviceUnavailable`,session `fail`,HUD 呈現。首次擷取由系統跳 TCC。
理由:沿用 core 既有錯誤碼與 HUD 失敗呈現,不另造一套。

## Risks / Trade-offs

- **[global-hotkey 組合鍵 Released 行為]** push-to-talk 仰賴 Released;若某些組合鍵在 macOS 不發 Released → push-to-talk 失準。Mitigation:tasks 先做熱鍵 PoC 驗證 Pressed/Released;若不可靠,push-to-talk 模式改用 toggle 語意並在 UI 註明,或限定某些鍵。
- **[cpal 原生格式多樣]** 裝置可能給 f32/i16、各種 sample rate/channels。Mitigation:統一在 callback 轉 i16 interleaved,交給 `normalize_to_canonical_audio` 處理 downmix/resample(已測 stereo 48k→16k mono)。
- **[即時執行緒阻塞]** 在 cpal callback 做重活會破音。Mitigation:callback 只 push 到 channel(Decision 3)。
- **[預設熱鍵變更影響既存使用者]** 改 `DEFAULT_HOTKEY` 只影響新預設;已存設定沿用舊值(可能是無法註冊的 RightOption)→ 註冊失敗要有 fallback:註冊失敗時記錄診斷並提示使用者改設可用熱鍵(設定編輯 UI 為後續,MVP 先 fallback 到預設組合鍵並提示)。
- **[worker 與 app 生命週期]** worker thread 需隨 app 結束收斂;cpal stream 在 Cancel/Stop 後要確實 drop。Mitigation:worker 持有 stream handle,Stop/Cancel 時 drop;app 退出時送終止指令。

## Migration Plan

1. 熱鍵 PoC:加 `tauri-plugin-global-shortcut`,註冊組合鍵,log Pressed/Released,驗證 macOS 行為(對應 Risk 1)。
2. cpal PoC:列舉預設輸入裝置、開串流、印格式、把 RMS 印出來,確認能拿到音訊。
3. 接 worker:session + buffer + VAD,串 hotkey 與 audio frame,接 `dispatch_session_event`。
4. 收尾 seam + 權限 + cancel 真接。
5. 驗證:`cargo test`(worker 映射/狀態純邏輯可單元測)、`cargo check`、`pnpm build`、`openspec validate --strict`;桌面冒煙(需 GUI + 麥克風,user 跑)。
6. rollback = git revert;無 release。

## Open Questions

- **預設組合鍵要用哪個?** 候選 `CmdOrCtrl+Shift+Space`(可能與輸入法切換衝突)/ `CmdOrCtrl+Shift+D`。MVP 先 `CmdOrCtrl+Shift+Space`,衝突再調;之後熱鍵自訂 UI 讓使用者改。
- **toggle 下 VAD 靜音是否自動分段?** core 支援;MVP 先不靠 VAD 自動結束,單純由熱鍵控制起停,VAD 僅供音量/未來分段。先簡單。
- **`on_segment_captured` 的 segment 切法**:單一 utterance(整段)還是多段?MVP 先整段(stop 時一次 `segment_with_context`),多段留待 VAD 分段里程碑。
