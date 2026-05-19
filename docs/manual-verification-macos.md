# macOS manual verification checklist

Run on a signed macOS app build when available.

## First-run and settings

- [ ] First-run onboarding shows remote-recognition disclosure before production dictation.
- [ ] Endpoint host is visible in onboarding, settings, and active HUD.
- [ ] API key setup stores through Keychain; key never appears in exported settings/diagnostics.
- [ ] Capability test classifies endpoint as `batch-only`, `batch+sse`, or `realtime` reserved.
- [ ] Settings sections appear: General, Recognition, Input, Output, Privacy, Diagnostics, Advanced/Future.
- [ ] Input settings allow push-to-talk and toggle; default is push-to-talk.
- [ ] Output settings allow auto-insert and clipboard-only; preview-first is hidden/disabled/future.

## Permissions

- [ ] Microphone permission missing state shows remediation.
- [ ] Accessibility permission missing state shows remediation.
- [ ] Input Monitoring permission missing state shows remediation.

## Voice input flows

- [ ] Push-to-talk press starts recording.
- [ ] Push-to-talk release stops recording and starts recognition.
- [ ] Toggle press starts recording; second toggle stops.
- [ ] Silence-only capture short-circuits with no-speech/no-transcript outcome.
- [ ] HUD recording view shows waveform/audio level, elapsed timer, endpoint host, and cancel.
- [ ] HUD recognizing view shows batch waiting or SSE partial transcript.
- [ ] HUD rate-limit state appears when engine reports paused-by-rate-limit.
- [ ] HUD success toast reports inserted/copied.
- [ ] HUD failure recovery preserves final/partial text and offers Copy, Retry Insert, Close.

## Insertion compatibility

Verify insertion in at least five representative apps:

- [ ] Safari text field
- [ ] Notes
- [ ] Slack
- [ ] VS Code
- [ ] Terminal

Additional insertion safety:

- [ ] Clipboard-only mode copies final text and does not auto-insert.
- [ ] Secure Input Field blocks automatic insertion in at least two apps/password fields.
- [ ] Secure input block preserves final text and requires explicit user action for clipboard handoff.
- [ ] Pasteboard fallback restores prior clipboard after successful paste.
- [ ] Pasteboard fallback restores prior clipboard on paste failure.
- [ ] CGEvent Unicode primary path does not touch clipboard.

## Diagnostics

- [ ] Basic diagnostics show permissions, provider capability, upload encoder, network reachability, and last session timings.
- [ ] Exported/default diagnostics contain no API key, raw audio, target application text, or clipboard payload.
