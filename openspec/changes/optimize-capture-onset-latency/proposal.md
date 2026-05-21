## Why

Recognition is already fast (realtime/SSE/batch, partials, energy VAD, an opt-in realtime warm path). The remaining perceived-latency wins are pure engineering with no added provider cost:

1. The recognition HTTP client is rebuilt on every recognition (`OpenAiCompatibleEngine::new` calls `Client::builder().build()` each time), so every session pays a fresh DNS + TLS handshake and a cold connection pool.
2. The realtime warm path exists but is only triggered once, after the user runs the realtime streaming test (`start_realtime_warm` is called only there), with a 45 s idle window and no re-warm after the warm session is consumed — so normal first utterances are usually cold.
3. The microphone device is enumerated/configured at hotkey-press time, adding device-setup latency to capture onset.

Verified billing fact (OpenAI "Managing costs" docs): an idle Realtime WebSocket session costs nothing — there is no per-connection, per-session, per-minute, or bandwidth charge; cost accrues only when audio is committed / a Response is created. So sustaining a warm session while idle adds **zero** token/usage cost, as long as no audio is appended before the user speaks.

## What Changes

- **Reuse a warm HTTP client across recognitions.** Share one process-wide `reqwest::blocking::Client` (or an `Arc`-shared client) so the connection pool, DNS cache, and TLS sessions to the recognition host stay warm between utterances. Per-request timeouts replace the per-client timeout so a single client serves all configs.
- **Keep the realtime path warm proactively (cost-free).** When realtime is the active path and the prerequisites are met (verified config, credential present, remote disclosure acknowledged), maintain a warm realtime session in the background: warm on app start / settings change, re-warm after a warm session is consumed, and refresh before the idle window / 60-min session limit — all without ever appending audio while idle, so nothing is billed.
- **Pre-cache microphone device readiness.** Resolve and cache the input device + stream config at startup and on device-change, so hotkey-press only builds the stream (no enumeration/negotiation). No continuous capture — the mic is not opened/held while idle, preserving the privacy posture and the macOS mic indicator behavior.

## Capabilities

### Modified Capabilities
- `streaming-voice-input-performance`: add HTTP-client reuse; strengthen the existing realtime warm path from opt-in/one-shot to proactive-and-sustained with an explicit zero-cost-while-idle guarantee; strengthen capture-onset minimization with device-readiness pre-caching.

## Impact

- `crates/nyvox-engine-openai/src/lib.rs`: `OpenAiCompatibleEngine::new` uses a shared client; timeouts move to per-request.
- `src-tauri/src/lib.rs`: trigger/sustain `start_realtime_warm` (app start, settings/credential change, post-consumption re-warm, refresh before expiry); keep the disclosure gate.
- `src-tauri/src/capture.rs`: cache device + config; press-time stream build reuses it; invalidate on device change.
- Non-goals: continuously holding the mic open; any change that sends audio while idle; new STT features; non-macOS device pre-warm beyond what is shared.
