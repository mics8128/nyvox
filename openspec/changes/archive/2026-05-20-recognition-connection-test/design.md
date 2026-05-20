## Context

剛完成的 `rework-ui-floating-hud` 讓使用者能在 onboarding / Settings 的 `RecognitionForm` 填寫並儲存 endpoint base URL、model(settings store)與 API key(macOS Keychain)。但沒有任何「現在就驗證設定」的途徑;真正的 capture runtime(熱鍵→錄音→辨識)尚未接上,所以使用者要很久以後才會發現 key/endpoint 打錯。

`nyvox-engine-openai` 已具備會打**真實 HTTP** 的探測能力:

- `OpenAiCompatibleConfig { base_url, api_key: Option<String>, model, timeout, language, prompt, headers, upload_encoder, retry }`
- `OpenAiCompatibleEngine::new(config) -> Result<Self, StableErrorCode>`
- `OpenAiCompatibleEngine::probe_capabilities(&RecognitionOptions) -> ProviderCapabilityReport`
  - 內部送一段 100ms 靜音 probe 到 `transcription_url()`,先試 batch、再試 `stream=true`
  - 回傳 `ProviderCapabilityReport { classification: Option<ProviderCapabilityClassification>, batch_supported, sse_supported, realtime_supported, warnings: Vec<String>, error: Option<StableErrorCode> }`
  - 失敗時 `classification=None, error=Some(code)`,code 來自既有的 stable error 映射(auth / rate limit / timeout / network / config 等)

src-tauri 端已有 `KeyringApiKeyStore` 與 `current_credential(app)`(env override → Keychain)。目前 src-tauri 只相依 `nyvox-core`,**尚未**相依 `nyvox-engine-openai`。

## Goals / Non-Goals

**Goals:**
- 一個 Tauri command,用目前儲存的設定 + 安全憑證做一次真實連線探測,回報穩定、可讀的結果。
- onboarding 與 Settings 的 `RecognitionForm` 都有「測試連線」按鈕與結果區。
- 不卡 UI 執行緒;明文 key 不外流到前端。

**Non-Goals:**
- 不實作錄音 / 熱鍵 / 完整辨識管線。
- 不擴充 probe 範圍(沿用 engine 既有 batch + SSE 探測);不做 Realtime 測試。
- 不在此 change 做用量上限 / 重試 UI;探測本身已有 engine 預設 timeout。

## Decisions

### Decision 1: 重用 `probe_capabilities`,不另寫輕量 ping
採用:command 直接建 `OpenAiCompatibleEngine` 並呼叫 `probe_capabilities`。
理由:它已經是「會打真實 HTTP 並映射成 stable error」的現成路徑,且和真正辨識用同一條 request 組裝(同 endpoint 推導、同 auth header、同 timeout),測得準。
替代:自己對 `/v1/models` 或 base URL 發 GET——但那不保證和辨識同路徑/同權限,可能測過了真正辨識卻失敗。

### Decision 2: 在 src-tauri 加 `nyvox-engine-openai` 相依
採用:`src-tauri/Cargo.toml` 新增 `nyvox-engine-openai`(workspace path dep)。
理由:command 需要 engine 型別。engine 已透過 `reqwest`(rustls)做 HTTP,src-tauri 不必直接相依 reqwest。
替代:把 probe 包裝成 core trait 再注入——過度設計,engine 本就是邊界 crate。

### Decision 3: command 用 async + `spawn_blocking`
採用:`#[tauri::command] async fn test_recognition_connection(...)`,內部用 `tauri::async_runtime::spawn_blocking`(或 std thread + channel)跑 `probe_capabilities`(同步阻塞 reqwest),await 結果後回傳。
理由:`probe_capabilities` 是阻塞 I/O,直接在 command thread 跑會卡;async command + spawn_blocking 讓 UI 不凍結。
替代:純同步 command——Tauri 會在 worker thread 跑 command,UI 不一定凍,但探測 + 重試最長可達數秒,async 較穩。

### Decision 4: 結果 DTO 與錯誤分類
採用:回傳 `ConnectionTestResult { ok: bool, classification: Option<String>, error_code: Option<String>, message: String, warnings: Vec<String> }`。
- 成功:`ok=true`,`classification` = "batch-only" / "batch+sse" / "realtime",`message` 人類可讀。
- 失敗:`ok=false`,`error_code` = `StableErrorCode` 的穩定字串(如 `ProviderAuthFailed` / `NetworkUnreachable` / `RecognitionTimeout` / `ConfigurationMissing` / `CredentialMissing`),`message` 對應中文說明。
理由:前端只需顯示,不需 enum 細節;穩定字串便於 i18n 與測試。

### Decision 5: 缺設定/缺憑證先短路,不發網路請求
採用:command 先檢查 endpoint/model 非空、`current_credential` 有值;缺則直接回 `ConfigurationMissing` / `CredentialMissing`,不建 engine、不發請求。
理由:符合 spec「Missing configuration」情境,避免必失敗的網路往返。

## Risks / Trade-offs

- **[真實計費/用量]** 探測會對使用者 endpoint 發一個極短請求 → Mitigation:UI 文案註明「會對你的 endpoint 發送一個極小的測試請求」;probe 音訊僅 100ms 靜音。
- **[阻塞時間]** 網路差時 probe + 重試可能數秒 → Mitigation:async + spawn_blocking + engine 既有 timeout;UI 顯示 testing 狀態並停用按鈕。
- **[錯誤碼涵蓋度]** engine 的 stable error 映射若把某些 provider 回應歸為 `ProviderIncompatible` → Mitigation:`message` 對未明確分類者給泛用「無法驗證,請檢查 endpoint/model/key」並附 `warnings`。
- **[多 provider 差異]** 非 OpenAI 的相容 provider 對 `stream=true` 行為不一 → 已由 probe 的 warnings 處理,測試仍以 batch 成功為主判準(`batch_supported`)。

## Migration Plan

1. 加 engine 相依 → 寫 command + DTO + 缺設定短路 → 映射函式(`StableErrorCode` → message)單元測試。
2. 前端 api + 按鈕 + 結果區。
3. `cargo test`(含映射測試,不打網路)、`pnpm build`、`openspec validate --strict`。
4. 實機:填好設定 → 測試連線 → 看成功分類;故意填錯 key → 看 auth 失敗;斷網 → 看 network 失敗。
5. 無 release,rollback = git revert。

## Open Questions

- **要不要把結果寫進 diagnostics 的 last-session 區?** MVP 先只在表單即時顯示,不污染 session diagnostics;若日後想留歷史再說。
- **測試成功後要不要自動把 provider capability 寫回設定?** 先不;capability 目前由 diagnostics 固定顯示 batch+sse,動態寫回屬後續 change。
