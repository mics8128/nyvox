## Context

- 插入路徑(`type_unicode_text` → `CGEventPost`)需 **Accessibility** 權限;熱鍵走 Carbon `RegisterEventHotKey`(不需 Input Monitoring);錄音需 Microphone。三者都在 `MacosReadinessProbe::check_readiness()` 已可偵測,但 Tauri command 沒用它。
- `get_voice_input_diagnostics`(`src-tauri/src/lib.rs`)先前傳 `ReadinessReport::ready()`,等於權限永遠 ready。
- onboarding(`ui/src/settings/OnboardingWizard.tsx` PermissionsStep)只顯示靜態面板路徑字串。

## Goals / Non-Goals

**Goals:**
- 診斷回報真實權限狀態。
- 一鍵授權:系統 prompt + 直接開到對應隱私權面板。
- 授權後 UI 自動反映(輪詢),無障礙 stale 時可一鍵重啟。
- 可從設定重開 onboarding,不丟現有設定。

**Non-Goals:**
- 不代按系統設定開關(OS 不允許)、不接 Windows、不接 Screen Recording。

## Decisions

### Decision 1: 用 `CG*PostEventAccess` 系列,不用 `AXIsProcessTrusted` 當主閘門
插入是 **event posting**,正確的非提示檢查是 `CGPreflightPostEventAccess()`(既有),提示用 `CGRequestPostEventAccess()`。`AXIsProcessTrusted()` 只用來偵測「已授權但 process stale」(它較會即時翻 true,而 post-event 權限對執行中 process 不會即時生效)。
理由:Apple DTS 證實 post-event 與 AX trust 走不同 TCC 判斷;event posting 以 `CG*PostEventAccess` 為準。

### Decision 2: request + open 面板兩件一起做
按鈕同時:(a) 呼叫 request API(首次顯示系統 prompt 並把 app 自動加入清單),(b) `open x-apple.systempreferences:com.apple.preference.security?Privacy_*`。
理由:request 處理首次註冊;deep link 處理「之前按過拒絕、prompt 不再出現」的情況,直接帶到開關。

### Decision 3: 輪詢偵測授權,保留最後成功值避免閃爍
macOS 不會在使用者切換開關時通知 app,故權限步驟在有缺漏時每 ~1.2s 重抓。`loadDiagnostics` 會先設 loading,故 PermissionsStep 保留「最後一次成功讀值」渲染,避免每次輪詢閃回 placeholder;interval 依賴用粗粒度旗標(hasData / allReady),不在每次成功輪詢時重建。

### Decision 4: stale → 明確重啟,而非無限輪詢
若 `AXIsProcessTrusted() && !CGPreflightPostEventAccess()` 為真(授權了但 post-event 對本 process 仍 stale),顯示「重新啟動 Nyvox」(`app.restart()`)。
理由:這是已知 macOS 行為,只有重啟能讓 CGEventPost 生效;給明確逃生口勝過讓 preflight 一直回 false。

### Decision 5: 重新 onboard 只重置 gate
`restart_onboarding` 只把 `onboarding_complete` / `onboarding_dismissed` 設回 false,**保留** endpoint / model / key / 熱鍵。`SettingsApp` 偵測 `onboarding_complete=false` 即重渲染精靈。
理由:使用者多半是想重看權限引導,不該因此丟設定或重輸 API key。
