# macOS manual verification checklist

Run on a signed macOS app build when available.

> Verified 2026-05-21 (dev build): activation hotkeys incl. bare right Command,
> close-to-menu-bar with the Dock icon hidden, and AutoInsert across the five
> apps below. Launch-at-login hidden start (task 3.3) is deferred / not yet
> verified.

## First-run and settings

- [ ] First-run onboarding shows remote-recognition disclosure before production dictation.
- [ ] Endpoint host is visible in onboarding, settings, and active HUD.
- [ ] API key setup stores through Keychain; key never appears in exported settings/diagnostics.
- [ ] Capability test classifies endpoint as `batch-only`, `batch+sse`, or `realtime` reserved.
- [ ] Settings sections appear: General, Recognition, Input, Output, Privacy, Diagnostics, Advanced/Future.
- [ ] Input settings allow push-to-talk and toggle; default is push-to-talk.
- [ ] Output settings describe AutoInsert-first behavior; no ordinary output-mode toggle is shown.
- [ ] General settings expose menu bar listening state and Launch at Login.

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
- [x] Menu bar item can reopen settings after the settings window is closed.
- [x] After settings is closed, Nyvox remains only in the menu bar/status area and does not keep a Dock icon.
- [ ] Menu bar menu contains only Open Settings, Start at Login, Pause Listening, and Quit.
- [ ] Checking Pause Listening prevents new hotkey activations; unchecking Pause Listening restores the saved binding.
- [ ] Pause Listening is unchecked again after quitting and restarting Nyvox.
- [ ] Menu bar Quit exits the process instead of only hiding windows.
- [ ] Launch at Login can be enabled/disabled and reports backend failure if unavailable.
- [ ] With onboarding complete, login launch starts hidden with the menu bar item available and no Dock icon.

## Insertion compatibility

Verify insertion in at least five representative apps:

- [x] Safari text field
- [x] Notes
- [x] Slack
- [x] VS Code
- [x] Terminal

Additional insertion safety:

- [x] AutoInsert success records `cg-event-unicode` and does not touch clipboard diagnostics.
- [ ] Secure Input Field blocks automatic insertion in at least two apps/password fields.
- [ ] Secure input block preserves final text and requires explicit user action for clipboard handoff.
- [ ] Pasteboard fallback restores prior clipboard after successful paste.
- [ ] Pasteboard fallback restores prior clipboard on paste failure.
- [ ] CGEvent Unicode primary path does not touch clipboard.

Compatibility evidence:

| Target | Direct CGEvent Unicode result | Notes |
|---|---|---|
| Safari text field | Not yet verified | Required before release-ready claim. |
| Notes | Not yet verified | Required before release-ready claim. |
| Slack or Electron chat app | Not yet verified | Required before release-ready claim. |
| VS Code | Not yet verified | Required before release-ready claim. |
| Terminal | Not yet verified | Required before release-ready claim. |

## Diagnostics

- [ ] Basic diagnostics show permissions, provider capability, upload encoder, network reachability, and last session timings.
- [ ] Diagnostics distinguish direct insertion, explicit copy recovery, and pasteboard retry fallback.
- [ ] Exported/default diagnostics contain no API key, raw audio, target application text, or clipboard payload.
