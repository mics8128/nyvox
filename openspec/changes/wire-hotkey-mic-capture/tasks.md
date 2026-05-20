## 1. Dependencies and PoCs

- [x] 1.1 `src-tauri/Cargo.toml` 新增 `tauri-plugin-global-shortcut`(v2)與 `cpal`;`cargo check -p nyvox-tauri` 通過
- [x] 1.2 熱鍵 PoC：註冊一個組合鍵(`CmdOrCtrl+Shift+Space`),在 handler log `Pressed`/`Released`;`pnpm tauri dev` 實測 macOS 是否兩種事件都發(push-to-talk 仰賴 Released)。結果記入 `notes/global-shortcut.md`,若 Released 不可靠則回頭調整 Decision 1
- [x] 1.3 cpal PoC：列舉預設輸入裝置、開 input stream、印出原生 sample rate/channels 與即時 `rms_dbfs`,確認能取得音訊;結果記入 `notes/cpal-capture.md`

## 2. Settings: default hotkey

- [x] 2.1 core `DEFAULT_HOTKEY` 由 `RightOption` 改為可註冊組合鍵(`CmdOrCtrl+Shift+Space`);更新/檢查相關 settings 測試
- [x] 2.2 Input 設定頁與 onboarding hotkey step 文案改為顯示組合鍵;標註「按住右 Option」為後續功能

## 3. Capture worker

- [x] 3.1 定義 `CaptureCommand { Start, Stop, Cancel, AudioFrame { samples: Vec<i16>, format: CapturedAudioFormat } }` 與 worker 入口(長駐 thread,持有 `CoreVoiceCaptureSession` + `BoundedAudioBuffer` + `EnergyVoiceActivityDetector`)
- [x] 3.2 worker 主迴圈:依指令驅動 session（`start`/`stop`/`cancel`），`AudioFrame` → `normalize_to_canonical_audio` → `push_samples`；累積 level 視窗算 `rms_dbfs` → 正規化 → 節流 `emit_audio_level`
- [x] 3.3 worker 在每次操作後 drain `session.next_event()`,映射 core `SessionEventKind` → `SessionEventPayload`（hud_state 推導見 design Decision 4），呼叫 `dispatch_session_event`
- [x] 3.4 max-duration:worker 偵測 `buffer.has_reached_max_recording()` 自動 stop（等同使用者結束）
- [x] 3.5 worker 映射/狀態推導抽成純函式並加單元測試(core SessionEventKind → hud_state、silence vs segment 收尾分支),不依賴實際音訊/裝置

## 4. Hotkey + mic wiring

- [x] 4.0 定義 `HotkeySource` 介面（emit `HotkeyIntent::{Pressed, Released}`）與一個把 intent 依 `activation_mode` 轉成 `CaptureCommand::{Start, Stop}`（push-to-talk）或 toggle 切換的純函式/小狀態（可單元測試,不依賴實際熱鍵）
- [x] 4.1 實作 `GlobalShortcutHotkeySource`（`tauri-plugin-global-shortcut`）滿足 `HotkeySource`:app 啟動註冊組合鍵,handler 把 `Pressed`/`Released` 轉 `HotkeyIntent`;註冊失敗→診斷 + fallback 預設鍵。CGEvent-tap 右 Option 實作為後續 change（同介面）
- [x] 4.2 `Start` 時開 cpal input stream:callback 將樣本轉 i16 interleaved 經 channel 送 worker（callback 不碰 session）;`Stop`/`Cancel` 時 drop stream
- [x] 4.3 `cancel_active_session` command 改送 `CaptureCommand::Cancel` 給 worker（取代目前直接 dispatch cancelled）
- [x] 4.4 啟動前 readiness/權限檢查;cpal 開串流失敗 → session `fail(PermissionMicrophoneMissing | DeviceUnavailable)`,經事件映射呈現於 HUD/診斷

## 5. Segment handoff seam

- [x] 5.1 停止路徑:`buffer.segment_with_context(...)` 組 `AudioSegment` → session 進 recognizing → 呼叫 `on_segment_captured(segment)`
- [x] 5.2 本 change 的 `on_segment_captured` 實作:記錄 segment 時長/取樣數到診斷,讓 session 以非錯誤「capture 成功、辨識待接」收尾(空辨識),HUD 短暫提示後 hide
- [x] 5.3 silence-only:無語音超過門檻 → `complete_silence_only`,不呼叫 handoff,HUD 顯示 empty 後 hide

## 6. Permissions config

- [x] 6.1 `tauri.conf.json` bundle 加入 `NSMicrophoneUsageDescription`(macOS);確認 dev/build 後 Info.plist 帶到
- [x] 6.2 確認首次擷取會觸發 macOS 麥克風 TCC 授權;拒絕後的失敗路徑走 4.4

## 7. Validation

- [x] 7.1 `cargo test -p nyvox-tauri` / `cargo test --workspace`(含 worker 純函式測試)、`cargo check --workspace` 無 warning
- [x] 7.2 `pnpm --dir ui build` 通過(HUD 端無需改,但確認沒回歸)
- [x] 7.3 `openspec validate wire-hotkey-mic-capture --strict`
- [ ] 7.4 （需 macOS GUI + 麥克風）桌面冒煙:按熱鍵→HUD 顯示錄音+波形→放開/再按停止→HUD 顯示處理中→收起;授權彈窗;拒絕麥克風→失敗呈現;cancel 鈕真的停;max-duration 自動停 — 待 user
