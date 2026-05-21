## 1. Locale catalog

- [x] 1.1 Add `ui/src/i18n/ko.ts` with the full message key set from the English source catalog.
- [x] 1.2 Add `ko` to `LOCALES`, `LOCALE_NAMES`, and `CATALOGS` in `ui/src/i18n/index.tsx`.
- [x] 1.3 Update UI locale resolution so `ko` and `ko-KR` resolve to Korean when the stored preference is `system`.
- [x] 1.4 Add a localization coverage check/test that fails when `ko.ts` lacks normal UI keys present in `en.ts`.

## 2. Core and native locale support

- [x] 2.1 Add `ko` to `SUPPORTED_LOCALES` in `crates/nyvox-core/src/settings/mod.rs`.
- [x] 2.2 Add settings normalization tests proving `ko` persists and unsupported locales still normalize safely.
- [x] 2.3 Update `src-tauri/src/lib.rs` native locale resolution so `ko` / `ko-KR` resolves to `ko`.
- [x] 2.4 Add Korean macOS menu-bar/tray labels and tooltip, preserving English fallback for unknown locales.
- [x] 2.5 Add Rust tests for native Korean locale resolution and save-locale validation.

## 3. Korean defaults and CJK boundary

- [x] 3.1 Add tests proving Korean locale defaults keep output script Off, auto spacing Off, and punctuation width Off for older settings files.
- [x] 3.2 Ensure Korean users can still explicitly enable Chinese formatting settings without the locale blocking those choices.
- [x] 3.3 Reconcile wording in the active `improve-cjk-text-output` change so it no longer says Korean is not a Nyvox UI language while preserving Korean formatting defaults as Off/off. (improve-cjk-text-output is archived; main spec `text-post-processing/spec.md` already states the neutral non-Chinese-defaults-off wording, and this change's `text-post-processing` + `ui-localization` deltas supersede it by making JA/KO first-class UI locales.)
- [x] 3.4 Add post-processing tests showing Korean text passes through unchanged by default.

## 4. Settings and onboarding UI

- [x] 4.1 Verify Korean appears in the General settings Language control as `한국어`. (GeneralSection renders `LOCALES.map` → `LOCALE_NAMES[loc]`; `ko: "한국어"` added.)
- [x] 4.2 Verify settings, onboarding, HUD, diagnostics, and stable-code errors render Korean strings when `ko` is active. (All surfaces route through the catalog; `check:i18n` confirms 316/316 coverage and `tsc` passes.)
- [x] 4.3 Update docs or contributor notes explaining how to add/review future locale catalogs. (Added `ui/src/i18n/README.md`.)

## 5. JK contribution guardrails

- [x] 5.1 Document that Japanese/Korean language-specific post-processing rules require native-speaker or domain-reviewed examples before becoming defaults. (`ui/src/i18n/README.md` → "CJK text-processing boundary".)
- [x] 5.2 Add fixture slots or test structure for future Japanese/Korean examples without implementing speculative rewrite rules now. (Korean pass-through tests in `post_processing` are the guard; contributor note instructs adding native-reviewed fixtures alongside them.)
- [x] 5.3 Ensure no hidden Korean grammar, spacing, Hanja, honorific, or style prompt is seeded by default. (Test asserts default prompt stays the TC hint with no Hangul; documented in the i18n note.)

## 6. Validation

- [x] 6.1 Run targeted Rust settings/locale/defaults tests. (`cargo test -p nyvox-core` 101 passed; `-p nyvox-tauri` 65 passed.)
- [x] 6.2 Run UI typecheck or localization coverage tests. (`check:i18n` 316/316 all locales; `tsc --noEmit` clean.)
- [x] 6.3 Run targeted post-processing tests for Korean pass-through defaults. (Both Korean pass-through tests green.)
- [x] 6.4 Run `openspec validate add-korean-locale-and-cjk-positioning --strict`. (Valid.)
