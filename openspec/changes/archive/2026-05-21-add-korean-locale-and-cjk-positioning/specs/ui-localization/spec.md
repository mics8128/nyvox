## MODIFIED Requirements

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

## ADDED Requirements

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
