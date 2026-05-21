# windows-platform-runtime Specification

## Purpose
Defines the Windows platform adapter contract for readiness, insertion, permissions, and platform-specific runtime behavior.

## Requirements
### Requirement: Windows platform adapter is selected at runtime build
The system SHALL compile and launch on Windows using a Windows platform adapter instead of macOS-only platform symbols.

#### Scenario: Windows build selects Windows adapter
- **WHEN** Nyvox is built for Windows
- **THEN** the Tauri shell uses Windows readiness, insertion, permission remediation, and retry-insertion implementations without linking macOS frameworks or invoking macOS-only commands

#### Scenario: macOS build remains unchanged
- **WHEN** Nyvox is built for macOS
- **THEN** the Tauri shell continues to use the macOS platform adapter and preserves existing macOS readiness, permission request, and insertion behavior

#### Scenario: Unsupported platform build
- **WHEN** Nyvox is built for an unsupported desktop platform
- **THEN** platform-specific operations fail closed with stable unsupported-platform errors rather than silently claiming readiness

### Requirement: Windows credential storage is OS-backed in release builds
The system SHALL store API keys through the platform credential store on Windows release builds and SHALL NOT persist API keys to plain settings files.

#### Scenario: Windows credential store available
- **WHEN** the user saves an API key on Windows and the release credential store is reachable
- **THEN** the key is written through the OS-backed credential integration under a Nyvox-scoped service identifier and excluded from exported settings or diagnostics

#### Scenario: Windows credential store unavailable
- **WHEN** the Windows credential store integration fails
- **THEN** the system refuses to persist the API key, surfaces `CredentialStorageUnavailable`, and does not fall back to a plain configuration file in release builds

#### Scenario: Debug credential storage remains explicit
- **WHEN** Nyvox runs in a debug build
- **THEN** the existing development credential path MAY be used, and the UI SHALL indicate a development credential source without exposing the key value

### Requirement: Windows readiness diagnostics use Windows remediation
The system SHALL report Windows readiness using stable diagnostic fields and Windows-appropriate remediation guidance.

#### Scenario: Windows microphone and device ready
- **WHEN** microphone access is available and an input device can be opened on Windows
- **THEN** diagnostics report microphone/input readiness as healthy

#### Scenario: Windows microphone unavailable
- **WHEN** microphone privacy settings, OS policy, or device failure prevents capture on Windows
- **THEN** diagnostics report the stable microphone or device error and provide Windows remediation text rather than macOS System Settings links

#### Scenario: Windows hotkey unavailable
- **WHEN** the configured global hotkey cannot be registered on Windows
- **THEN** diagnostics record the hotkey failure, the runtime falls back to the default registrable chord, and the app still launches

#### Scenario: Windows insertion blocked by target privilege
- **WHEN** the active target cannot receive injected input because of foreground-target, desktop, or integrity-level restrictions
- **THEN** diagnostics report insertion as blocked with a stable error and preserve any final transcript for recovery

### Requirement: Windows native insertion diagnostics
The system SHALL report native Windows text insertion readiness separately from microphone, hotkey, credential, and generic insertion readiness.

#### Scenario: Native insertion attempt available
- **WHEN** Nyvox runs on Windows and a foreground window is available for an insertion attempt
- **THEN** diagnostics report the Windows AutoInsert backend as available for an attempt and identify the backend as `sendinput-unicode`

#### Scenario: Native insertion target missing
- **WHEN** Nyvox runs on Windows and no foreground window is available for an insertion attempt
- **THEN** diagnostics report Windows AutoInsert readiness as unavailable with guidance to focus a writable text target

#### Scenario: Native insertion compatibility proven by insertion
- **WHEN** a foreground Windows target rejects injected Unicode input despite a foreground window being present
- **THEN** the insertion attempt returns a stable insertion error, preserves the final transcript for recovery, and does not treat the target as proven compatible

#### Scenario: Native insertion clipboard-free
- **WHEN** Nyvox reports Windows native insertion diagnostics
- **THEN** diagnostics state that automatic insertion is clipboard-free

### Requirement: Windows low-level hotkey backend
The Windows runtime SHALL provide a low-level hotkey backend for activation bindings that cannot be represented by the standard global shortcut backend.

#### Scenario: Standard chord uses shortcut backend
- **WHEN** the configured Windows binding is a standard chord supported by the global shortcut backend
- **THEN** the runtime may use the standard shortcut backend and still emits normalized activation press/release events

#### Scenario: Special key uses low-level backend
- **WHEN** the configured Windows binding is an allowlisted special key unsupported by the shortcut backend
- **THEN** the runtime uses the low-level backend to observe key-down and key-up events for that binding

#### Scenario: Unsupported low-level binding is rejected
- **WHEN** the configured Windows binding is a reserved system shortcut, a Windows key, a `CapsLock` binding, arbitrary scan-code token, arbitrary virtual-key token, or unsupported custom combination
- **THEN** the runtime rejects it before registration and keeps the previously valid binding active

#### Scenario: Low-level backend unavailable
- **WHEN** Windows refuses to install or deliver the low-level hotkey backend
- **THEN** the runtime records a stable hotkey failure, activates a safe fallback when possible, and keeps the app running

#### Scenario: Low-level binding suppresses original key behavior
- **WHEN** a Windows low-level activation binding is registered and the user presses one of its required keys
- **THEN** the runtime prevents that key event from reaching the foreground application when Windows permits low-level hook suppression

#### Scenario: Focused settings capture uses UI listener
- **WHEN** the user starts Windows hotkey capture from settings
- **THEN** the settings UI captures ordinary key events while focused and validates the candidate before saving, without installing a native capture hook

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
