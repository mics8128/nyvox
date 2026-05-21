## Why

Every user-facing string in Nyvox is hard-coded in Traditional Chinese — across the React settings sections, onboarding, HUD, and the Rust commands that return localized error/remediation text directly. That blocks anyone who does not read zh-TW and leaves no single place to translate or extend language coverage. We want the interface to localize cleanly, follow the user's language, and be easy to add languages to later.

## What Changes

- Introduce a UI message catalog: every user-facing UI string moves to a keyed catalog with one file per locale and graceful fallback to the default locale for missing keys.
- Ship locales: Traditional Chinese `zh-TW` (existing/default), English `en`, Simplified Chinese `zh-CN`, Japanese `ja`, and Spanish `es`, with structure to add more.
- Select the active locale from the system locale on first run, with a manual override in Settings (General) that is persisted; apply the locale to the settings window, onboarding, and the HUD window.
- **BREAKING (internal command surface)**: backend Tauri commands stop returning localized zh-TW strings for user-facing messages (hotkey/permission/registration/remediation errors) and instead return **stable codes**; the UI catalog renders them. The single source of truth for wording becomes the catalog.
- Localize display labels that currently embed language (e.g. modifier labels like 右 Command) through the same catalog so they stay consistent per locale.

## Capabilities

### New Capabilities
- `ui-localization`: supported-locale set, locale selection (system detection + persisted user override), the keyed message catalog with default-locale fallback, application of the locale across all windows, and the contract that backend user-facing results are stable codes localized by the UI.

### Modified Capabilities
- `voice-input-settings-shell`: add a Language control in settings that lists supported locales and applies/persists the choice.

## Impact

- UI (`ui/src/**`): replace hard-coded strings in settings sections, `OnboardingWizard`, HUD, and shared components with catalog lookups; add the catalog (per-locale message files), a locale provider/hook, and the language selector; map backend stable codes to localized text in `ui/src/lib`.
- Tauri shell (`src-tauri/src/lib.rs`): change user-facing command results from localized strings to stable codes (e.g. `hotkey_error_message` callers, `StableErrorCode` surfacing, `save_*` errors); add commands/state to read system locale and to get/set the persisted locale.
- Core settings (`crates/nyvox-core/src/settings`): add a persisted `locale` preference with a sensible default.
- Docs: note the supported locales and how to add a new one.
- Non-goals: professional translation review (initial non-zh-TW catalogs may be provisional and marked for review), right-to-left layouts, and any non-localization features.
