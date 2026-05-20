# Global Shortcut — implementation notes

Date: 2026-05-20. Crate: `tauri-plugin-global-shortcut` 2.3.1 (global-hotkey 0.7).

## What was wired
- Plugin added via `Builder::new().with_handler(...)`. Handler reads `event.state`
  (`ShortcutState::Pressed` / `Released`) and forwards `CaptureCommand::Pressed/Released`
  into the capture worker channel (`CaptureChannel` managed state).
- Shortcut registered in `setup()` from `settings.hotkey` (default `CmdOrCtrl+Shift+Space`).
  Registration failure logs and falls back to the default chord.
- Accelerator parser accepts `CmdOrCtrl|Cmd|Command|Super`, `Ctrl|Control`, `Alt|Option`,
  `Shift` + a key (`Space`, letters, …). **Bare modifiers (RightOption) are not registrable.**

## Activation-mode mapping
Lives in the worker, not the source:
- push-to-talk: Pressed (idle) → start; Released → stop.
- toggle: Pressed (idle) → start; Pressed (recording) → stop; Released ignored.

## Must verify on real macOS (folded into task 7.4)
- [ ] Pressed AND Released both fire for the chord (push-to-talk relies on Released).
- [ ] Chord does not collide with a system shortcut (e.g., input-source switch). If it
      does, change the default or expose hotkey editing.
- [ ] Toggle press/press works.

If Released is unreliable for chords on macOS, fall back to toggle semantics for that key
and note it in the UI (see design Decision 1 / Risk 1).

## Future
"Hold right Option to talk" is a separate change: a CGEvent flagsChanged tap (needs Input
Monitoring) that feeds the same `CaptureCommand::Pressed/Released` intents — new producer,
no worker/cpal/session/HUD changes.
