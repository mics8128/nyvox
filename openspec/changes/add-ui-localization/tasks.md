## 1. Locale setting and resolution

- [ ] 1.1 Add a persisted `locale` preference to core settings (default sentinel "system") with serialization and a default.
- [ ] 1.2 Add backend commands to read the resolved locale + system locale and to set/persist the locale override.
- [ ] 1.3 Resolve the active locale on load: stored override → nearest supported OS-locale match → `zh-TW`.

## 2. Catalog infrastructure

- [ ] 2.1 Define the supported-locale set and a typed message-key catalog with one record per locale (`zh-TW`, `en`, `zh-CN`, `ja`, `es`).
- [ ] 2.2 Add a locale provider/hook (`t(key, params)`) with default-locale fallback for missing keys and a generic fallback for unknown stable codes.
- [ ] 2.3 Make the HUD window read the same resolved locale and catalog.

## 3. Migrate UI strings

- [ ] 3.1 Migrate settings sections (General, Recognition, Input, Output, Privacy, Diagnostics, Advanced) to catalog keys.
- [ ] 3.2 Migrate `OnboardingWizard` and shared `components` to catalog keys.
- [ ] 3.3 Migrate HUD strings to catalog keys.
- [ ] 3.4 Route language-bearing display labels (e.g. modifier names like 右 Command) through the catalog.

## 4. Backend stable codes

- [ ] 4.1 Convert user-facing command results (hotkey/permission/registration/remediation, `save_*` errors) to return stable codes instead of localized strings.
- [ ] 4.2 Move the corresponding wording (from `hotkey_error_message`, `StableErrorCode` messages) into the UI catalog and map code → localized text in `ui/src/lib`.

## 5. Language control

- [ ] 5.1 Add a Language control in General settings that lists supported locales (readable names, active indicator) and applies/persists the selection, re-rendering without restart.

## 6. Translations and validation

- [ ] 6.1 Translate all catalogs outright (no provisional labels): `en` (complete, the fallback/source of truth), `zh-TW`, `zh-CN`, `ja`, `es`.
- [ ] 6.2 Run `cargo test --workspace` and `pnpm --dir ui build`; fix failures.
- [ ] 6.3 Run `openspec validate --all --strict`.
- [ ] 6.4 Manually verify locale switching across settings, onboarding, and HUD, including a fallback (missing key) and an error rendered from a stable code.
