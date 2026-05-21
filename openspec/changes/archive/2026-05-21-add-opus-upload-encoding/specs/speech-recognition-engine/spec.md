## MODIFIED Requirements

### Requirement: Pluggable upload audio encoding
The system SHALL encode canonical PCM audio into provider upload payloads through a replaceable upload audio encoder. On the batch and SSE paths the system SHALL prefer a compressed Ogg/Opus payload when the configured endpoint supports it, and SHALL fall back to the WAV encoder otherwise. Any compressed codec SHALL be linked into the application so that the end user does not install any additional software. The realtime path is unaffected and continues to send raw PCM16.

#### Scenario: Opus preferred when supported
- **WHEN** the OpenAI-compatible batch or SSE path prepares a canonical 16 kHz mono segment for upload and the configured endpoint is known or proven to accept Opus
- **THEN** the backend produces a 16 kHz mono Ogg/Opus multipart payload at a speech-tuned bitrate, with content type, filename, duration, encoded size, and codec/container metadata

#### Scenario: WAV used as default and fallback
- **WHEN** the endpoint's Opus support is unknown or unproven, or Opus encoding fails for an upload
- **THEN** the backend uses the WAV encoder to produce a 16 kHz mono PCM WAV multipart payload with content type, filename, duration, encoded size, and codec/container metadata

#### Scenario: Encoder unsupported by provider
- **WHEN** the selected upload encoder is not supported by the configured endpoint or fails provider capability probing
- **THEN** the engine refuses that encoder or falls back to the verified WAV encoder and surfaces the downgrade in diagnostics

#### Scenario: Compressed codec needs no end-user install
- **WHEN** the application ships with the compressed (Opus) encoder
- **THEN** the codec is vendored and statically linked into the application, so using compressed uploads requires no separately installed runtime library on the end user's machine

#### Scenario: Realtime path stays PCM16
- **WHEN** audio is sent on the realtime path
- **THEN** it remains raw 16-bit PCM per the realtime contract, and compression applies only to file-based uploads

#### Scenario: Selected codec recorded in diagnostics
- **WHEN** an upload payload is encoded for a session
- **THEN** diagnostics record the selected encoder/codec and the encoded size without persisting raw audio, transcript text, API keys, or target application text
