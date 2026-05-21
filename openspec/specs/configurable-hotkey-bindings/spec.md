# configurable-hotkey-bindings Specification

## Purpose
TBD - created by archiving change add-low-level-hotkey-capture. Update Purpose after archive.
## Requirements
### Requirement: Configurable activation binding model
The system SHALL store voice activation hotkeys as normalized bindings that preserve platform-independent intent and platform-specific key identity when needed.

#### Scenario: Existing hotkey migrates to binding model
- **WHEN** Nyvox loads settings containing the existing plain hotkey string
- **THEN** the system migrates it to a normalized activation binding without changing the user's effective hotkey

#### Scenario: Binding stores low-level Windows identity
- **WHEN** a Windows user captures an allowlisted special key that requires low-level identity
- **THEN** the system stores the normalized binding with enough platform-specific data to register the same activation key on subsequent launches

#### Scenario: Unsupported platform-specific token
- **WHEN** a binding contains a platform-specific token unsupported by the current operating system
- **THEN** the system rejects that binding for activation on that platform and falls back to a safe default or previously valid binding

### Requirement: Special key binding support
The system SHALL support user-facing names for ordinary keys and special keys used for voice activation.

#### Scenario: Function and media keys
- **WHEN** the user captures or enters a supported function, media, or application key
- **THEN** the system normalizes it to a stable binding string and displays a readable label

#### Scenario: Side-specific modifiers
- **WHEN** the user captures a left or right modifier key as part of a binding
- **THEN** the system preserves side-specific identity when the platform backend can observe it

#### Scenario: Allowlisted bare modifier activation
- **WHEN** the user captures an allowlisted single modifier key such as `RControl` or `RAlt`
- **THEN** the system treats it as a low-level binding instead of routing it through the standard shortcut backend

#### Scenario: CapsLock prefix activation
- **WHEN** the user captures `CapsLock` held with another supported key such as `CapsLock+A`
- **THEN** the system treats the combination as a low-level binding while preserving normal single-key `CapsLock` and suffix-key behavior when the full combination is not pressed

#### Scenario: Unsafe low-level candidate
- **WHEN** the user captures a reserved or unsupported low-level key such as single `CapsLock`, `LControl`, `LSuper`, `Escape`, `Alt+F4`, a scan-code token, or an arbitrary virtual-key token
- **THEN** the system rejects the candidate, keeps the saved binding unchanged, and shows a remediation message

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

### Requirement: macOS ordinary chord capture
The system SHALL support capture, validation, persistence, and re-registration of ordinary macOS activation chords from onboarding and settings.

#### Scenario: Capture macOS ordinary chord
- **WHEN** a macOS user starts hotkey capture and presses an ordinary supported chord such as Command+Shift+Space or Control+Option+Space
- **THEN** Nyvox records the candidate, normalizes it to the stored binding model, and displays a readable label before saving

#### Scenario: Save macOS ordinary chord
- **WHEN** the user confirms a valid macOS ordinary chord
- **THEN** Nyvox persists the binding, unregisters the previous activation binding, registers the new binding, and reports the new active binding in diagnostics

#### Scenario: Save macOS right-side modifier
- **WHEN** the user confirms a valid macOS bare right-side modifier such as right Command
- **THEN** Nyvox persists the binding, unregisters the previous activation binding, registers it through the macOS low-level activation module, and reports the new active binding in diagnostics

#### Scenario: Activate macOS right-side modifier
- **WHEN** the saved macOS activation binding is a bare right-side modifier and the user presses it
- **THEN** Nyvox starts or stops the voice capture according to the configured activation mode without using the Windows low-level hook

#### Scenario: Reject unsupported macOS special key
- **WHEN** the user captures a key that the macOS capture path cannot observe or Nyvox cannot safely register
- **THEN** Nyvox leaves the saved binding unchanged and shows a remediation message that the key is unsupported on this platform

#### Scenario: Reset macOS hotkey
- **WHEN** the user resets the activation binding on macOS
- **THEN** Nyvox restores the macOS default binding and re-registers it with the standard shortcut backend

### Requirement: macOS hotkey registration respects pause state
The hotkey backend SHALL coordinate with the macOS listening pause state.

#### Scenario: Hotkey pressed while paused
- **WHEN** listening is paused and the user presses the configured hotkey
- **THEN** Nyvox does not start a capture session and does not unregister or forget the configured binding

#### Scenario: Resume preserves binding
- **WHEN** the user resumes listening after a pause
- **THEN** the previously configured binding remains active without requiring the user to save it again

### Requirement: Platform-specific hotkey modules
The system SHALL keep hotkey capture and activation registration in platform-specific modules rather than mixing macOS and Windows behavior in common flow code.

#### Scenario: macOS capture strategy
- **WHEN** the user starts hotkey capture on macOS
- **THEN** the macOS hotkey module reports the WebView capture strategy for ordinary chords, maps Command to the product's cross-platform command/control binding token, and does not use Windows low-level hook behavior

#### Scenario: Windows capture strategy
- **WHEN** the user starts hotkey capture on Windows
- **THEN** the Windows hotkey module owns native low-level capture and activation registration, preserving Windows-specific low-level bindings without consuming macOS WebView Command/right-modifier logic

#### Scenario: Common hotkey flow
- **WHEN** common settings or onboarding code needs to capture or register a hotkey
- **THEN** it consumes platform module strategy/results and does not branch directly on macOS versus Windows implementation details

