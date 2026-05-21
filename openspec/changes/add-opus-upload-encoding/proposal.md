## Why

The batch/SSE recognition path uploads WAV / PCM16 (16 kHz mono) = 32 KB/s (256 kbps): ~320 KB per 10 s, ~1.9 MB at the 60 s cap. On fast wired links the upload time is negligible, but on home/mobile/variable uplinks it adds real latency between releasing the hotkey and seeing text (e.g. a 10 s clip costs ~2.6 s to upload at 1 Mbps↑; a 30 s clip ~7.7 s), and it wastes mobile data.

Opus encodes speech at ~24 kbps with no meaningful ASR accuracy loss — roughly **10× smaller** than PCM16 — turning that 2.6 s into ~0.25 s. The upload-encoder boundary already anticipates this (`UploadEncoder` with `WavPcm16` plus stubbed `WebmOpus`/`M4aAac`/`Mp3`), and OpenAI's transcription endpoint accepts Ogg/Opus.

Per the user's constraint: a compile-time C dependency is acceptable as long as **the end user installs nothing** — so libopus is vendored and statically linked into the app.

## What Changes

- **Add an Ogg/Opus upload encoder** for the batch and SSE paths: 16 kHz mono, speech-tuned VBR (~24 kbps), produced as a self-contained `.ogg` (Ogg-muxed Opus) multipart payload with content type, filename, duration, encoded size, and codec/container metadata.
- **Prefer Opus when the endpoint supports it; otherwise fall back to WAV.** OpenAI default is known-good; unknown/custom endpoints fall back to the verified WAV encoder, and any encode failure falls back to WAV — both surfaced in diagnostics (the existing "encoder unsupported → WAV fallback" rule).
- **Vendor + statically link libopus** (compile-time C dependency) so end users do not install any additional software. Ogg muxing uses a pure-Rust crate.
- **Realtime path is unchanged** — it keeps streaming raw PCM16 per the realtime contract (compression applies only to file uploads, where it actually saves latency).

## Capabilities

### Modified Capabilities
- `speech-recognition-engine`: the pluggable upload encoder gains an Ogg/Opus encoder preferred on supported endpoints, with WAV as the default/fallback; codecs are linked in (no end-user install); realtime stays PCM16.

## Impact

- `crates/nyvox-engine-openai/Cargo.toml`: add `audiopus` (vendored, statically-linked libopus) + a pure-Rust `ogg` muxer.
- `crates/nyvox-engine-openai/src/lib.rs`: implement `OggOpusUploadEncoder` behind the existing `UploadEncoder` trait; wire encoder selection (Opus-preferred + WAV fallback) for batch/SSE multipart; keep WAV path intact; report the selected codec + encoded size in diagnostics.
- Upload level-normalization (existing "Low-volume uploads are level-normalized") runs before Opus encoding, unchanged.
- Non-goals: realtime Opus; AAC/MP3/WebM encoders; any end-user-installed runtime library; changing the canonical 16 kHz mono i16 in-process contract.
