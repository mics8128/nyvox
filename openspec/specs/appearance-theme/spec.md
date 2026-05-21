# appearance-theme Specification

## Purpose
TBD - created by archiving change redesign-settings-page. Update Purpose after archive.
## Requirements
### Requirement: Theme mode selection
The system SHALL let the user choose an appearance theme of "system", "light", or "dark" from the settings UI, and SHALL persist the choice across application restarts as a non-secret preference in the regular settings store.

#### Scenario: Default theme is system
- **WHEN** the application runs for the first time and no theme preference is stored
- **THEN** the effective theme follows the operating system's appearance, and the stored theme preference is "system"

#### Scenario: Selecting an explicit theme
- **WHEN** the user selects "light" or "dark" in the settings UI
- **THEN** the settings window switches to that theme immediately and the choice is persisted to the regular settings store

#### Scenario: Theme persists across restart
- **WHEN** the user has selected a theme and later relaunches the application
- **THEN** the previously selected theme is applied on startup without requiring re-selection

#### Scenario: Theme is stored as a non-secret preference
- **WHEN** the theme preference is persisted
- **THEN** it is written to the regular settings store (alongside other UI preferences such as locale) and MUST NOT be written to the OS credential store / Keychain used for the API key

### Requirement: Preference and effective theme are distinct
The system SHALL distinguish the persisted theme preference (system/light/dark) from the per-window effective theme (light/dark), deriving the effective theme deterministically from the preference.

#### Scenario: Saving preference persists before broadcasting
- **WHEN** the user changes the theme preference
- **THEN** the backend persists the preference first and only then notifies windows of the change, so a failed save does not leave windows showing a theme that was not stored

#### Scenario: System preference derives effective theme live
- **WHEN** the preference is "system"
- **THEN** the effective theme is derived from the live `prefers-color-scheme` state at the moment of resolution rather than a cached snapshot taken earlier

### Requirement: System theme following
When the theme preference is "system", the application SHALL resolve the effective theme from the operating system's color scheme and SHALL update live when the OS appearance changes.

#### Scenario: OS appearance changes while running
- **WHEN** the theme preference is "system" and the operating system switches between light and dark appearance while the app is running
- **THEN** the application updates the effective theme to match without a restart

#### Scenario: Explicit theme ignores OS changes
- **WHEN** the theme preference is "light" or "dark" and the operating system appearance changes
- **THEN** the application keeps the user's explicitly chosen theme and does not follow the OS change

#### Scenario: Returning to system reflects the current OS state
- **WHEN** the user switches from "system" to an explicit theme, the OS appearance then changes, and the user switches back to "system"
- **THEN** the effective theme reflects the current OS appearance, not the appearance that was active before the explicit choice

### Requirement: Theme applied across all windows
The selected theme SHALL be applied consistently to every Nyvox window, including the settings window and the HUD window, via a shared apply path driven by a theme-changed notification.

#### Scenario: HUD reflects the active theme
- **WHEN** a voice session shows the HUD while a theme is active
- **THEN** the HUD renders using the same theme tokens (colors/contrast) as the settings window

#### Scenario: Theme change propagates to an open HUD
- **WHEN** the user changes the theme while the HUD is visible
- **THEN** the HUD updates to the new theme without needing to be hidden and reshown

#### Scenario: Theme change propagates to a hidden then reshown HUD
- **WHEN** the user changes the theme while the HUD is hidden, and the HUD is later shown by a new session
- **THEN** the HUD appears already using the current theme

#### Scenario: Theme change propagates to an open settings window
- **WHEN** the user changes the theme while the settings window is open
- **THEN** the settings window updates to the new theme without needing to be reopened

### Requirement: No flash of incorrect theme on launch
The application SHALL apply the resolved theme before first paint so that a window does not visibly flash an incorrect theme during startup, even though the authoritative preference is read asynchronously.

#### Scenario: Startup with stored dark theme on a light OS
- **WHEN** the stored preference is "dark" (or resolves to dark) and a window opens
- **THEN** the window paints in dark from the first frame without briefly showing a light background

#### Scenario: First paint uses a synchronous cache, corrected by the authoritative source
- **WHEN** a window starts up before the asynchronous settings read completes
- **THEN** it applies the effective theme from a synchronous, non-authoritative cache (falling back to "system" when absent), and once the authoritative preference is read it reconciles to that value

### Requirement: Reduced-motion respect
The settings UI and the HUD SHALL respect the operating system's reduced-motion preference and SHALL disable or minimize non-essential transition and animation effects when reduced motion is requested.

#### Scenario: Reduced motion enabled in settings
- **WHEN** the operating system requests reduced motion
- **THEN** non-essential settings UI animations (e.g., tab/section transitions, decorative motion) are disabled or reduced while functional state changes remain visible

#### Scenario: Reduced motion enabled for the HUD
- **WHEN** the operating system requests reduced motion and the HUD is shown
- **THEN** the HUD's non-essential animations (e.g., waveform, spinner) are disabled or reduced while the functional recording/processing state remains visible

### Requirement: Appearance and IA strings are localized
All appearance/theme controls and any new information-architecture or search labels introduced by this change SHALL be present in every supported locale catalog, and the localization release gate SHALL fail when keys are missing.

#### Scenario: New theme/IA keys exist in all locales
- **WHEN** a theme, navigation, or search label string is added to the source catalog
- **THEN** the same key is present in the English source and all other supported locale catalogs (zh-TW, zh-CN, ja, ko, es)

#### Scenario: Missing localization blocks release
- **WHEN** the localization check (`check:i18n`) runs and any theme/IA/search key is missing from a locale
- **THEN** the check fails and the build is not releasable until the keys are supplied

