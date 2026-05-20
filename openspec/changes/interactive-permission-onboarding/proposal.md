## Why

辨識文字現在會落到游標(`wire-text-insertion`),但這條路徑要 macOS **無障礙(Accessibility)** 權限才會動。原本的 onboarding「權限」步驟只有靜態文字、要使用者自己去系統設定找面板,而且更糟的是 `get_voice_input_diagnostics` 寫死 `ReadinessReport::ready()` —— 權限**永遠顯示綠燈**,使用者根本看不到自己缺了什麼。

現代 macOS(Ventura+)的做法是:app 主動呼叫 request API → 系統自動把 app 加進清單(使用者只要打開開關,不需拖拉)→ app 輪詢偵測授權。本 change 把這條現代流程接上去,讓 MVP 第一次能被沒看過原始碼的人裝起來用。

## What Changes

- **修正**:`get_voice_input_diagnostics` 改用 `MacosReadinessProbe::check_readiness()` 回報**真實**權限狀態,不再寫死 ready。
- **新增** in-app 授權流程:每個缺的權限一顆按鈕,點下去 → 觸發系統 prompt(無障礙 / 輸入監控會把 Nyvox 自動加入清單)+ `open` 對應的 `x-apple.systempreferences:` 面板。
- **輪詢**:onboarding 權限步驟在有權限缺漏時定期重抓 diagnostics,使用者打開開關後 UI 自動反映,免手動 reload。
- **重啟救援**:偵測「無障礙已授權但對執行中 process 仍 stale」(`AXIsProcessTrusted && !CGPreflightPostEventAccess`)→ 顯示「重新啟動 Nyvox」按鈕(`app.restart()`)。
- **重新 onboard**:設定頁 General 新增入口,可在完成後重開 onboarding 精靈,且**不清除**現有 endpoint / API key / 熱鍵。
- 文案更正:引導使用者「**打開開關**」而非舊系統的「拖拉檔案」。

## Capabilities

### Modified Capabilities
- `voice-input-settings-diagnostics`: 權限診斷從「回報狀態 + 指向面板」升級為「回報**真實**狀態 + 互動授權(prompt + 開面板)+ 即時重檢 + stale 時重啟」;並新增「從設定重開 onboarding」。

## Impact

- **Rust**:`nyvox-platform-macos` 新增 `CGRequestPostEventAccess` / `CGRequestListenEventAccess` / `AXIsProcessTrusted` FFI 與 `request_accessibility_access` / `request_input_monitoring_access` / `accessibility_needs_relaunch` 公開函式;`src-tauri` 新增 commands `request_permission` / `accessibility_needs_relaunch` / `restart_app` / `restart_onboarding`,並修正 `get_voice_input_diagnostics`。
- **前端**:`OnboardingWizard` 的 PermissionsStep 改為互動式(按鈕 + 步驟 + 輪詢 + 重啟);`api.ts` 新增 `requestPermission` / `accessibilityNeedsRelaunch` / `restartApp` / `restartOnboarding`;General 區新增「重新執行設定精靈」。
- **非目標**:不做 Windows 權限、不自動化系統設定的開關(macOS 不允許程式代按)、不接 Screen Recording。
- **開發備註**:`tauri dev` 跑的是 ad-hoc 簽章 binary,授權會隨 rebuild 失效;dev 期建議把**終端機**加進輔助功能、從它啟動 dev binary(繼承穩定授權),或用固定自簽憑證重簽。屬於開發流程,不影響本契約。
