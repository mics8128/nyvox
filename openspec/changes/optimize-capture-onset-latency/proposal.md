## Why

Recognition is already fast (realtime/SSE/batch, partials, energy VAD, an opt-in realtime warm path). The remaining perceived-latency wins are pure engineering with no added provider cost:

1. The recognition HTTP client is rebuilt on every recognition (`OpenAiCompatibleEngine::new` calls `Client::builder().build()` each time), so every session pays a fresh DNS + TLS handshake and a cold connection pool.
2. The realtime warm path exists but is only triggered once, after the user runs the realtime streaming test (`start_realtime_warm` is called only there), with a 45 s idle window and no re-warm after the warm session is consumed — so normal first utterances are usually cold.
3. The microphone device is enumerated/configured at hotkey-press time, adding device-setup latency to capture onset.

Billing (OpenAI "Managing costs" docs): Realtime **transcription** sessions (Nyvox uses `session.type = "transcription"`) are billed by **audio duration actually processed** (audio appended + committed), not by Response tokens and not by wall-clock connection time; the docs also state there is no charge for network bandwidth or connections. So a warm session that appends **no** audio while idle is strongly indicated to cost nothing — but the idle-transcription-session case is not stated explicitly, so this change treats zero-idle-cost as a requirement to **verify empirically** (hold a warm session idle, confirm no usage) rather than an assumption. The docs warn that streaming silence continuously IS billed by duration, so warming MUST append zero audio while idle.

## What Changes

- **Reuse a warm HTTP client across recognitions.** Share one process-wide `reqwest::blocking::Client` (or an `Arc`-shared client) so the connection pool, DNS cache, and TLS sessions to the recognition host stay warm between utterances. Per-request timeouts replace the per-client timeout so a single client serves all configs.
- **Keep the realtime path warm proactively (cost-free while idle).** When realtime is the **active path** (the user's preference + persisted capability would open realtime for the next session) and the prerequisites are met (verified config, credential present, remote disclosure acknowledged), maintain a warm realtime session in the background: warm on app start / settings change, re-warm after a warm session is consumed, and refresh before the idle window / 60-min session limit — all without ever appending audio while idle, so no audio duration is processed and nothing is billed (to be verified empirically). Note: HTTP client reuse warms only the batch/SSE + model-discovery paths; the realtime WebSocket is warmed by this session-warming, not by the shared client.
- **Pre-cache microphone device readiness.** Resolve and cache the input device + stream config at startup and on device-change, so hotkey-press only builds the stream (no enumeration/negotiation). No continuous capture — the mic is not opened/held while idle, preserving the privacy posture and the macOS mic indicator behavior.

## Capabilities

### Modified Capabilities
- `streaming-voice-input-performance`: add HTTP-client reuse; strengthen the existing realtime warm path from opt-in/one-shot to proactive-and-sustained with an explicit zero-cost-while-idle guarantee; strengthen capture-onset minimization with device-readiness pre-caching.

## Impact

- `crates/nyvox-engine-openai/src/lib.rs`: `OpenAiCompatibleEngine::new` uses a shared client; timeouts move to per-request.
- `src-tauri/src/lib.rs`: trigger/sustain `start_realtime_warm` (app start, settings/credential change, post-consumption re-warm, refresh before expiry); keep the disclosure gate.
- `src-tauri/src/capture.rs`: cache device + config; press-time stream build reuses it; invalidate on device change.
- Non-goals: continuously holding the mic open; any change that sends audio while idle; new STT features; non-macOS device pre-warm beyond what is shared.
