## ADDED Requirements

### Requirement: macOS system integration settings
The settings shell SHALL expose macOS system integration controls for background presence and launch behavior without requiring developer mode.

#### Scenario: Show macOS background controls
- **WHEN** Nyvox runs on macOS and the user opens settings after onboarding
- **THEN** the settings UI exposes Launch at Login and background/menu-bar status controls in a user-facing section

#### Scenario: Toggle launch at login
- **WHEN** the user toggles Launch at Login
- **THEN** the setting is applied through the backend autostart mechanism, the UI reflects the confirmed backend state, and failures preserve the previous effective state

#### Scenario: Show listening pause state
- **WHEN** listening is paused or resumed from the menu bar
- **THEN** the settings UI shows the same listening state on the next read and does not display a stale active status

### Requirement: User-facing output behavior is AutoInsert-first
The settings shell SHALL present output behavior as AutoInsert-first with recovery fallback, not as a user-selectable output mode.

#### Scenario: Output section rendered
- **WHEN** the user opens Output settings
- **THEN** the UI explains that Nyvox attempts direct insertion first and preserves text for copy/retry fallback when insertion fails, without exposing an ordinary auto-insert versus clipboard-only toggle

#### Scenario: Clipboard fallback is recovery
- **WHEN** insertion cannot complete safely
- **THEN** the UI routes the user to the HUD recovery actions rather than asking the user to preselect clipboard-only behavior

### Requirement: Onboarding includes editable hotkey setup
The onboarding wizard SHALL let macOS users configure the activation hotkey instead of only displaying the default binding.

#### Scenario: Configure hotkey during onboarding
- **WHEN** the user reaches the onboarding hotkey step on macOS
- **THEN** the wizard provides capture, validation, save, and reset controls for ordinary supported activation chords

#### Scenario: Continue with default hotkey
- **WHEN** the user leaves the hotkey unchanged during onboarding
- **THEN** Nyvox keeps the default binding, clearly shows it, and uses it for the test dictation step

#### Scenario: Invalid onboarding hotkey
- **WHEN** the captured onboarding hotkey is invalid, reserved, or cannot be registered
- **THEN** Nyvox keeps the previous valid binding and shows a remediation message before the user proceeds
