## 1. Locale setting and resolution

- [x] 1.1 Add a persisted `locale` preference to core settings (default sentinel "system") with serialization and a default.
- [x] 1.2 Add backend commands to read the resolved locale + system locale and to set/persist the locale override.
- [x] 1.3 Resolve the active locale on load: stored override → nearest supported OS-locale match → `en`.

## 2. Catalog infrastructure

- [x] 2.1 Define the supported-locale set and a typed message-key catalog with one record per locale (`zh-TW`, `en`, `zh-CN`, `ja`, `es`).
- [x] 2.2 Add a locale provider/hook (`t(key, params)`) with default-locale fallback for missing keys and a generic fallback for unknown stable codes.
- [x] 2.3 Make the HUD window read the same resolved locale and catalog.
- [x] 2.4 Localize the native macOS menu-bar status item (labels + tooltip), resolving the OS locale for "system" and re-labeling on locale change.

## 3. Migrate UI strings

- [x] 3.1 Migrate settings sections (General, Recognition, Input, Output, Privacy, Diagnostics, Advanced) to catalog keys.
- [x] 3.2 Migrate `OnboardingWizard` and shared `components` to catalog keys.
- [x] 3.3 Migrate HUD strings to catalog keys.
- [x] 3.4 Route language-bearing display labels (e.g. modifier names like 右 Command) through the catalog.

## 4. Backend stable codes

- [x] 4.1 Convert user-facing command results (hotkey/permission/registration/remediation, `save_*` errors) to return stable codes instead of localized strings.
- [x] 4.2 Move the corresponding wording (from `hotkey_error_message`, `StableErrorCode` messages) into the UI catalog and map code → localized text in `ui/src/lib`.

## 5. Language control

- [x] 5.1 Add a Language control in General settings that lists supported locales (readable names, active indicator) and applies/persists the selection, re-rendering without restart.

## 6. Translations and validation

- [x] 6.1 Translate all catalogs outright (no provisional labels): `en` (complete, the fallback/source of truth), `zh-TW`, `zh-CN`, `ja`, `es`.
- [x] 6.2 Run `cargo test --workspace` and `pnpm --dir ui build`; fix failures.
- [x] 6.3 Run `openspec validate --all --strict`.
- [ ] 6.4 Manually verify locale switching across settings, onboarding, and HUD, including a fallback (missing key) and an error rendered from a stable code.
