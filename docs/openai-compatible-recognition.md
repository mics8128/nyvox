# OpenAI-compatible recognition configuration

Nyvox MVP uses an OpenAI-compatible remote transcription endpoint. Default endpoint is `https://api.openai.com`; request URL is resolved to `/v1/audio/transcriptions` unless the configured URL already points at that path.

## Defaults

- Model: `gpt-4o-mini-transcribe`
- Upload encoder: `wav-pcm16`
- Input to recognition layer: 16 kHz mono signed 16-bit PCM
- Upload payload: multipart `file` field containing 16 kHz mono PCM WAV
- Partial transcripts: enabled; SSE is used when endpoint/model supports `stream=true`

## Expected request fields

Batch and SSE requests send multipart form fields:

- `file`: encoded WAV payload
- `model`: configured model
- `response_format`: `json`
- `language`: `zh` for Traditional Chinese / mixed profile, `en` for English
- `prompt`: optional user/profile prompt
- `stream=true`: SSE path only

## Expected response shapes

Batch path expects JSON with a `text` string and optional `model` string. Incompatible shapes map to `ProviderIncompatible` without storing raw audio or secrets.

SSE path expects `text/event-stream` events:

- `transcript.text.delta`
- `transcript.text.done`

Deltas receive monotonic per-request sequence numbers. Out-of-order upstream sequence values are dropped and recorded in diagnostics.

## Provider compatibility

Endpoints are classified by capability probe:

- `batch-only`
- `batch+sse`
- `realtime` (reserved for future WebSocket adapter)

If `stream=true` is rejected or returns a non-SSE shape, Nyvox downgrades to batch and records the downgrade. Compressed encoders (WebM/Opus, M4A/AAC, MP3, provider-specific) are reserved future slots and must be capability-probed before use.

## Error mapping

- Missing endpoint/model: `ConfigurationMissing`
- Missing credential: `CredentialMissing`
- 401/403: `ProviderAuthFailed`
- Quota exhausted: `ProviderQuotaExhausted`
- 429: `ProviderRateLimited`
- Timeout: `RecognitionTimeout`
- Network/connect failure: `NetworkUnreachable`
- Unsupported encoder/audio: `UnsupportedAudioFormat` / `EncoderFailure`
