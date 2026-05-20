## 1. Backend: dependency and result DTO

- [x] 1.1 `src-tauri/Cargo.toml` 新增 `nyvox-engine-openai`(workspace path dep);`cargo check -p nyvox-tauri` 通過
- [x] 1.2 在 `src-tauri/src/lib.rs` 定義 `ConnectionTestResult { ok: bool, classification: Option<String>, error_code: Option<String>, message: String, warnings: Vec<String> }`(derive `Serialize`),對齊前端 `ConnectionTestResult` 型別
- [x] 1.3 寫純函式 `connection_message(code: StableErrorCode) -> &'static str` 與 `classification_label(ProviderCapabilityClassification) -> &'static str`,集中錯誤碼→中文訊息與分類字串映射

## 2. Backend: command

- [x] 2.1 新增 `#[tauri::command] async fn test_recognition_connection(app: AppHandle) -> ConnectionTestResult`
- [x] 2.2 缺設定短路:load settings,若 `endpoint_base_url` 或 `model` trim 後為空 → 回 `ConfigurationMissing`;`current_credential(&app)` 無值 → 回 `CredentialMissing`;兩者皆不發網路請求
- [x] 2.3 組 `OpenAiCompatibleConfig { base_url, model, api_key: Some(key), language(從 settings), ..default }` 與 `RecognitionOptions`(model/ language_preference 對齊 settings)
- [x] 2.4 用 `tauri::async_runtime::spawn_blocking` 跑 `OpenAiCompatibleEngine::new(config)?.probe_capabilities(&options)`(阻塞 HTTP 不卡 UI),await 結果
- [x] 2.5 映射 `ProviderCapabilityReport` → `ConnectionTestResult`:`error=Some(code)` → ok=false + message;否則 ok=true + classification(由 `report.classification`/`sse_supported`)+ 帶入 warnings
- [x] 2.6 在 settings handler 群註冊 `test_recognition_connection`
- [x] 2.7 單元測試:`connection_message` 對 auth/network/timeout/config/credential 各回非空訊息;`classification_label` 對三種分類正確(不打網路)

## 3. Frontend: API + form button

- [x] 3.1 `ui/src/lib/types.ts` 新增 `ConnectionTestResult` 型別;`ui/src/lib/api.ts` 新增 `testRecognitionConnection(): Promise<ConnectionTestResult>`
- [x] 3.2 `RecognitionForm.tsx` 新增「測試連線」按鈕:呼叫 command,維護 `idle / testing / done` 狀態,testing 時停用按鈕並顯示進行中
- [x] 3.3 結果區:成功顯示綠色 + classification(batch-only / batch+sse)+ warnings(若有);失敗顯示紅色 + message(+ error_code 小字)
- [x] 3.4 文案註明「會對你的 endpoint 發送一個極小的測試請求」;按鈕在 onboarding recognition step 與 Settings → Recognition 兩處皆出現(共用元件已涵蓋)
- [x] 3.5 採方案(1):測試只讀**已儲存**設定、不自動寫入;表單以 `dirty` 旗標追蹤未儲存變更,hint 顯示「測試連線會用已儲存的設定…（目前有未儲存的變更，請先按儲存。）」

## 4. Validation

- [x] 4.1 `cargo test -p nyvox-tauri`(含映射單元測試)、`cargo check --workspace` 無 warning
- [x] 4.2 `pnpm --dir ui build` 通過(tsc + vite)
- [x] 4.3 `openspec validate recognition-connection-test --strict`
- [ ] 4.4 （需 macOS GUI + 真實 endpoint）實機:正確設定→測試顯示成功分類;錯誤 key→auth 失敗;斷網→network 失敗;清空 model→config 失敗 — 待 user
