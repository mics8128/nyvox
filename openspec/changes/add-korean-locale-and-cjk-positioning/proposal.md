## Why

Nyvox is moving from a Taiwan-first dictation tool toward a CJK-first voice input product, but the UI currently ships Chinese, Japanese, English, and Spanish without Korean. Adding Korean completes the baseline CJK locale set while keeping language-specific text processing honest: Chinese can ship deeper built-in normalization now, while Japanese/Korean depth should be added through native-reviewed contributions rather than guessed rules.

## What Changes

- Add Korean (`ko`) as a supported UI locale across settings, onboarding, HUD, diagnostics, native menu/tray labels, and backend stable-code localization.
- Add Korean to locale detection and persistence (`SUPPORTED_LOCALES`, UI catalog list, OS-locale resolution, language selector).
- Update the supported-locale contract from the current five locales (`en`, `zh-TW`, `zh-CN`, `ja`, `es`) to six (`en`, `zh-TW`, `zh-CN`, `ja`, `ko`, `es`).
- Define CJK product positioning:
  - Chinese: built-in faithful script conversion and Chinese typography defaults from the active CJK text-processing work.
  - Japanese/Korean: first-class UI locales and recognition prompt/default handling, but no automatic script conversion, Chinese spacing rules, or language-specific rewrites by default.
  - Deeper Japanese/Korean post-processing rules require native-speaker or domain-review contribution before shipping.
- Keep Korean output defaults safe: output script Off, Chinese auto-spacing Off, punctuation-width Off unless the user explicitly opts into Chinese formatting behavior.
- Add translation-completeness checks so adding Korean does not silently fall back to English for normal UI copy.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ui-localization`: add Korean (`ko`) to the supported locale set, locale resolution, message catalog coverage, fallback behavior, and native label localization contract.
- `voice-input-settings-shell`: the Language control lists Korean with its readable name and applies/persists it like the other supported locales.
- `voice-input-settings-diagnostics`: persisted settings accept `ko`, older/corrupt locale normalization recognizes Korean, and diagnostics/settings defaults keep Korean out of Chinese-only output formatting by default.
- `text-post-processing`: clarify the CJK positioning boundary: Chinese has built-in script/typography processing; Japanese/Korean are supported as UI/recognition locales but pass through language-specific post-processing unless future native-reviewed rules are added.

## Impact

- `ui/src/i18n`: add `ko.ts`, include it in `LOCALES`, `LOCALE_NAMES`, `CATALOGS`, and `resolveLocale`; keep English as typed source of truth.
- `ui/src/settings/sections/GeneralSection.tsx`: Korean appears automatically from the locale catalog list.
- `src-tauri/src/lib.rs`: update native locale resolution and menu/tray labels for Korean; preserve English fallback for missing native strings.
- `crates/nyvox-core/src/settings/mod.rs`: add `ko` to `SUPPORTED_LOCALES`; keep formatting defaults Off/off for Korean.
- `openspec` specs: update supported locale lists, language-control expectations, settings normalization, and CJK post-processing boundaries.
- Tests/tooling: add catalog key coverage for Korean, locale resolution tests for `ko` / `ko-KR`, settings normalization tests, and CJK default tests proving Korean does not enable Chinese formatting by default.
- Non-goals: Korean ASR model changes, Korean grammar correction, Hangul/Hanja conversion, Korean spacing correction, Japanese-specific rewrite rules, or professional translation certification in this change.
