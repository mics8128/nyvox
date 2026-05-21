# Hotkey Bindings

Nyvox stores voice activation as a normalized hotkey binding. The capture runtime receives only activation pressed/released events; each operating system owns its own backend.

## Syntax

- Standard chords: `CmdOrCtrl+Shift+Space`, `Control+Alt+F9`
- Named special keys: `F13`, `F24`, `AppsKey`, `Media_Play_Pause`, `Volume_Mute`
- Modifier keys: `Control`, `Shift`, `Alt`
- Side-specific modifiers: `LControl`, `RControl`, `LShift`, `RShift`, `LAlt`, `RAlt`
- CapsLock prefix combinations: `CapsLock+A`, `CapsLock+Space`

The settings UI capture flow is preferred over hand-written syntax because it records what the platform actually reports.

## Backend Selection

Nyvox uses the standard global shortcut backend for ordinary chords. Platform modules own the exceptions that the shortcut backend cannot reliably represent.

On macOS, `CapsLock+<key>` prefix bindings use a macOS CGEvent tap activation backend. This requires Input Monitoring permission. The event tap suppresses CapsLock while it is acting as the Nyvox prefix so the hotkey does not toggle the system CapsLock state. Other macOS ordinary chords continue to use the standard shortcut backend.

The Windows low-level allowlist is intentionally small:

- `RControl`
- `RAlt`
- `CapsLock+<key>` prefix combinations
- `AppsKey`
- `F13` through `F24`
- `Media_Play_Pause`, `Media_Stop`, `Media_Next`, `Media_Prev`
- `Volume_Mute`, `Volume_Up`, `Volume_Down`

On Windows, low-level bindings use a keyboard hook for background observation and suppression. This matters for bindings such as bare `RControl`: pressing the key starts activation without also sending that modifier to the active application.

Arbitrary Windows `vkNN` and `scNNN` bindings are not accepted by the macOS product UI in this version.

## Reserved Bindings

Nyvox rejects bindings that are too likely to break normal app or system behavior:

- `Escape`, because it cancels hotkey capture
- Single `CapsLock`; CapsLock is supported only as a prefix combination
- Single letters or numbers
- Bare `Shift`, `LShift`, `RShift`
- Bare `LControl`, `LSuper`, and `RSuper`
- `Alt+F4`
- `Alt+Tab`
- Any `Win` / `Super` binding

Ordinary shortcut chords, including common `Ctrl+...` and `Alt+...` combinations, are accepted and routed through the standard shortcut backend. When a chord is captured with left/right modifier identity, Nyvox normalizes it to generic `Control`, `Alt`, or `Shift` so the standard backend can handle it without side-specific assumptions. Unsupported low-level candidates are rejected instead of being stored. Use an ordinary shortcut chord through the standard backend, a macOS `CapsLock+key` prefix binding, or one of the Windows low-level allowlisted special keys.

## Capture Flow

When the settings window has focus, macOS capture uses a WebView capture-phase keyboard listener so the UI can record normal chords and `CapsLock+<key>` candidates without defocusing the window. Windows capture uses its native low-level hook for special keys that the WebView may not expose. Capture ends when the user releases the candidate key, presses `Esc`, or times out.

## Limitations

- Some hardware or keyboard firmware handles special keys before Windows user-mode apps can observe them.
- Elevated or protected desktops may block low-level delivery to a non-elevated Nyvox process.
- Nyvox ignores injected keyboard events in the low-level hook so native text insertion cannot recursively trigger capture through that path.

## Windows Hook Probe

If no low-level hotkey or capture flow sees key events, run the standalone hook probe outside the Tauri app:

```powershell
cargo run --manifest-path src-tauri\Cargo.toml --bin hook_probe -- 10
```

Press the candidate hotkey during the 10 second window. If the probe prints no `key-down` or `key-up` rows, Windows is not delivering low-level keyboard events to this process in the current desktop/integrity context. If the probe sees events but Nyvox does not, the bug is in Nyvox registration or binding matching.

To verify suppression separately, run:

```powershell
cargo run --manifest-path src-tauri\Cargo.toml --bin hook_probe -- 10 --suppress
```

During that window, observed keys should not reach the foreground app. This is useful for checking whether low-level suppression works on the current desktop/session.
