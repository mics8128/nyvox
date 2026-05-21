# Hotkey Bindings

Nyvox stores voice activation as a normalized hotkey binding. The capture runtime receives only activation pressed/released events; each operating system owns its own backend.

## Syntax

- Standard chords: `CmdOrCtrl+Shift+Space`, `Control+Alt+F9`
- Named special keys: `F13`, `F24`, `AppsKey`, `Media_Play_Pause`, `Volume_Mute`
- Modifier keys: `Control`, `Shift`, `Alt`
- Side-specific modifiers: `LControl`, `RControl`, `LShift`, `RShift`, `LAlt`, `RAlt`, `LSuper`, `RSuper`
- CapsLock prefix combinations (Windows only): `CapsLock+A`, `CapsLock+Space`

The settings UI capture flow is preferred over hand-written syntax because it records what the platform actually reports.

## Backend Selection

Nyvox uses the standard global shortcut backend for ordinary chords on every platform; that backend reports both pressed and released, so it drives push-to-talk and toggle. Platform modules own the low-level exceptions the shortcut backend cannot reliably represent.

**macOS** supports, as low-level bindings, a single bare right-side modifier — right Command (`RSuper`), right Option (`RAlt`), or right Control (`RControl`) — via a CGEvent tap that observes the modifier's physical press/release (suitable for push-to-talk). These need Input Monitoring permission. `CapsLock` is intentionally **not** supported on macOS: it is a system toggle with no observable physical hold, so it cannot form a reliable chord (a true held `CapsLock+key` would require a Karabiner-class DriverKit virtual-HID extension, which is out of scope). On macOS, `Super` is the Command key, so bare right Command is a valid activation key rather than a reserved Windows key.

**Windows** keeps a small low-level allowlist, observed and suppressed via a keyboard hook:

- `RControl`
- `RAlt`
- `CapsLock+<key>` prefix combinations
- `AppsKey`
- `F13` through `F24`
- `Media_Play_Pause`, `Media_Stop`, `Media_Next`, `Media_Prev`
- `Volume_Mute`, `Volume_Up`, `Volume_Down`

The Windows hook matters for bindings such as bare `RControl`: pressing the key starts activation without also sending that modifier to the active application. Arbitrary `vkNN` / `scNNN` bindings are not accepted by the product UI in this version.

## Reserved Bindings

Validation lives in Rust (the single source of truth) and is surfaced to the UI as stable codes localized by the message catalog. Nyvox rejects bindings that are too likely to break normal app or system behavior, ordinary typing, or capture cancellation:

- `Escape` anywhere in a binding (it cancels hotkey capture)
- A single ordinary key (e.g. `Space`, `Tab`, `F5`, an arrow key) on the standard backend
- Single letters or numbers
- `Shift` as the only modifier plus a single character (e.g. `Shift+N` — that is just capitalized typing)
- Bare `Shift`, `LShift`, `RShift`
- Bare `LControl` and `LSuper`
- `CapsLock` as a single key (and any `CapsLock` binding on macOS)
- `Alt+F4`, `Alt+Tab`
- Any `Win` / `Super` binding — except a bare right `Super` (right Command) on macOS

Ordinary shortcut chords, including common `Ctrl+...` and `Alt+...` combinations, are accepted and routed through the standard shortcut backend. When a chord is captured with left/right modifier identity, Nyvox normalizes it to generic `Control`, `Alt`, `Shift`, or `CmdOrCtrl` so the standard backend can handle it without side-specific assumptions. Unsupported low-level candidates are rejected instead of being stored. Use an ordinary chord through the standard backend, a single right-side modifier on macOS, or one of the Windows low-level allowlisted keys.

## Capture Flow

When the settings window has focus, macOS capture uses a WebView capture-phase keyboard listener so the UI can record normal chords without defocusing the window. A single bare right-side modifier keeps its side identity (`MetaRight` → `RSuper`), while multi-key chords normalize their modifiers to the generic standard form. Windows capture uses its native low-level hook for special keys the WebView may not expose, streaming the in-progress chord for a live preview. Capture ends when the user releases the candidate key, presses `Esc`, or times out, and the captured candidate is validated immediately (before save) so the reason for any rejection is shown right away.

## Limitations

- Some hardware or keyboard firmware handles special keys before user-mode apps can observe them.
- Elevated or protected desktops (Windows) may block low-level delivery to a non-elevated Nyvox process.
- Nyvox ignores injected keyboard events in the low-level hook so native text insertion cannot recursively trigger capture through that path.
- macOS cannot observe a held `CapsLock`, so `CapsLock`-based activation is unavailable there.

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
