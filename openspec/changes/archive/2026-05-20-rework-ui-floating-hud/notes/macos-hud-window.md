# macOS HUD Window Behavior — Verification Plan & Notes

> Checked against: Tauri v2 window config + `WebviewWindow` API. Date: 2026-05-20.
> Status: window plumbing implemented; **interactive macOS observation deferred to the desktop smoke test (tasks 8.3 / 9.5)** because it requires a signed-or-dev GUI session that cannot be exercised headlessly.

## What was configured

`src-tauri/tauri.conf.json` declares a second window `hud`:

- `decorations: false` — borderless (no title bar / traffic lights)
- `transparent: true` — allows the React HUD to paint a rounded translucent surface over a clear background
- `alwaysOnTop: true` — floats above the user's active app
- `skipTaskbar: true` — keeps it out of the Windows taskbar / Alt-Tab (no effect on macOS Dock; see below)
- `resizable: false`, `shadow: false`, `focus: false`, `visible: false` (hidden until a session needs it)

The `hud` label is added to `src-tauri/capabilities/default.json` so the window inherits `core:default` (event listen + window show/hide) permissions.

## Verification vehicle (no throwaway PoC commands)

Rather than temporary `__hud_poc_show/hide` commands that would be deleted, the **real** HUD lifecycle commands implemented in Group 5 (`show_hud` / `hide_hud` / the `dispatch_session_event` seam) plus the frontend debug fixture (`hud.html?debug=1`, DEV-only) are the verification vehicle. To observe behavior on a real Mac:

1. `pnpm --dir ui dev` then `cargo tauri dev` (full toolchain, GUI session).
2. From the settings window devtools console: `window.__TAURI__.core.invoke('show_hud')` (or trigger the debug fixture).
3. Observe the checklist below.

## macOS checklist to confirm on real hardware

- [ ] HUD shows with no title bar, no traffic lights, rounded translucent surface (transparent background works)
- [ ] HUD stays above the foreground app (always-on-top)
- [ ] HUD does **not** steal keyboard focus from the previously active app (`focus: false` + not calling `set_focus`)
- [ ] HUD does **not** appear as its own tile in Mission Control / does not get its own Space
- [ ] Typing target after a session is the original app, not Nyvox

## Known macOS caveats / fallbacks (if checklist fails)

- **Dock icon**: `skipTaskbar` does not remove the macOS Dock icon for the *app*. The HUD window itself is not a separate Dock item, but the Nyvox process keeps its Dock icon. Making Nyvox a pure background agent requires `LSUIElement`/`ActivationPolicy::Accessory`, which also hides the settings window from the Dock — deferred until the menu-bar/tray milestone (see design.md Open Questions).
- **Focus stealing**: if `focus: false` in config is not honored on show, call `WebviewWindow::show()` **without** `set_focus`, and if needed set the native panel to non-activating. As a stronger fallback, promote the HUD `NSWindow` to an `NSPanel` with `.nonactivatingPanel` style mask via a small macOS-only shim. Record here if needed.
- **Appears in Mission Control / wrong Space**: call `set_visible_on_all_workspaces(true)` on the HUD window after creation so it follows the user across Spaces and does not anchor to one Space.
- **Transparency artifacts / opaque corners**: ensure the React HUD root paints `background: transparent` on `html, body, #root` and only the inner pill has a background; on macOS also confirm `transparent: true` is set before first show.

## Follow-up adjustments to design decisions

If the focus/Mission-Control fallbacks above are required, that does not change Decision 1 (multi-window) or Decision 7 (bottom-center positioning); it only adds a macOS-only window-attribute shim during HUD creation. Update Decision 1's risk note if an `NSPanel` shim becomes necessary.
