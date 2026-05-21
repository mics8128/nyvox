# ui-localization Specification

## Purpose
Defines locale catalogs, language selection, fallback behavior, and localization coverage for the UI.
## Requirements
### Requirement: Supported locales
The system SHALL provide a defined set of supported locales with English (`en`) as the fallback locale, and SHALL be structured so additional locales can be added without changing call sites.

#### Scenario: CJK-first locale set
- **WHEN** the application enumerates available languages
- **THEN** it offers Traditional Chinese (`zh-TW`), English (`en`, fallback), Simplified Chinese (`zh-CN`), Japanese (`ja`), Korean (`ko`), and Spanish (`es`)

#### Scenario: Korean OS locale resolves
- **WHEN** the stored locale preference is `system` and the operating system locale starts with `ko`
- **THEN** the application starts in Korean (`ko`)

#### Scenario: Adding a locale
- **WHEN** a new locale catalog is added to the catalog set
- **THEN** it becomes selectable without modifying individual UI components or call sites

### Requirement: Locale selection and override
The system SHALL choose the active locale from the operating system locale on first run and SHALL let the user override it, persisting the choice.

#### Scenario: System locale detected on first run
- **WHEN** no locale override is stored and the OS locale matches a supported locale
- **THEN** the application starts in that locale, otherwise it falls back to English (`en`)

#### Scenario: Manual override persists
- **WHEN** the user selects a different language
- **THEN** the application applies it immediately, persists the choice, and uses it on the next launch regardless of the OS locale

### Requirement: Message catalog with fallback
The UI SHALL render user-facing text from a keyed message catalog with one catalog per locale, and SHALL fall back to English (`en`) for any missing key rather than showing a raw key or blank text.

#### Scenario: Localized key present
- **WHEN** a string key exists in the active locale catalog
- **THEN** the UI shows the active-locale text

#### Scenario: Missing key falls back
- **WHEN** a string key is absent from the active locale catalog
- **THEN** the UI shows the English (`en`) text for that key, never a raw key identifier

### Requirement: Locale applied across all windows
The active locale SHALL apply consistently to every user-facing surface, including the settings window, onboarding, and the HUD window.

#### Scenario: HUD reflects locale
- **WHEN** the active locale changes
- **THEN** the HUD window text uses the same locale as the settings window without requiring a restart

#### Scenario: Native menu bar reflects locale
- **WHEN** the active locale changes (or the app starts)
- **THEN** the macOS menu-bar status item labels and tooltip use the active locale, resolving the OS locale when the preference is "system"

### Requirement: Backend results are localized by the UI
Backend user-facing results (hotkey, permission, registration, and remediation outcomes) SHALL be returned as stable codes, and the UI SHALL localize them via the message catalog; the backend SHALL NOT return locale-specific display strings for these.

#### Scenario: Error rendered from a stable code
- **WHEN** a backend command rejects an action (for example an unsupported hotkey)
- **THEN** it returns a stable code and the UI renders the localized message for that code in the active locale

#### Scenario: Unknown code is still legible
- **WHEN** the UI receives a stable code with no catalog entry
- **THEN** it shows a generic localized fallback message rather than an empty or raw value

### Requirement: Korean message catalog coverage
The UI SHALL include a Korean (`ko`) message catalog covering the same user-facing message keys as the English fallback catalog. Runtime fallback to English SHALL remain available for defensive resilience, but release validation SHALL detect missing normal UI keys before shipping.

#### Scenario: Korean key present
- **WHEN** the active locale is Korean and a user-facing key exists in the Korean catalog
- **THEN** the UI shows Korean text for that key

#### Scenario: Korean key missing defensively falls back
- **WHEN** the active locale is Korean and a key is unexpectedly missing from the Korean catalog
- **THEN** the UI falls back to the English text rather than showing a raw key or blank text

#### Scenario: Release coverage check
- **WHEN** localization validation runs before release
- **THEN** it fails if the Korean catalog is missing normal UI keys that exist in the English source catalog

### Requirement: Native Korean labels
Native shell surfaces owned by Rust, such as the macOS menu-bar labels and tooltip, SHALL resolve Korean labels when the active locale resolves to `ko`, while preserving English fallback for unknown locales.

#### Scenario: Korean native labels shown
- **WHEN** the active locale resolves to Korean
- **THEN** native menu/tray labels and tooltip use Korean wording

#### Scenario: Unknown native locale falls back
- **WHEN** the active locale cannot be resolved to a supported native-label set
- **THEN** native menu/tray labels fall back to English

