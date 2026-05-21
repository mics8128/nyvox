## Context

Settings 是一個 React 19 + TypeScript + Vite 的 Tauri webview(`ui/index.html` → `ui/src/main.tsx` → `SettingsApp`),與 HUD(`ui/hud.html`)共用同一份前端原始碼與 `ui/src/global.css` 的 CSS 變數 token。目前樣式全為手寫 CSS:`global.css` 定義 `:root` 色票與 `--radius`,`settings/settings.css`(約 750 行)定義 shell grid、sidebar、card、field、badge、button、segmented control、wizard 等所有版面與控件。IA 是 `SettingsShell.tsx` 內以 `useState<SectionId>` 切換的 200px sidebar + 內容區,7 個分頁(General/Recognition/Input/Output/Privacy/Diagnostics/About),其中 Diagnostics 受 `developer_mode` gate。設定值透過 Tauri command(`get_voice_input_settings` 等)讀寫,API key 僅存在 OS Keychain、永不回傳前端。i18n 為 catalog-first(`en.ts` 為來源,其餘 5 語系 partial fallback),`check:i18n` 為 release gate。

本次要在**不更動語音管線、不更動既有功能契約**的前提下,把設定面的視覺、IA 與控件整套重製,並導入 Tailwind v4 與雙佈景主題。設計方向已與使用者確認:**極簡專注風 + 深/淺/跟隨系統 + Tailwind v4 + 視覺與 IA 全面重構**。

## Goals / Non-Goals

**Goals:**
- 以 Tailwind CSS v4 + 集中式 design token 取代散落的手寫 CSS,讓間距/字級/圓角/色彩/狀態可主題化且一致。
- 提供深色 / 淺色 / 跟隨系統三種佈景主題,可即時切換、持久化、套用到所有視窗(settings + HUD)。
- 重構 IA:頂部分頁(top tabs)導覽 + 單欄聚焦內容 + 設定搜尋/跳轉 + 完整鍵盤導覽與 focus ring。
- 把所有控件元件化為一致的 primitive 元件庫,供 settings 各分頁、RecognitionForm、OnboardingWizard 共用。
- 在重構過程中**逐字保留**既有功能行為:onboarding gate、無 mock/preview、可編輯 recognition 設定、self-window 排除、視窗生命週期獨立、developer-mode 分層。
- 6 語系字串補齊,`check:i18n` 維持綠燈。

**Non-Goals:**
- 不改語音 capture/recognition/insertion 的核心邏輯與 crate。
- 不改 hotkey 行為、不新增本機辨識或 Realtime。
- 不重寫 HUD 的互動/狀態機(僅讓 HUD 色票改吃共用主題 token)。
- 不為 Windows 另做平台特化視覺(同一份 React 程式碼自然 fallback)。
- 不引入**整套**第三方 UI kit(維持自有 primitive,僅以 Tailwind 為樣式基礎)。**範圍內例外**:下拉 `Select` 採用 `@radix-ui/react-select`(MIT)作為單一 headless primitive——原生 `<select>` 無法與 `TextInput` 的 field shell 完全一致(原生 chevron/高度跨平台不一,呈現「東拼西湊」),改用 Radix 的 headless trigger/portal 後可共用相同外框並完整自訂選單與 a11y;其餘控件仍為自有 primitive。

## Decisions

### 決策 1:採用 Tailwind CSS v4(@theme + utility),而非 CSS Modules 或元件庫
- **選擇**:`tailwindcss` v4 + `@tailwindcss/vite` plugin(加到 `ui/vite.config.ts` 的 `plugins: [react(), tailwindcss()]`);`global.css` 改為 `@import "tailwindcss";` 並以 `@theme { … }` 宣告 design token(色彩、間距、圓角、字級、陰影、動效時間)。**兩個 entry(`main.tsx` / `hud-main.tsx`)都只能透過同一份 `global.css` 取得 Tailwind/theme token**,不得各自另開 token。元件以 utility class 組裝,少量無法用 utility 表達的(如 focus-within 複合狀態、自訂 scrollbar)落在元件層 `@layer components`。
- **語意 token 單一來源(single source of truth)**:semantic 變數(如 `--surface-*` / `--text-*` / `--accent`)為唯一源;`@theme` 的 `--color-*` 與既有 legacy 別名(`--bg` / `--bg-elevated` / `--text` / `--accent` / `--radius`)都**指向同一組源變數**。`:root[data-theme]` 在 dark/light 切換時必須**同時覆寫新 token 與 legacy 別名**,否則尚未遷移的 `settings.css` / `hud.css`(仍吃舊 `var(--bg)` 等)會卡在舊深色值——此為驗收項。
- **preflight / cascade 共存**:現況 `main.tsx` 先載 `global.css` 再載 `settings.css`、HUD 先 `global.css` 再 `hud.css`;導入 Tailwind preflight 後須明確界定「哪些舊 CSS 可留、哪些移入 `@layer components`、何時刪除」,避免舊 `.button/.card/.field` 覆蓋 utility 或與新 primitive 混用(寫入 tasks 的共存策略,而非僅「逐段刪除」)。
- **理由**:Tailwind v4 的 CSS-first `@theme` 天然產出 CSS 變數,正好同時滿足「token 化」與「主題切換」兩個需求;零 runtime、build 時 tree-shake,bundle 不膨脹;MIT 授權符合本專案寬鬆授權方向。官方推薦路徑即 Vite plugin + `@import "tailwindcss"`(https://tailwindcss.com/docs/installation/using-vite)。
- **替代方案**:(a) 繼續手寫 CSS——維持現狀但無法系統化 token/主題,且控件狀態一致性難維護;(b) 引入 Radix/shadcn 等元件庫——超出需求、增加相依與授權審查負擔,且與既有自有 primitive 風格衝突。

### 決策 2:主題以 `data-theme` 屬性 + CSS 變數覆寫,系統模式永遠讀 live `prefers-color-scheme`
- **選擇**:在 `<html>` 上掛 `data-theme="dark" | "light"`(這是 **effective theme**,不是 preference)。`@theme` 定義語意 token,`:root[data-theme="light"]` 覆寫具體值。preference 與 effective 分離:**preference** ∈ `{system, light, dark}` 為持久化值;**effective** 為每個視窗即時推導的 dark/light。`system` 模式時,effective 一律從 **live** `matchMedia("(prefers-color-scheme: dark)").matches` 推導(不快取 snapshot),並訂閱其 `change` 即時更新——確保「切到 explicit 再切回 system」也反映當下 OS 狀態。
- **理由**:語意 token + 屬性切換是業界標準,切換零重繪閃爍、可即時生效;preference/effective 分離可避免 system 模式下的 stale snapshot 與跨視窗不一致。
- **替代方案**:用 `class="dark"`(Tailwind 慣例)亦可,但 `data-theme` 對「三態(dark/light/system)」語意更清楚,且 light 也是顯式屬性而非「無 class」。

### 決策 3:主題 preference 併入既有 settings store(`settings.json`),非秘密、不走 Keychain
- **選擇**:`UiSettings` / 後端 `VoiceInputSettings` 新增 `theme: "system" | "light" | "dark"`(預設 `"system"`),**寫入既有 `settings.json`**。前端 `lib/api.ts` 新增 `saveTheme(theme)`;`src-tauri` 擴充 settings DTO 與對應 Tauri command。
- **澄清持久化語意(修正先前易誤導的表述)**:`settings.json` 是 settings 的儲存位置(theme、locale、activation 等都在此);「**debug=檔案 / release=Keychain**」這個差異**只適用於 API key 的 credential store**。theme 是低敏感 UI preference,**不得**走 credential store / Keychain,以免把非秘密 preference 放進秘密儲存。
- **存取排序 / race**:`saveTheme` 必須**後端持久化成功後**才 emit 事件;前端採「成功回傳才更新 canonical state」,不做會殘留錯誤的 optimistic 寫入。事件 payload 為 `{ preference, effective, revision }`(revision 為遞增版本或 timestamp,供視窗忽略過期事件)。
- **理由**:主題是使用者偏好,與 locale/activation_mode 同層;併入既有 store 不需新基礎設施,啟動時與其他設定一次載入。
- **替代方案**:獨立 theme store——多餘;只用 localStorage 當權威——無法跨視窗一致且與既有 store 慣例不符(localStorage 僅作 FOUC bootstrap 的非權威 cache,見決策 7)。

### 決策 4:IA 重構為「頂部分頁(top tabs)+ 單欄聚焦 + 搜尋」,保留分頁切換語意
- **選擇**:導覽改為**頂部水平分頁列**——一般分頁依序為 General/Recognition/Input/Output/Privacy/About,Diagnostics 為僅 developer mode 顯示的進階分頁(置於日常分頁之後)。內容區由現行 `auto-fit` 多卡 grid 改為**單欄聚焦**(置中、限制最大寬度、卡片垂直堆疊)置於分頁列下方,降低視覺密度。tab bar 旁/上方提供**搜尋/快速跳轉**,輸入關鍵字即過濾並可跳到對應分頁與設定。導覽仍是「一次顯示一個 section」的語意,沿用 `SectionId` 狀態機,只是把左側 sidebar 換成頂部 tab bar。
- **理由**:使用者已明確選擇頂部分頁版面(無側欄、最大化內容寬度);頂部 tab + 單欄聚焦最乾淨、最大化水平閱讀寬度,符合「極簡專注」方向。保留 section 切換語意可最小化對既有 section 元件的破壞。
- **a11y/實作要點**:tab bar 以 `role="tablist"` / `role="tab"` + `aria-selected` 標記,可用方向鍵在 tab 間移動、Enter/Space 啟用;active tab 以底線/指示器明顯標示。
- **替代方案**:左側 sidebar(原 spec 與先前驗證方向)——使用者本次改選頂部分頁;可捲動長頁——資訊密度高、不聚焦。風險:分頁數量增多時頂部水平空間有限,需設計溢位處理(換行或捲動),搜尋/跳轉正可緩解此問題。

### 決策 5:建立 primitive 元件庫,逐分頁遷移
- **選擇**:把 `components.tsx` 擴充為一組受控 primitive:`Toggle`、`Select`、`TextInput`、`Textarea`、`SegmentedControl`、`Slider`(如有數值設定)、`Button`(variant: primary/ghost/danger)、`Card`、`SettingRow`(label + control + hint + status 的標準列)、`Banner`(info/warn/error)、`StatusBadge`(沿用語意)、`SearchField`。各 section 與 `RecognitionForm`、`OnboardingWizard` 改用這些 primitive。`Select` 內部以 Radix Select 實作(見 Non-Goal 範圍內例外),對外仍是專案自有的薄包裝 API(`value` / `onValueChange` + `SelectItem`),trigger 與 `TextInput` 共用同一 field shell。
- **理由**:一致的狀態樣式(hover/focus-visible/disabled/error/loading)、一致間距與無障礙語意(label 關聯、`aria-*`、鍵盤操作)只需在 primitive 實作一次;讓後續新增設定維持一致。
- **替代方案**:沿用臨時 class——一致性無法保證,主題化也更難。

### 決策 6:無障礙與鍵盤導覽納入規範
- **選擇**:所有互動元素提供可見 `:focus-visible` ring(主題化 token);頂部 tab bar 以 `role="tablist"`/`role="tab"` + `aria-selected` 標記、內容區為對應的 `role="tabpanel"`(以 `aria-labelledby` 關聯其 tab),可用方向鍵切換、Enter/Space 啟用;控件以原生語意元素為底(`button`/`input`/`select`)並確保 label 關聯;搜尋結果可鍵盤選取;尊重 `prefers-reduced-motion`(關閉非必要過場動效,**含 HUD 的 spinner/waveform**,功能狀態仍可見)。
- **理由**:「非常優秀的 UX」必須含無障礙與鍵盤可用性,且是低成本高回報。

### 決策 7:抽出共用 theme module + FOUC bootstrap + 跨視窗事件合約
- **共用 helper(`ui/src/lib/theme.ts`)**:settings 與 HUD 兩 entry 共用單一模組,負責 preference 驗證、effective 解析(live matchMedia)、DOM 套用(寫 `data-theme`)、matchMedia 訂閱、`theme-changed` 事件處理。避免主題邏輯散落在 `SettingsApp` / `HudRoot` / inline script 造成 system 解析不一致(對照:目前 locale 是兩窗各自讀取,容易漂移)。
- **FOUC bootstrap**:`settings.json`(Tauri command)是 **權威來源**,但其讀取是 async,React 又先載 CSS,單靠它無法保證「first paint 前正確主題」。策略:`saveTheme` 同步把 preference 鏡像到 **localStorage(非權威 cache)**;每個 entry 在最前面以 inline/同步 bootstrap 依 localStorage cache(無則用 `system`)+ live matchMedia 推導 effective 並寫 `data-theme`,**再**由 async settings 讀回校正。localStorage 僅供 first-paint 同步取值,canonical 仍以 settings 為準。
- **跨視窗同步**:後端在 `saveTheme` 持久化成功後 emit `theme-changed { preference, effective, revision }` 給 settings + HUD;**兩窗都訂閱**並共用 `applyTheme()`。HUD `mount` 時讀一次 settings 取得初始 preference,之後靠事件 live update(現況 `HudRoot` 只 mount 讀一次、之後只聽 `session-event`,不會即時換色——必須補訂閱)。需驗證 HUD「開啟中 / 隱藏後再顯示 / 重新開啟」三種狀態都正確。
- **HUD light 變體**:HUD 不只吃 settings semantic token;`hud.css` 目前有固定深色 pill/recovery 背景。定義 **HUD 專屬 token 別名**(`--hud-bg` / `--hud-border` / `--hud-text`),預設指向 semantic token,但 light 模式可單獨微調,避免淺色下浮窗低對比或過亮。
- **搜尋來源 = typed settings registry**:搜尋/跳轉不可用散落的字串,改由單一 typed registry 產生——每個可搜尋設定帶 `{ section, labelKey(i18n), devOnly, focusTargetId }`。確保搜尋字串與 UI label 不漂移、`devOnly` 項目不洩漏給非 developer mode、跳轉有穩定 `focusTargetId`。

## Risks / Trade-offs

- **大範圍重寫導致功能回歸** → 以既有 `voice-input-settings-shell` spec 的所有需求作為回歸清單,逐項驗證(無 mock、recognition 設定可編輯且不回傳明文、self-window 排除、關窗不殺背景、developer-mode 分層);先搭好 primitive + 主題骨架,再逐 section 遷移,每遷一頁即對照原行為。
- **Tailwind v4 與 Vite/Tauri 雙 entry(index.html + hud.html)整合** → v4 的 `@tailwindcss/vite` 對多 entry 友善;確認兩個 entry 都 `@import` 同一份 token CSS;CI/`npm run build` 驗證兩個 bundle 都正常產出。
- **手寫 CSS → utility 遷移期間樣式漂移/重複** → 一次性切換 token 來源(舊 `:root` 變數對應到新語意 token),`settings.css` 採「先共存、逐段刪除」策略,遷移完成後移除死碼;以視覺對照(深/淺各一輪)把關。
- **HUD 因共用 token 而視覺受影響** → HUD 透明/極簡,light 模式以 HUD 專屬 token 別名(`--hud-bg/-border/-text`)確保 pill 對比足夠;HUD 維持自身佈局,並各別檢視深/淺兩態。
- **i18n 漏字** → 新增的 `theme.*` / IA / search key 一律先進 `en.ts`,再以 `check:i18n` 強制其餘語系補齊;此 gate 並提升為 spec scenario(見 specs),release gate 擋住缺漏。
- **跟隨系統模式的閃爍(FOUC)** → 因 settings 讀取是 async,單靠 Tauri command 無法保證 first paint 正確主題;改以 localStorage 非權威 cache 在 entry 最前同步 bootstrap `data-theme`,settings 讀回再校正(見決策 7)。
- **theme 跨視窗 race / stale snapshot** → preference(持久化)與 effective(各窗 live 推導)分離;後端持久化成功才 emit `theme-changed {preference, effective, revision}`;system 模式永遠讀 live matchMedia。
- **token 共存期破壞未遷移 UI** → `:root[data-theme]` 同時覆寫新 token 與 legacy 別名;第一階段(token 切換後)即對舊 shell 與 HUD 深色現況做 smoke/截圖驗證,避免遷移前就壞畫面。

## Migration Plan

1. **基礎建置**:加入 Tailwind v4 相依與 Vite plugin;`global.css` 改 `@import "tailwindcss"` + `@theme` token,semantic 變數為單一來源、`:root[data-theme]` 同時覆寫新 token 與 legacy 別名。確認 settings 與 HUD 兩個 bundle 都能 build,並對舊 shell + HUD 深色現況做 smoke/截圖驗證。
2. **FOUC bootstrap**:先做 `ui/src/lib/theme.ts` helper 與 entry 最前的同步 bootstrap(localStorage cache + live matchMedia 寫 `data-theme`),**排在 React provider/controls 之前**,確保 first paint 正確。
3. **主題能力**:`VoiceInputSettings`/`UiSettings` 加 `theme` 欄位(存 `settings.json`)+ 後端 command + 前端 `saveTheme`;後端持久化成功後 emit `theme-changed`;settings 與 HUD 共用 `applyTheme()`,HUD 補訂閱事件;settings 內新增主題控件(深/淺/系統三選一)。
4. **primitive 元件庫**:在 `components.tsx` 實作所有 primitive 與 focus/disabled/error 狀態。
5. **shell 重構**:重寫 `SettingsShell` 的頂部分頁(tab bar)導覽(tablist/tabpanel + 鍵盤)、單欄聚焦內容、搜尋/跳轉(typed settings registry)、窄視窗 tab 溢位。
6. **逐 section 遷移**:General → Recognition(視覺遷移與 reactive 行為回歸拆兩步)→ Input → Output(AutoInsert-first,不帶回 output mode)→ Privacy → Diagnostics(dev)→ About,每頁改用 primitive 並對照原行為。
7. **OnboardingWizard 重做**:套用新設計語言與 primitive,gate 行為不變。
8. **清理與驗證**:移除死碼 CSS;補齊 6 語系字串;深/淺各跑一輪視覺與功能回歸(含逐項契約 checklist);`openspec validate --strict` + `npm run build` + `check:i18n` + `cargo check --workspace` + backend persistence 測試 + `cargo deny` 通過。

**Rollback**:本次變更集中在 `ui/`(及少量 `src-tauri` 的 theme 欄位/command),語音管線不動;若需回退,git revert 本 change 的 commit 即可恢復舊 settings,核心功能不受影響。

## Open Questions

- 搜尋/跳轉的範圍:僅過濾「設定項標題/標籤」即可,還是要做成跨分頁的 command-palette(含模糊搜尋與鍵盤導覽)?(預設先做標籤層級的過濾/跳轉,palette 視後續需求再擴充。)
- 主題控件放置位置:放在 General 分頁、獨立「Appearance」分頁,還是 shell 頂部常駐切換?(預設放 General;若主題相關選項增多再獨立分頁。)
- HUD 在 light 模式的處理:**已定案**(決策 7)——HUD 使用專屬 token 別名(`--hud-bg/-border/-text`),預設指向 semantic token、light 態單獨微調保持高對比,而非整片反白;實際數值待 light 模式實測微調。
