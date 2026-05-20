## Why

UI、設定、HUD 視窗、辨識連線測試都好了,但**核心是空的**:按熱鍵不會錄音,HUD 只能靠 `show_hud` 手動叫出來。core 已經備好所有擷取原語(`BoundedAudioBuffer`、`normalize_to_canonical_audio`、`EnergyVoiceActivityDetector`、`rms_dbfs`、`CoreVoiceCaptureSession` 狀態機),但沒有任何東西在驅動它們。

這個 change 補上「會跑的那一半」的第一步:**註冊全域熱鍵 + 用 cpal 擷取麥克風 + 驅動 core session + 把真實事件餵給 HUD**。做完之後,按下熱鍵 HUD 會真的浮現、顯示即時音量波形、放開/再按結束錄音。辨識(呼叫 endpoint)與文字插入留給後續 change,本 change 在 segment 產生後以 seam 收尾。

## What Changes

- 新增 capability `voice-capture-runtime`:定義 macOS 上「熱鍵啟動 → 擷取 → 驅動 session → 餵 HUD → 在 segment 備妥時交棒」的執行期行為契約。
- `src-tauri` 新增依賴 `tauri-plugin-global-shortcut`(全域熱鍵)與 `cpal`(麥克風擷取)。
- 註冊全域熱鍵,接 `ShortcutState::Pressed/Released`,依 `activation_mode`(push-to-talk = 按住錄、放開停;toggle = 按一下開、再按關)驅動 `CoreVoiceCaptureSession`。
- cpal 開輸入串流,取裝置原生 sample rate / channels,將 frame 經 `normalize_to_canonical_audio` 轉成 canonical 16 kHz mono i16,餵 `BoundedAudioBuffer`;用 `rms_dbfs` 算正規化音量,節流後以 `audio-level` 事件送 HUD。
- 一條 capture worker thread 持有 session + buffer + VAD,接收 hotkey 指令與音訊 frame,呼叫既有 `dispatch_session_event` 廣播狀態/音量/結束給 HUD;`cancel_active_session` 接到真的 session 取消。
- segment 交棒 seam:錄音停止 → 組 `AudioSegment` → 進入 recognizing → 呼叫 `on_segment_captured`(本 change 僅記錄時長/數量並讓 HUD 收尾,辨識由後續 change 實作)。
- macOS 麥克風權限:`tauri.conf.json` 的 bundle 設定加入 `NSMicrophoneUsageDescription`;首次擷取由系統跳 TCC 授權。
- 預設熱鍵調整:`tauri-plugin-global-shortcut`(global-hotkey crate)只支援 accelerator 組合鍵,**無法註冊單一修飾鍵 RightOption**;MVP 預設改為可註冊的組合鍵,並把「按住右 Option 講話」標記為後續(需 CGEvent flagsChanged tap + Input Monitoring)。Input 設定頁文案同步更新。

## Capabilities

### New Capabilities
- `voice-capture-runtime`: macOS 上把全域熱鍵與麥克風擷取接到 core voice session,並把即時狀態/音量/結束餵給 HUD、在 segment 備妥時交棒的執行期能力。

### Modified Capabilities
<!-- 無 requirement 變更。沿用 voice-capture-session 的狀態機契約與 voice-input-hud-window 的顯隱語意;本 change 只新增「驅動它們的執行期」。預設熱鍵值調整屬設定預設,不改 voice-input-settings-shell 的 requirement。 -->

## Impact

- **Rust**：`src-tauri` 新增 `tauri-plugin-global-shortcut`、`cpal` 相依;`lib.rs` 新增 capture worker、hotkey 註冊、session 驅動、`on_segment_captured` seam;`cancel_active_session` 改接真實 session。
- **設定**：core `DEFAULT_HOTKEY` 由 `RightOption` 改為可註冊的組合鍵(例如 `CmdOrCtrl+Shift+Space`);Input 設定頁顯示與文案調整。
- **權限**：新增 `NSMicrophoneUsageDescription`;首次錄音觸發系統授權;缺權限時 session 以既有 `PermissionMicrophoneMissing` 走失敗並由 HUD/診斷呈現。
- **行為**：本 change 後「按熱鍵 → HUD 顯示錄音 + 波形 → 停止」可端到端;**尚不會產生文字**(辨識/插入為後續 change)。
- **非目標**：不呼叫辨識 endpoint(下一個 change)、不做文字插入(再下一個)、不實作右 Option 修飾鍵 push-to-talk、不支援 Windows、不做麥克風裝置選擇 UI。
- **相依風險**：cpal 在 macOS 走 CoreAudio,callback thread 模型;global-hotkey 對組合鍵的 Pressed/Released 行為需驗證(push-to-talk 仰賴 Released 事件)。
