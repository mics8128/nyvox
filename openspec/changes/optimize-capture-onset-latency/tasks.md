## 1. Reuse a warm HTTP client

- [x] 1.1 Add a process-wide shared `reqwest::blocking::Client` (e.g. `OnceLock<Client>`) in `nyvox-engine-openai`; `OpenAiCompatibleEngine::new` clones the shared client instead of `Client::builder().build()`.
- [x] 1.2 Move the timeout from the client builder to per-request `RequestBuilder::timeout(config.timeout)` on every recognition/transcription request (batch, SSE, multipart) so one client serves all configs.
- [x] 1.3 Verify no API key/transcript/audio is cached or logged by the sharing change.

## 2. Proactive, cost-free realtime warming

- [x] 2.1 Tighten `realtime_warming_enabled` to require BOTH `remote_disclosure_acknowledged` AND realtime being the active path (profile proves realtime + user preference selects it). Trigger `start_realtime_warm` proactively when those hold: at app startup, on warm-signature/active-path-affecting settings/credential change, and immediately after a warm session is consumed.
- [x] 2.2 Refresh (re-warm) before the idle window and before the provider 60-min session limit; keep `clear_realtime_warm` on disclosure-off / signature change / network failure / realtime no longer active.
- [x] 2.3 Assert warming appends/commits NO audio and creates no response while idle (cost-free); keep the `remote_disclosure_acknowledged` gate.

## 3. Pre-cache microphone device readiness

- [x] 3.1 Resolve and cache the input device + stream config at startup; press-time `open_input_stream` reuses the cache and only builds/plays the stream.
- [x] 3.2 Invalidation: at press time cheaply validate the cached device id/name against the current default input device (no cpal change event exists); re-enumerate + refresh the cache when it differs or the device is gone. Do not open/hold the mic while idle (indicator stays off).

## 4. Validation

- [x] 4.1 Run `cargo test --workspace`, `cargo clippy --workspace`, `pnpm --dir ui build`, `openspec validate --all --strict`.
- [x] 4.2 Manual onset check: cold vs warm realtime first-utterance latency; confirm second-utterance batch reuses the warm client.
- [ ] 4.3 Billing sanity check: hold a warm realtime session idle and confirm it produces no provider usage (no audio committed, no response created). Deferred — to be verified later by the user.
