## MODIFIED Requirements

### Requirement: Binding capture and validation
The settings UI SHALL let the user record, validate, and reset the activation binding without hand-writing syntax, giving live feedback while capture is active and validating the captured candidate at capture time.

#### Scenario: Capture a binding
- **WHEN** the user starts hotkey capture and presses a supported key or standard chord
- **THEN** the system records only that candidate binding, stops capture, and shows the normalized label before saving

#### Scenario: Live capture feedback
- **WHEN** capture is active and the user is pressing or holding keys that have not yet completed a binding
- **THEN** the system shows the in-progress chord as it is being pressed, on both the WebView capture path and the native capture path, before the candidate is finalized

#### Scenario: Candidate validated at capture time
- **WHEN** capture completes with a reserved or unsupported candidate
- **THEN** the system reports the specific reserved/unsupported reason immediately after capture, without requiring the user to press save to learn it, and does not record it as a saveable candidate

#### Scenario: Binding cannot be observed
- **WHEN** the user presses a hardware or driver-handled key that the platform cannot observe
- **THEN** the system leaves the saved binding unchanged and explains that the key was not observable

#### Scenario: Reset to default
- **WHEN** the user resets the hotkey binding
- **THEN** the system restores the platform default binding and re-registers activation with the appropriate backend

### Requirement: Unsafe shortcut protection
The system SHALL reject activation bindings that are likely to break window management, input-method switching, ordinary typing, or the capture cancellation flow.

#### Scenario: Reserved system shortcut
- **WHEN** the user captures or tries to save `Alt+F4` or `Alt+Tab`, or any binding containing `Esc`
- **THEN** the system rejects the candidate and explains why it cannot be used

#### Scenario: Windows key binding
- **WHEN** the user captures or tries to save any binding containing the generic `Super`/`Win` key or left `Super`
- **THEN** the system rejects the candidate so Windows shell behavior stays outside Nyvox hotkey handling, except that on macOS bare right `Super` is treated as the right Command activation key rather than a Windows key

#### Scenario: Common editing chord
- **WHEN** the user captures or tries to save a common editing chord such as `Ctrl+C`
- **THEN** the system accepts the binding as an ordinary shortcut chord and routes it through the standard shortcut backend

#### Scenario: Single character key
- **WHEN** the user captures or tries to save a single letter or number
- **THEN** the system rejects the binding to avoid accidental activation while typing

#### Scenario: Single ordinary key
- **WHEN** the user captures or tries to save a single ordinary key on the standard backend, such as `Space`, `Tab`, `F5`, or an arrow key
- **THEN** the system rejects the binding and asks for a modifier, while still allowing the platform's allowlisted bare activation keys

#### Scenario: Shift plus single character
- **WHEN** the user captures or tries to save a binding whose only modifier is `Shift` together with a single letter or number, such as `Shift+N`
- **THEN** the system rejects the binding because it is ordinary capitalized typing, while accepting the same key with a non-Shift modifier such as `Ctrl+Shift+N`

#### Scenario: Left control single key
- **WHEN** the user captures `LControl` as a single-key activation binding
- **THEN** the system rejects the candidate so the original left-side control behavior remains available

## ADDED Requirements

### Requirement: Platform-scoped low-level activation
The system SHALL scope low-level (non-standard-shortcut) activation bindings to what each platform can observe reliably, accept them only on platforms that support them, and otherwise route activation through the standard shortcut backend.

#### Scenario: macOS bare right-side modifiers
- **WHEN** a macOS user selects a single right-side modifier — right Command, right Option, or right Control
- **THEN** the system accepts it as a low-level binding and activates via the macOS event tap on physical press/release, suitable for push-to-talk

#### Scenario: macOS rejects CapsLock and other low-level keys
- **WHEN** a macOS user tries to save `CapsLock`, a `CapsLock`-prefix chord, or another low-level key that macOS cannot observe as a held key
- **THEN** the system rejects it and directs the user to a standard chord or a supported right-side modifier

#### Scenario: Windows low-level set
- **WHEN** a Windows user selects right Control, right Alt, a `CapsLock`-prefix chord, an `F13`–`F24` key, the menu key, or a media key
- **THEN** the system accepts it as a low-level binding and activates via the Windows low-level keyboard hook

#### Scenario: Standard chords on every platform
- **WHEN** the user selects a chord whose modifiers are generic (`Ctrl`/`Alt`/`Shift`/`Cmd`-or-`Ctrl`) plus a key
- **THEN** the system routes it through the standard shortcut backend on every platform, reporting both press and release for push-to-talk and toggle
