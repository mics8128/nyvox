## Why

目前的 settings 視窗雖然功能完整,但本質上仍是一個「開發者等級」的深色控制面板:200px 固定 sidebar + 一頁式 grid 卡片、密集的 `label | value` 欄位、純手寫 CSS token、僅深色、沒有主題選擇,而且 7 個分頁把使用者面向(General/Recognition/Input/Output/Privacy)與開發者面向(Diagnostics)混在同一層 IA。對一個要走商業化的產品來說,這個設定面缺乏「精緻、克制、令人安心」的第一印象。

要把 Nyvox 的設定體驗提升到產品級,需要把設定面整個重製:以**極簡專注**的設計語言、**深色 / 淺色 / 跟隨系統**的佈景主題、**Tailwind CSS v4** 的樣式基礎,重構資訊架構與所有控件,並讓 onboarding 與設定共用同一套視覺與互動規範——同時完整保留既有的所有功能行為。

## What Changes

- **BREAKING** 導入 **Tailwind CSS v4** 作為 settings 視窗的樣式基礎:把現有手寫的 `global.css` / `settings.css` token 與類別,遷移成一套以 design token 為核心、可主題化的系統(@theme + CSS 變數)。HUD 視窗的視覺維持運作,但共用同一份 token 來源,避免兩套色票漂移。
- **BREAKING** 重構 settings shell 的資訊架構:以**頂部水平分頁列(top tabs)**取代目前左側 200px sidebar,內容區改為單欄聚焦排版置於分頁列下方;Diagnostics 收為僅 developer mode 顯示的進階分頁;新增**快速搜尋 / 跳轉**讓使用者直接找到某個設定。
- **BREAKING** 把所有設定控件**元件化**成一致的 primitive(Toggle / Select / TextInput / SegmentedControl / Slider / Card / SettingRow / Banner 等),取代散落的 `.toggle-row` / `.seg` / `.field` 等臨時類別,確保間距、字級、狀態(hover/focus/disabled/error)一致。
- 新增**佈景主題**能力:深色 / 淺色 / 跟隨系統三種模式,可即時切換、持久化儲存,並套用到所有視窗(settings 與 HUD);尊重 `prefers-reduced-motion` 降低動效。
- 重做 **onboarding wizard** 的視覺與動線,使其與新設計語言一致(gate 行為不變:未完成前仍鎖住設定分頁)。
- 建立一致的**間距 / 字級 / 圓角 / 陰影 scale** 與 focus ring、鍵盤導覽(分頁可用鍵盤切換、控件可聚焦),提升無障礙與專注感。
- **i18n**:為主題控件與任何新的 IA 標籤,在全部 6 個語系 catalog 補齊字串;維持 `check:i18n` release gate 為綠燈。
- **保留所有既有功能行為**:onboarding gate、無 mock/preview 表面、使用者可編輯的 recognition 設定(endpoint/model/API key 不回傳明文)、self-window-focus 排除、settings 視窗關閉不殺背景監聽、developer mode 才顯示進階面。

## Capabilities

### New Capabilities

- `appearance-theme`: 佈景主題能力——深色 / 淺色 / 跟隨系統三模式的選擇、持久化、即時切換,以及套用到所有視窗(settings + HUD)與尊重 reduced-motion 的規範。語意上對齊既有的 `ui-localization`(locale 套用到所有視窗)的跨視窗模型。

### Modified Capabilities

- `voice-input-settings-shell`: 把既有「sidebar information architecture」需求改名並重寫為「top-tab information architecture」——導覽從左側 sidebar 改為**頂部水平分頁列**、內容單欄聚焦、新增設定搜尋/跳轉與鍵盤導覽(tab 可鍵盤切換、`aria-selected`),並把主題控件納入設定面;同時明確保留 onboarding gate、無 mock/preview、可編輯 recognition 設定、self-window 排除、視窗生命週期獨立、developer mode 分層等既有需求(這些需求的「呈現方式」改變,但行為契約不變)。

## Impact

- **前端樣式基礎**:新增 Tailwind v4 相依與設定(`tailwindcss`、`@tailwindcss/vite`、`ui/src/global.css` 改為 `@import "tailwindcss"` + `@theme` token);重寫 `ui/src/settings/settings.css`(大幅縮減,改由 utility class + 少量元件層 CSS);`ui/vite.config.ts` 加入 Tailwind plugin。
- **前端元件**:重寫 `ui/src/settings/components.tsx` 為完整 primitive 元件庫;重構 `SettingsShell.tsx`(新導覽 + 搜尋 + 主題控件入口)、`SettingsApp.tsx`(主題 provider/初始化)、`OnboardingWizard.tsx` 與全部 `sections/*.tsx`、`RecognitionForm.tsx` 以套用新元件與排版。
- **主題狀態**:新增主題的讀寫——前端 `lib/api.ts` 新增 `saveTheme`,`lib/types.ts` 的 `UiSettings` 與後端 `VoiceInputSettings` 新增 `theme` 欄位,**存入既有 `settings.json`**(theme 是低敏感 preference,**不走 Keychain**;「debug=檔案 / release=Keychain」只適用於 API key 的 credential store);新增共用 `ui/src/lib/theme.ts` helper(preference 驗證、effective 解析、DOM 套用、matchMedia 訂閱、事件),後端 `saveTheme` 持久化成功後 emit `theme-changed { preference, effective, revision }`,settings 與 HUD 兩窗共用 `applyTheme()` 即時套用。
- **i18n**:`ui/src/i18n/en.ts`(來源)新增 `theme.*` 等 MessageKey,並在 `zh-TW / zh-CN / ja / ko / es` 補齊;`check:i18n` 必須通過。
- **非目標**:不改動語音管線(capture/recognition/insertion crate 不動);不改 hotkey 行為;不重寫 HUD 的互動邏輯(僅讓其色票跟隨主題 token);不新增本機辨識或 Realtime;Windows 採同一份 React 程式碼,主題與排版自然 fallback,不另做平台特化視覺。
- **相依與授權**:Tailwind CSS v4(MIT)與 `@radix-ui/react-select`(MIT,僅用於下拉 primitive,讓 `Select` 與 `TextInput` 共用 field shell)皆符合本專案「相依須為寬鬆授權(MIT/Apache/BSD)」的方向;merge 前照既有慣例跑 `cargo deny`(本次主要新增 JS 相依,Rust 端變動小)。
