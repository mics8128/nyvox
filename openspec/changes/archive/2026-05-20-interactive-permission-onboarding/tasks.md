## 1. Real permission state

- [x] 1.1 `get_voice_input_diagnostics` 改用 `MacosReadinessProbe::check_readiness()`(不再寫死 `ReadinessReport::ready()`);移除未用的 `ReadinessReport` import

## 2. Platform request FFI

- [x] 2.1 `nyvox-platform-macos` 新增 FFI `CGRequestPostEventAccess` / `CGRequestListenEventAccess` / `AXIsProcessTrusted`
- [x] 2.2 公開 `request_accessibility_access()` / `request_input_monitoring_access()` / `accessibility_needs_relaunch()`(含 non-macos stub)

## 3. Tauri commands

- [x] 3.1 `request_permission(kind)`:對 accessibility / input-monitoring 觸發 request API,並 `open` 對應 `x-apple.systempreferences:` 面板(`privacy_pane_url` 對映)
- [x] 3.2 `accessibility_needs_relaunch` command;`restart_app` command(`app.restart()`)
- [x] 3.3 `restart_onboarding`:重置 `onboarding_complete` / `onboarding_dismissed`,保留其餘設定
- [x] 3.4 於 `invoke_handler` 註冊上述 commands

## 4. Onboarding permission UI

- [x] 4.1 PermissionsStep:每個缺的權限一顆「開啟設定」鈕 → `requestPermission(kind)`
- [x] 4.2 步驟說明文案改為「打開開關」(非拖拉);全就緒顯示完成
- [x] 4.3 有缺漏時每 ~1.2s 輪詢 `onReloadDiagnostics`;保留最後成功值避免閃爍
- [x] 4.4 stale 偵測 → 顯示「重新啟動 Nyvox」鈕(`restartApp`)
- [x] 4.5 `api.ts` 新增 `requestPermission` / `accessibilityNeedsRelaunch` / `restartApp` + `PermissionKind`

## 5. Re-open onboarding

- [x] 5.1 General 區新增「重新執行設定精靈」鈕 → `restartOnboarding()` → 重渲染精靈
- [x] 5.2 `SettingsShell` 把 `onSettingsChanged` 傳給 `GeneralSection`;`api.ts` 新增 `restartOnboarding`

## 6. Validation

- [x] 6.1 `cargo check --workspace` 無 warning、`cargo test --workspace` 全綠
- [x] 6.2 `pnpm --dir ui build` 通過
- [x] 6.3 `openspec validate interactive-permission-onboarding --strict`
- [x] 6.4 桌面冒煙(需 macOS GUI):缺無障礙 → onboarding 顯示紅 → 按「開啟設定」跳系統 prompt + 面板 → 打開開關 → UI 自動轉綠 / 必要時重啟;General「重新執行設定精靈」可重開且設定保留 — user verified OK
