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
The settings UI SHALL let the user record, validate, and reset the activation binding without hand-writing syntax.

#### Scenario: Capture a binding
- **WHEN** the user starts hotkey capture and presses a supported key or standard chord
- **THEN** the system records only that candidate binding, stops capture, and shows the normalized label before saving

#### Scenario: Binding cannot be observed
- **WHEN** the user presses a hardware or driver-handled key that the platform cannot observe
- **THEN** the system leaves the saved binding unchanged and explains that the key was not observable

#### Scenario: Reset to default
- **WHEN** the user resets the hotkey binding
- **THEN** the system restores the platform default binding and re-registers activation with the appropriate backend

### Requirement: Unsafe shortcut protection
The system SHALL reject activation bindings that are likely to break window management, input-method switching, or the capture cancellation flow.

#### Scenario: Reserved system shortcut
- **WHEN** the user captures or tries to save `Esc`, `Alt+F4`, or `Alt+Tab`
- **THEN** the system rejects the candidate and explains why it cannot be used

#### Scenario: Windows key binding
- **WHEN** the user captures or tries to save any binding containing `Win`, `Super`, `LSuper`, or `RSuper`
- **THEN** the system rejects the candidate so Windows shell behavior remains outside Nyvox hotkey handling

#### Scenario: Common editing chord
- **WHEN** the user captures or tries to save a common editing chord such as `Ctrl+C`
- **THEN** the system accepts the binding as an ordinary shortcut chord and routes it through the standard shortcut backend

#### Scenario: Single character key
- **WHEN** the user captures or tries to save a single letter or number
- **THEN** the system rejects the binding to avoid accidental activation while typing

#### Scenario: Left control single key
- **WHEN** the user captures `LControl` as a single-key activation binding
- **THEN** the system rejects the candidate so the original left-side control behavior remains available

