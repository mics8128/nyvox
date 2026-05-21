# Research notes

## Sources checked

- Tauri v2 System Tray documentation: https://v2.tauri.app/learn/system-tray/
- Tauri v2 Autostart plugin documentation: https://v2.tauri.app/plugin/autostart/
- Apple Human Interface Guidelines, The menu bar: https://developer.apple.com/design/human-interface-guidelines/the-menu-bar
- Apple SwiftUI `MenuBarExtra`: https://developer.apple.com/documentation/swiftui/menubarextra
- Apple AppKit `NSStatusBar`: https://developer.apple.com/documentation/appkit/nsstatusbar
- Apple CoreGraphics `CGEventKeyboardSetUnicodeString`: https://developer.apple.com/documentation/coregraphics/cgevent/keyboardsetunicodestring%28stringlength%3Aunicodestring%3A%29
- Apple CoreGraphics event access functions: https://developer.apple.com/documentation/coregraphics/core_graphics_functions
- Apple Accessibility `AXUIElementSetAttributeValue`: https://developer.apple.com/documentation/applicationservices/1460434-axuielementsetattributevalue
- Apple InputMethodKit `IMKServer`: https://developer.apple.com/documentation/inputmethodkit/imkserver

## Findings

### Menu bar presence

Apple positions menu bar extras as app-specific functionality exposed by an icon while the app is running, including when the app is not frontmost. Apple also notes menu bar extras can be hidden when menu bar space is constrained, so Nyvox cannot rely on the icon location or permanent visibility as the only signal.

Tauri v2 supports tray/menu bar icons through the `tray-icon` feature and exposes Rust builders for tray icons and menus. That matches this codebase better than embedding a SwiftUI `MenuBarExtra`, because the Tauri shell already owns window lifecycle, hotkey registration, HUD, and process shutdown.

Decision: use Tauri tray/menu bar APIs from Rust, keep menu actions command-like and small, and keep settings as the richer surface.

### Launch at login

Tauri's autostart plugin explicitly supports macOS and documents the `MacosLauncher::LaunchAgent` path. This is safer than writing a LaunchAgent plist directly because plugin state can be enabled, disabled, and queried through a supported dependency.

Decision: add the autostart plugin and treat the backend state as the source of truth. Persisted settings should mirror confirmed backend state, not replace it.

### macOS direct insertion

The current macOS adapter already attempts direct insertion using a Quartz keyboard event with a Unicode string, then posts it through CoreGraphics. Apple documents the Unicode-string setter, but also states that application frameworks may ignore the Unicode string and do their own translation from virtual key code and event state.

Implication: CGEvent Unicode insertion is the correct current primary path, but it cannot be treated as universally reliable. The change should add diagnostics and compatibility verification rather than replacing it with clipboard or claiming it works everywhere.

Decision: keep CGEvent Unicode as the primary AutoInsert path; preserve text and expose explicit recovery if the path fails or a target is known incompatible.

### AXUIElement direct mutation

Apple's accessibility API can set attributes such as values on accessibility elements, but calls may fail with unsupported attribute, invalid element, cannot complete, or not implemented. This means AXUIElement can be useful for a later compatibility spike, but it is not a drop-in "insert at caret" primitive across apps.

Decision: do not implement AXUIElement insertion in this change. Mention it as a future adapter experiment after CGEvent compatibility evidence is collected.

### InputMethodKit

InputMethodKit's `IMKServer` creates input-controller objects for input-method sessions. This is the deeper native route, but it implies creating and installing an input method and changing the user's input-source workflow.

Decision: keep IMK out of this change. It needs a separate proposal covering packaging, signing, input-source UX, per-app compatibility, and rollback.

### Output mode

The product behavior should not ask users to choose "clipboard mode" in normal use. Voice input should attempt AutoInsert first. Clipboard operations are either explicit recovery actions or internal fallback mechanics with save/restore isolation.

Decision: no ordinary Output mode toggle. Replace the output setting surface with explanation and diagnostics for direct insertion versus recovery path.
