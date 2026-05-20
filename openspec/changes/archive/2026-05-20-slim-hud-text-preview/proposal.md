## Why

The HUD is now the primary live feedback surface for streaming dictation, but it buries the one thing the user cares about — the words being recognized. The transcript is rendered as muted secondary text under a redundant state label, truncated with a trailing ellipsis that hides the *newest* words, while the sanitized endpoint host adds noise. The goal is a single-line, text-first HUD that always shows the latest recognized text and nothing the user doesn't need.

## What Changes

- Make the live transcript the primary content of the HUD pill: a single line, text-first, with the tail anchored so the most recently recognized words stay visible (overflow scrolls/fades from the leading edge, never truncates the end).
- Drop the redundant prominent state label when transcript text is present; show a faint neutral hint (e.g. listening/recognizing) only when there is no text yet.
- **Remove the endpoint host and any elapsed-time chrome from the HUD pill** — these are diagnostic details, not session feedback.
- Keep a small left-side state indicator (compact waveform while audio is live, spinner while finalizing/inserting, dot on terminal states) and the cancel affordance during active capture.
- On success, briefly show the full final text before the HUD auto-hides.
- Tighten the default pill height to match the slimmer single-line layout.

## Capabilities

### New Capabilities
<!-- None: this refines presentation of an existing capability. -->

### Modified Capabilities
- `voice-input-ui`: The "Voice input HUD lifecycle" requirement changes which information the HUD presents — the recording/recognizing states no longer require the sanitized endpoint host or elapsed recording time, and the partial-transcript display is specified as text-first, single-line, tail-anchored on the newest text.

## Impact

- `ui/src/hud/themes/MiniTheme.tsx` — pill layout: text-first single line, tail auto-scroll, removed host/label chrome, adaptive indicator.
- `ui/src/hud/hud.css` — pill restyle, `.hud-preview` tail-anchored masking, removal of `.hud-host`, compacted waveform.
- `src-tauri/src/lib.rs` — `HUD_DEFAULT_HEIGHT` reduced for the slimmer pill.
- No change to session-event payloads, Rust capture pipeline, or the failure recovery card.
