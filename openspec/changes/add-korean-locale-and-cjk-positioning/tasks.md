## 1. Locale catalog

- [ ] 1.1 Add `ui/src/i18n/ko.ts` with the full message key set from the English source catalog.
- [ ] 1.2 Add `ko` to `LOCALES`, `LOCALE_NAMES`, and `CATALOGS` in `ui/src/i18n/index.tsx`.
- [ ] 1.3 Update UI locale resolution so `ko` and `ko-KR` resolve to Korean when the stored preference is `system`.
- [ ] 1.4 Add a localization coverage check/test that fails when `ko.ts` lacks normal UI keys present in `en.ts`.

## 2. Core and native locale support

- [ ] 2.1 Add `ko` to `SUPPORTED_LOCALES` in `crates/nyvox-core/src/settings/mod.rs`.
- [ ] 2.2 Add settings normalization tests proving `ko` persists and unsupported locales still normalize safely.
- [ ] 2.3 Update `src-tauri/src/lib.rs` native locale resolution so `ko` / `ko-KR` resolves to `ko`.
- [ ] 2.4 Add Korean macOS menu-bar/tray labels and tooltip, preserving English fallback for unknown locales.
- [ ] 2.5 Add Rust tests for native Korean locale resolution and save-locale validation.

## 3. Korean defaults and CJK boundary

- [ ] 3.1 Add tests proving Korean locale defaults keep output script Off, auto spacing Off, and punctuation width Off for older settings files.
- [ ] 3.2 Ensure Korean users can still explicitly enable Chinese formatting settings without the locale blocking those choices.
- [ ] 3.3 Reconcile wording in the active `improve-cjk-text-output` change so it no longer says Korean is not a Nyvox UI language while preserving Korean formatting defaults as Off/off.
- [ ] 3.4 Add post-processing tests showing Korean text passes through unchanged by default.

## 4. Settings and onboarding UI

- [ ] 4.1 Verify Korean appears in the General settings Language control as `한국어`.
- [ ] 4.2 Verify settings, onboarding, HUD, diagnostics, and stable-code errors render Korean strings when `ko` is active.
- [ ] 4.3 Update docs or contributor notes explaining how to add/review future locale catalogs.

## 5. JK contribution guardrails

- [ ] 5.1 Document that Japanese/Korean language-specific post-processing rules require native-speaker or domain-reviewed examples before becoming defaults.
- [ ] 5.2 Add fixture slots or test structure for future Japanese/Korean examples without implementing speculative rewrite rules now.
- [ ] 5.3 Ensure no hidden Korean grammar, spacing, Hanja, honorific, or style prompt is seeded by default.

## 6. Validation

- [ ] 6.1 Run targeted Rust settings/locale/defaults tests.
- [ ] 6.2 Run UI typecheck or localization coverage tests.
- [ ] 6.3 Run targeted post-processing tests for Korean pass-through defaults.
- [ ] 6.4 Run `openspec validate add-korean-locale-and-cjk-positioning --strict`.
