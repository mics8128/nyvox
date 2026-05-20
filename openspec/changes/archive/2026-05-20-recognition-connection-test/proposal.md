## Why

使用者剛在 onboarding / settings 填了 endpoint、model、API key,但目前**沒有任何方式確認這組設定是對的**——要等到真正錄音辨識(而那條 capture runtime 還沒接上)才會知道 key 打錯、endpoint 寫錯或網路不通。需要一個「測試連線」按鈕,當下就用真實 HTTP 驗證設定可用,並給出可理解的成功/失敗結果。

`nyvox-engine-openai` 已經有會打真實 HTTP 的 `OpenAiCompatibleEngine::probe_capabilities`(送一段 100ms 靜音 probe 到設定的 endpoint,分類 batch / batch+sse,或回傳 stable error code),可直接拿來做這個測試,不需新實作辨識管線。

## What Changes

- 新增 capability `recognition-connection-test`:定義「以目前儲存的 endpoint / model / API key,對設定的 OpenAI-compatible endpoint 做一次連線探測,回報成功分類或穩定錯誤」的行為契約。
- 新增 Tauri command `test_recognition_connection`:組 `OpenAiCompatibleConfig`(endpoint/model 取自 settings store,API key 取自 Keychain/env override)→ 建立 `OpenAiCompatibleEngine` → 呼叫 `probe_capabilities` → 把 `ProviderCapabilityReport` 映射成前端可讀結果(ok + classification / warnings,或 error code + 人類可讀訊息)。明文 API key 不回傳前端。
- 前端 `RecognitionForm` 新增「測試連線」按鈕與結果區:呼叫 command、顯示 testing/ok/error 狀態;auth 失敗、網路不通、設定缺失、逾時等各自顯示對應訊息。
- command 為**阻塞 HTTP**,放到 Tauri 的 async command(`async fn`)或 `spawn_blocking`,避免卡住 UI 執行緒。

## Capabilities

### New Capabilities
- `recognition-connection-test`: 以使用者目前設定對辨識 endpoint 做一次即時連線探測並回報穩定結果的能力(command 契約 + UI 觸發/結果呈現 + 錯誤分類語意 + secret 安全)。

### Modified Capabilities
<!-- 無。沿用既有 speech-recognition-engine 的 probe 行為與 voice-input-settings-diagnostics 的錯誤碼語意,不改其 requirements。 -->

## Impact

- **Rust**：`src-tauri` 新增依賴 `nyvox-engine-openai`(目前 src-tauri 只依賴 nyvox-core);新增 `test_recognition_connection` command 與結果 DTO;沿用既有 `KeyringApiKeyStore` / `current_credential` 取 key。
- **前端**：`ui/src/lib/api.ts` 加 `testRecognitionConnection()`;`RecognitionForm.tsx` 加按鈕與結果顯示;型別新增 `ConnectionTestResult`。
- **行為**：探測會對使用者設定的 endpoint 發出一個極短的真實請求(可能產生極小用量/計費);UI 文案需說明這點。
- **非目標**：不實作完整辨識/錄音管線;不做 SSE/Realtime 串流測試以外的探測(沿用 probe 既有範圍);不在此 change 接全域熱鍵或麥克風。
- **相依**：`reqwest`(已是 engine crate 相依,透過 engine 間接使用,src-tauri 不直接加 reqwest)。
