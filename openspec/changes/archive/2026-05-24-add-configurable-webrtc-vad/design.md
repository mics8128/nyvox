## Context

The current capture path has two separable concerns:

- Speech gate: decide whether the user actually spoke so silence/noise-only captures do not reach recognition.
- Capture cleanup: clean the PCM that will be sent to recognition through DC offset removal, adaptive attenuation, AGC, and limiting.

This change only makes the speech gate backend configurable. The cleanup stage remains in place regardless of backend.

## Goals / Non-Goals

**Goals:**
- Keep `energy` as the stable default.
- Add WebRTC VAD as an experimental alternative for developer-mode testing.
- Provide relaxed, normal, and aggressive WebRTC modes.
- Persist the selected backend and apply it to newly started sessions.
- Make diagnostics show the selected backend and read as grouped operational status instead of a raw field dump.

**Non-Goals:**
- Add RNNoise or any audio denoising model.
- Replace the current capture cleanup stage.
- Use WebRTC VAD to rewrite or post-process recognized text.
- Make WebRTC VAD the production default before local testing.
- Add raw-audio retention or benchmark recording.

## Decisions

- `energy` remains the default for compatibility and predictable behavior.
- WebRTC modes are stored as plain strings in settings: `webrtc-relaxed`, `webrtc-normal`, `webrtc-aggressive`.
- WebRTC VAD receives 30 ms canonical PCM frames and accumulates voiced duration just like the energy gate, preserving the existing minimum voiced-duration semantics.
- Realtime non-speech suppression continues to use the existing cleanup gate in this change. WebRTC initially controls the final speech/no-speech decision only, reducing blast radius.
- The developer Input section owns the VAD backend control. Normal users do not see the control unless developer mode is enabled.
- Diagnostics presents grouped cards with short labels and highlights real operational values: VAD backend, provider path, permissions, hotkey, insertion, and recent sessions.

## Risks / Trade-offs

- WebRTC VAD may reject very quiet speech depending on aggressiveness. Mitigation: keep energy as default and offer a relaxed mode.
- The WebRTC backend adds a native C dependency through the crate build. Mitigation: keep the dependency isolated in `nyvox-core` and verify workspace tests/build.
- Using WebRTC only for final no-speech gating means realtime silence suppression still follows the existing cleanup gate. This is intentional for a first experiment; realtime gating can be moved later if tests justify it.
