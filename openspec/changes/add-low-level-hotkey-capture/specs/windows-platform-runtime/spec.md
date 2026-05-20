## ADDED Requirements

### Requirement: Windows low-level hotkey backend
The Windows runtime SHALL provide a low-level hotkey backend for activation bindings that cannot be represented by the standard global shortcut backend.

#### Scenario: Standard chord uses shortcut backend
- **WHEN** the configured Windows binding is a standard chord supported by the global shortcut backend
- **THEN** the runtime may use the standard shortcut backend and still emits normalized activation press/release events

#### Scenario: Special key uses low-level backend
- **WHEN** the configured Windows binding is an allowlisted special key unsupported by the shortcut backend
- **THEN** the runtime uses the low-level backend to observe key-down and key-up events for that binding

#### Scenario: CapsLock combination preserves single-key behavior
- **WHEN** the configured Windows binding is a `CapsLock+key` prefix combination and the user presses it
- **THEN** the runtime uses the low-level backend for the full combination without making standalone `CapsLock` or standalone suffix key presses unusable

#### Scenario: Unsupported low-level binding is rejected
- **WHEN** the configured Windows binding is a reserved system shortcut, arbitrary scan-code token, arbitrary virtual-key token, or unsupported custom combination
- **THEN** the runtime rejects it before registration and keeps the previously valid binding active

#### Scenario: Low-level backend unavailable
- **WHEN** Windows refuses to install or deliver the low-level hotkey backend
- **THEN** the runtime records a stable hotkey failure, activates a safe fallback when possible, and keeps the app running

#### Scenario: Low-level binding suppresses original key behavior
- **WHEN** a Windows low-level activation binding is registered and the user presses one of its required keys
- **THEN** the runtime prevents that key event from reaching the foreground application when Windows permits low-level hook suppression

#### Scenario: Focused settings capture uses UI listener
- **WHEN** the user starts Windows hotkey capture from settings
- **THEN** the settings UI captures ordinary key events while focused and the native low-level hook remains available as a fallback for special keys

#### Scenario: Injected events ignored
- **WHEN** the Windows low-level backend receives a keyboard event marked as injected
- **THEN** it ignores that event for voice activation

### Requirement: Windows hotkey backend diagnostics
The Windows runtime SHALL expose enough diagnostics to distinguish shortcut registration failures from low-level hook failures.

#### Scenario: Backend status reported
- **WHEN** diagnostics are requested on Windows
- **THEN** the system reports the configured binding, active backend kind, registration state, fallback state, and remediation code

#### Scenario: Key not observable
- **WHEN** the user attempts to capture a key that does not reach Windows user-mode keyboard events
- **THEN** the system reports the key as not observable instead of saving a broken binding
