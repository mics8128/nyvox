## Why

Nyvox cannot currently explain which app/window it thought the user was dictating into, nor can it pass a small amount of safe foreground context to transcription models that support prompts. This makes debugging target/focus mistakes hard and leaves high-accuracy models such as `gpt-4o-transcribe` without the simple title context that could improve recognition of app-, page-, or document-specific terms.

## What Changes

- Capture a best-effort active application context snapshot at recording start, before Nyvox HUD/settings focus can distort the target.
- First version captures L1/L2 metadata only: app name, bundle id or executable identity, pid, foreground window title, focused element role/subrole when available, capture status, and fallback reason.
- Do **not** capture page contents, selected text, cursor-near text, clipboard contents, full URLs, or document snippets.
- Build a minimal context fragment stating the foreground app name and window title verbatim, for example a lead line followed by `App: GitHub` / `Title: Pull request #42 - fix realtime transcript`. Do not classify the app/site, infer intent, or instruct the model how to write.
- Send that prompt fragment only when active-title sharing is enabled and the recognition path supports prompts:
  - batch transcription
  - SSE transcription
  - realtime `server-vad`
- Omit the context prompt on realtime `continuous` / `ManualCommitLowDelay` paths, including `gpt-realtime-whisper`, and record the omitted reason in diagnostics.
- Expose developer diagnostics showing both the captured context and the actual prompt-context delivery decision, including the exact prompt fragment sent when one was sent.
- Keep context capture and prompt sending separately controllable, privacy-bounded, and degradable: missing permissions, disabled title sharing, or unsupported platform APIs should not block dictation.

## Capabilities

### New Capabilities

- `active-application-context`: Defines the foreground application/window snapshot contract, safe data boundary, platform fallback semantics, prompt-fragment construction from the current title, and session diagnostics for captured/sent context.

### Modified Capabilities

- `speech-recognition-engine`: Recognition requests gain an optional context prompt fragment that is sent only on prompt-compatible provider paths and omitted with a diagnostic reason on incompatible realtime session shapes.
- `voice-input-settings-diagnostics`: Settings/disclosure gain an active-window-title sharing control; developer diagnostics expose the captured active context, prompt support decision, exact context prompt text sent, and omission reason for each local session with an explicit bounded-context carve-out.
- `voice-input-ui`: First-run onboarding disclosure is updated so users are told that audio is sent remotely and, when enabled, the active window title may also be sent as recognition context.

## Impact

- `crates/nyvox-core`: add DTOs for active application context, capture status, prompt delivery status, and safe local-session diagnostics.
- `crates/nyvox-platform-macos`: add best-effort macOS foreground app/window/focused-role capture using AppKit/CoreGraphics/Accessibility APIs as appropriate; degrade when Accessibility is missing.
- `crates/nyvox-platform-windows`: extend the existing foreground-window probe with process identity/window title and lightweight focused/class metadata; defer full UI Automation role support unless needed.
- `src-tauri/src/platform.rs`: expose a cross-platform `active_application_context()` wrapper with unsupported-platform fallback.
- `src-tauri/src/capture.rs`: snapshot context once at recording start, attach it to the session, build prompt context for supported recognition paths, and record delivery metadata.
- `crates/nyvox-engine-openai/src/lib.rs`: thread the context prompt through existing batch/SSE prompt handling and realtime `server-vad`; preserve the existing no-prompt behavior for continuous/manual-low-delay realtime shapes.
- `crates/nyvox-core/src/settings/mod.rs`, `src-tauri/src/lib.rs`, and `ui/src/settings/**`: add active-window-title sharing setting/disclosure, include captured context and prompt delivery details in developer diagnostics and copyable local session events, and update onboarding/privacy copy.
