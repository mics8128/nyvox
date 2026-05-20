## Context

The HUD is a borderless floating Tauri window (`hud` label) driven entirely by real `session-event` payloads. Rendering is split: `HudRoot.tsx` reduces events into a `HudView`, and a registered theme (`MiniTheme`) renders the pill / recovery card. The pill currently stacks a prominent state label, a muted partial-transcript line, and a sanitized endpoint host line; the transcript uses `white-space: nowrap; text-overflow: ellipsis`, which truncates the *end* — exactly the newest words during streaming. Window height is fixed by `HUD_DEFAULT_HEIGHT` (72px) on first show and then corrected by a `ResizeObserver` that calls `adjust_hud_height`.

The streaming realtime path emits cumulative partial transcripts (`emit_partial`, hud_state `recognizing`) and continues to emit `audio-level` events while audio flows. Final text arrives as `final-transcript` (hud_state `success`), shown for `HUD_SUCCESS_HIDE_DELAY_MS` before auto-hide.

## Goals / Non-Goals

**Goals:**
- Make the recognized text the visual hero of the pill: single line, text-first.
- Always keep the newest recognized words visible when the line overflows.
- Remove non-feedback chrome (endpoint host, any elapsed-time) and the redundant always-on state label.
- Keep the pill slim and quiet; preserve the failure recovery card unchanged.

**Non-Goals:**
- No changes to session-event payloads, the Rust capture/recognition pipeline, or `hud_state` semantics.
- No multi-line captions or transcript history (single line by explicit user choice).
- No redesign of the failure recovery card.

## Decisions

**1. Tail-anchored single line via programmatic scroll, not CSS truncation.**
Render the transcript in a `nowrap; overflow-x: hidden` container and, on each text update, set `scrollLeft = scrollWidth` so the tail (newest words) stays in view. On `success`, scroll back to `0` so the final text reads from the start. Alternatives considered: `direction: rtl` (breaks CJK/punctuation ordering) and `flex justify-content: flex-end` (pushes short text to the right, reads unnaturally). Programmatic scroll keeps short text left-aligned and only shifts once it overflows.

**2. Leading-edge fade only when overflowing.**
Apply a `mask-image` (transparent → opaque) on the leading edge so clipped text fades instead of hard-cutting. Toggle this via an `is-clip` class computed in the same effect (`scrollWidth > clientWidth`), so short, non-overflowing text is never faded.

**3. State label demoted to a fallback hint.**
When transcript text exists, show only the text. When it does not (active state, no delta yet), show a faint neutral hint per state (listening / recognizing / finalizing / inserting). This satisfies the spec's "neutral state indicator when no transcript exists" without a permanent label line.

**4. Adaptive left indicator from existing data.**
Reuse the rolling `levels` buffer: show the compact waveform while audio energy is present (covers live dictation even after state flips to `recognizing`), the spinner while finalizing/inserting with no audio, and a dot on terminal states. This needs no Rust change because `audio-level` events already keep flowing during the realtime hold.

**5. Slim the default height.**
Lower `HUD_DEFAULT_HEIGHT` to ~56px so the first painted frame matches the single-line pill; the existing `ResizeObserver` → `adjust_hud_height` path still fine-tunes to actual DOM height. Recovery height is unchanged.

## Risks / Trade-offs

- [Programmatic `scrollLeft` on `overflow: hidden`] → Works in the WebKit webview Tauri uses on macOS; verified visually with the dev fixture (`hud.html?debug=1`). The mask fade also covers the seam if a frame lands mid-scroll.
- [Waveform↔spinner flicker during a speech pause] → The 9-bar rolling buffer retains energy briefly, and a short threshold (≈0.03) avoids flicker on micro-pauses; worst case is a brief spinner, which is still an accurate "processing" cue.
- [Lower default height causing a first-frame clip] → ResizeObserver corrects within a frame; 56px is chosen with margin over the measured single-line content so there is no visible clip.
- [Losing the endpoint host as a reassurance cue] → The host remains available in Settings → Diagnostics; the HUD is for live feedback, not configuration, and the spec change makes this explicit.
