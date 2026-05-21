## ADDED Requirements

### Requirement: Recognition reuses a warm HTTP client
The system SHALL reuse a shared HTTP client across recognition sessions so the connection pool, DNS cache, and TLS sessions to the recognition host stay warm between utterances, rather than constructing a fresh client per recognition. Per-request timeouts SHALL preserve the configured recognition timeout.

#### Scenario: Second utterance reuses the warm client
- **WHEN** a recognition runs after a previous recognition to the same host
- **THEN** it reuses the shared HTTP client (warm connection pool / DNS / TLS) instead of building a new client and paying a fresh handshake

#### Scenario: Per-request timeout preserved
- **WHEN** a recognition request is issued through the shared client
- **THEN** the configured recognition timeout is applied per request, so moving the timeout off the client does not change effective request timeout behavior

#### Scenario: Client sharing is privacy-neutral
- **WHEN** the shared client is used across sessions
- **THEN** no API key, transcript body, target application text, or raw audio is cached or logged as a result of sharing the client

## MODIFIED Requirements

### Requirement: Optional realtime warm path
The system SHALL support a bounded warm path for verified realtime configurations to reduce first-utterance latency without sending audio before the user starts recording. When realtime is the active path and the prerequisites hold (verified configuration, credential present, remote disclosure acknowledged), the system SHALL keep the realtime path warm proactively and SHALL NOT incur any provider token or usage cost while the warm session is idle.

#### Scenario: Configuration verified
- **WHEN** the saved configuration has passed realtime verification and warming is enabled
- **THEN** the system may pre-warm or keep alive realtime connection resources for a bounded idle window without appending microphone audio

#### Scenario: Warm path expires or settings change
- **WHEN** the idle window expires, settings or credential changes, the app suspends, network fails, or the user disables warming
- **THEN** the system closes warmed realtime resources and records only privacy-safe status metadata

#### Scenario: Cold connection during short utterance
- **WHEN** recording begins before the realtime connection is ready
- **THEN** the system stores early audio in a bounded local buffer and appends it in order once the realtime session becomes ready

#### Scenario: Proactive warming when realtime is the active path
- **WHEN** realtime is the active recognition path and the prerequisites hold (verified config, credential present, disclosure acknowledged)
- **THEN** the system warms a realtime session in the background ahead of the next utterance — at app start, after a warm-signature-affecting settings/credential change, and after a warm session has been consumed — so the next first utterance is usually warm

#### Scenario: Warm session refreshed before limits
- **WHEN** a warm realtime session approaches its idle window or the provider session-duration limit
- **THEN** the system refreshes (re-warms) the session so a warm session stays available, closing the prior one

#### Scenario: Warm path is cost-free while idle
- **WHEN** a realtime session is warm and idle (connected, session configured, no microphone audio appended)
- **THEN** the system appends and commits no audio and creates no response, so no provider tokens or usage are billed while warm — only the free idle connection is held

#### Scenario: Warming stops when realtime is no longer the active path
- **WHEN** the active recognition path is no longer realtime, or the user revokes the remote disclosure
- **THEN** the system closes and clears any warm realtime session rather than holding an unused connection

### Requirement: Capture onset latency is minimized
The system SHALL begin microphone capture before performing per-session setup work (settings load, session/buffer construction, recognition-path selection) so device-startup latency overlaps that work and less audio is lost at the start of an utterance. The system SHALL also pre-cache input-device readiness so press-time capture does not pay device enumeration/negotiation cost, without holding the microphone open while idle.

#### Scenario: Setup overlaps device warmup
- **WHEN** a capture session starts
- **THEN** the microphone stream is opened first and frames captured during device warmup are retained for the session rather than dropped while per-session setup runs

#### Scenario: Device readiness pre-cached
- **WHEN** the application has started (and on input-device changes)
- **THEN** the system resolves and caches the input device and stream configuration so a hotkey press only builds and starts the stream, without enumerating devices or renegotiating configuration at press time

#### Scenario: Microphone not held open while idle
- **WHEN** no capture session is active
- **THEN** the microphone stream is not opened or held, so the OS microphone indicator stays off and no audio is captured while idle

#### Scenario: Cached device became unavailable
- **WHEN** the cached input device is no longer available at press time
- **THEN** the system falls back to live device enumeration for that session and refreshes the cache, rather than failing to capture
