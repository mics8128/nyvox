## 1. Tailwind v4 與 design token 基礎

- [x] 1.1 在 `ui/` 加入 `tailwindcss` v4 與 `@tailwindcss/vite`,於 `ui/vite.config.ts` 設 `plugins: [react(), tailwindcss()]`(保留 index.html + hud.html 雙 entry)
- [x] 1.2 `ui/src/global.css` 改 `@import "tailwindcss";` + `@theme { … }`;建立 semantic 變數為**單一來源**,`@theme` 的 `--color-*` 與 legacy 別名(`--bg`/`--bg-elevated`/`--text`/`--accent`/`--radius`)都指向同一組源變數
- [x] 1.3 `:root[data-theme="dark|light"]` 切換時**同時覆寫新 token 與 legacy 別名**,完成深/淺兩套色票(避免未遷移的 `settings.css`/`hud.css` 卡舊深色)
- [x] 1.4 定義 HUD 專屬 token 別名(`--hud-bg`/`--hud-border`/`--hud-text`),預設指向 semantic token,light 態可單獨微調保高對比
- [x] 1.5 訂定 Tailwind preflight 與舊 CSS 的共存策略:明列哪些舊 CSS 可留、哪些移入 `@layer components`、何時刪除(避免 `.button/.card/.field` 覆蓋 utility 或與新 primitive 混用)
- [x] 1.6 `npm run build` 確認 settings 與 HUD 兩 bundle 都正常;對舊 shell + HUD 深色現況做 smoke/截圖驗證(token 切換階段不得破壞未遷移 UI)

## 2. 主題 bootstrap 與共用 helper(FOUC-first,排在 provider/controls 之前)

- [x] 2.1 實作共用 `ui/src/lib/theme.ts`:preference 驗證、effective 解析(live `matchMedia`)、DOM 套用(寫 `data-theme`)、matchMedia 訂閱、`theme-changed` 事件處理;settings 與 HUD 兩 entry 共用
- [x] 2.2 在兩個 entry 最前做**同步 bootstrap**:依 localStorage 非權威 cache(無則 `system`)+ live matchMedia 推導 effective 並寫 `data-theme`,確保 first paint 正確;async settings 讀回再校正
- [x] 2.3 `system` 模式訂閱 `prefers-color-scheme` 變化即時更新;explicit light/dark 忽略 OS 變化;切到 explicit 再切回 system 反映**當下** OS 狀態

## 3. 主題持久化與跨視窗同步

- [x] 3.1 後端 `VoiceInputSettings` 與前端 `UiSettings` 新增 `theme: "system"|"light"|"dark"`(預設 `system`),**存入 `settings.json`(非 Keychain)**;`lib/api.ts` 新增 `saveTheme`
- [x] 3.2 後端 `saveTheme` **持久化成功後**才 emit `theme-changed { preference, effective, revision }`;前端「成功回傳才更新 canonical state」,不做殘留式 optimistic 寫入
- [x] 3.3 settings 與 HUD 共用 `applyTheme()`;HUD(`HudRoot`)mount 讀一次 settings 取初始 preference,並**補訂閱** `theme-changed` 做 live update(現況只 mount 讀一次)
- [x] 3.4 在設定面加入主題控件(預設置於 General),system/light/dark 三選一,即時生效並持久化
- [x] 3.5 reduced-motion:settings 與 **HUD**(spinner/waveform)的非必要動效都遵守,功能狀態仍可見
- [x] 3.6 驗證 HUD「開啟中 / 隱藏後再顯示 / 重新開啟」三狀態都套用當前主題

## 4. Primitive 元件庫

- [x] 4.1 在 `ui/src/settings/components.tsx` 實作受控 primitive:`Toggle`、`Select`、`TextInput`、`Textarea`、`SegmentedControl`、`Button`(primary/ghost/danger)
- [x] 4.2 實作版面 primitive:`Card`、`SettingRow`(label + control + hint + status)、`Banner`(info/warn/error);保留/重構 `StatusBadge`;新增 `SearchField`
- [x] 4.3 為所有 primitive 實作一致狀態樣式:hover / `:focus-visible` ring(主題化)/ disabled / error / loading
- [x] 4.4 無障礙語意:label 與控件關聯、必要 `aria-*`、原生語意元素為底、可鍵盤操作

## 5. Shell 重構(top tabs + 搜尋 + 鍵盤導覽)

- [x] 5.1 重寫 `SettingsShell.tsx` 為**頂部水平分頁列**:`role="tablist"`/`role="tab"` + 內容區 `role="tabpanel"`(`aria-labelledby` 關聯)+ active `aria-selected`;一般分頁 General/Recognition/Input/Output/Privacy/About,Diagnostics 為 developer mode 才顯示且**視覺標記為進階**的分頁;移除左側 sidebar grid;保留 `SectionId` 切換語意與 dev-mode gate fallback
- [x] 5.2 內容區改單欄聚焦排版(置中、最大寬度、卡片垂直堆疊)置於 tab bar 下方;處理窄視窗 tab 溢位(換行或水平捲動,不遮搜尋、不截斷標籤到不可讀)
- [x] 5.3 建立 **typed settings registry**(每項 `{ section, labelKey(i18n), devOnly, focusTargetId }`)作為搜尋/跳轉唯一來源:依可見 label 過濾、選取後切到對應分頁並聚焦 `focusTargetId`;dev-only 項目在非 developer mode 不得露出 label
- [x] 5.4 鍵盤導覽:tab bar 方向鍵切換、Enter/Space 啟用;所有互動控件可聚焦並顯示 focus ring

## 6. 逐 section 遷移到新元件與排版

- [x] 6.1 `GeneralSection.tsx` 改用 primitive(狀態總覽、locale、hotkey 預覽、macOS 整合、主題控件)
- [x] 6.2 `RecognitionSection.tsx` / `RecognitionForm.tsx` **純視覺**遷移到 primitive(外觀層)
- [x] 6.3 `RecognitionForm` **reactive 行為回歸**(獨立驗收):validation、debounce、API key 清空且不回傳明文、model discovery、profile refresh、capability-scan 行為不變
- [x] 6.4 `InputSection.tsx` 改用 primitive(hotkey recorder、activation mode);保留 hotkey 擷取與驗證行為
- [x] 6.5 `OutputSection.tsx` 改用 primitive,呈現 **AutoInsert-first** 行為 + recovery fallback 說明 + CJK script/spacing/punctuation 控件(**不**帶回一般使用者可選的 output mode)
- [x] 6.6 `PrivacySection.tsx` 改用 primitive(remote 揭露狀態、endpoint host、raw-audio 保留、診斷政策)
- [x] 6.7 `DiagnosticsSection.tsx`(dev-only)改用 primitive;維持「無 session 時顯示 no-session 狀態、不顯示捏造資料」
- [x] 6.8 `AboutSection.tsx` 改用 primitive(version、platform、developer-mode 切換)

## 7. Onboarding wizard 重做

- [x] 7.1 重寫 `OnboardingWizard.tsx` 視覺與動線以套用新設計語言與 primitive
- [x] 7.2 驗證 gate 行為不變:`onboarding_complete` 為 false 時鎖住分頁,步驟 disclosure → recognition → permissions → hotkey → test;「Set up later」記錄決定
- [x] 7.3 確認 onboarding 欄位仍屬 Nyvox-owned UI(self-window-focus 排除)

## 8. i18n

- [x] 8.1 在 `ui/src/i18n/en.ts` 新增 `theme.*` 與所有新 IA / search label 的 MessageKey(來源語系)
- [x] 8.2 在 `zh-TW / zh-CN / ja / ko / es` 補齊對應字串
- [x] 8.3 執行 `check:i18n` 確認 theme/IA/search key 無缺漏(release gate 綠燈)

## 9. 清理與回歸驗證

- [x] 9.1 移除 `settings.css` 中已被 utility/元件層取代的死碼 CSS
- [x] 9.2 既有功能契約逐項驗證:無 mock/preview
- [x] 9.3 既有功能契約逐項驗證:recognition 可編輯且 API key 不回傳明文
- [x] 9.4 既有功能契約逐項驗證:self-window-focus 排除(含 onboarding 欄位)
- [x] 9.5 既有功能契約逐項驗證:關閉 settings 視窗不殺背景監聽
- [x] 9.6 既有功能契約逐項驗證:developer-mode 分層(進階分頁/欄位/搜尋皆不外洩)
- [x] 9.7 主題回歸:深/淺/system 三模式、OS live 切換、HUD 跟隨(三狀態)、無 FOUC、reduced-motion(settings + HUD)
- [x] 9.8 a11y 回歸:鍵盤可完成導覽與所有操作、focus ring 可見、tablist/tab/tabpanel 語意正確;窄視窗 tab bar 可用
- [x] 9.9 驗證 gate 全綠:`openspec validate redesign-settings-page --strict`、`npm run build`(雙 bundle)、`check:i18n`、`cargo check --workspace` + backend theme persistence 測試、`cargo deny`
