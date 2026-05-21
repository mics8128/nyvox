## Why

The batch/SSE recognition path uploads WAV / PCM16 (16 kHz mono) = 32 KB/s (256 kbps): ~320 KB per 10 s, ~1.9 MB at the 60 s cap. On fast wired links the upload time is negligible, but on home/mobile/variable uplinks it adds real latency between releasing the hotkey and seeing text (e.g. a 10 s clip costs ~2.6 s to upload at 1 Mbps↑; a 30 s clip ~7.7 s), and it wastes mobile data.

Opus encodes speech at ~24 kbps with no meaningful ASR accuracy loss — roughly **10× smaller** than PCM16 — turning that 2.6 s into ~0.25 s. The upload-encoder boundary already anticipates this (`UploadEncoder` with `WavPcm16` plus stubbed `WebmOpus`/`M4aAac`/`Mp3`), and OpenAI's transcription endpoint accepts Ogg/Opus.

Per the user's constraint: a compile-time C dependency is acceptable as long as **the end user installs nothing** — so libopus is vendored and statically linked into the app.

## What Changes

- **Add an Ogg/Opus upload encoder** for the batch and SSE paths: 16 kHz mono, speech-tuned VBR (**32 kbps default**, `OPUS_APPLICATION_VOIP`), produced as a self-contained `.ogg` (Ogg-muxed Opus) multipart payload with content type, filename, duration, encoded size, and codec/container metadata. 32 kbps (not 24) is the initial default because multilingual dictation (zh/ja) is more sensitive to consonant/fricative/timing detail; still ~8× smaller than PCM16 WAV. Keep the bitrate a named constant and only lower toward 24 kbps after a WER check shows no regression.
- **Prefer Opus only on endpoints proven to accept it; otherwise fall back to WAV.** Gate on an **explicit catalog capability flag** (`opus_upload_supported`), not inferred from `batch_supported`/`sse_supported` (those only prove endpoint shape, not accepted file codecs) and **not** via a runtime probe (adds latency, can consume quota, false confidence). OpenAI default is marked known-good; unknown/custom endpoints default to the verified WAV encoder, and any encode failure falls back to WAV — both surfaced in diagnostics (the existing "encoder unsupported → WAV fallback" rule). This is a **behavior change**: `upload_encoder` currently hard-fails on unsupported variants, so the new automatic preference + per-upload WAV fallback must replace that hard-fail for the Opus path.
- **Vendor + statically link libopus** (compile-time C dependency) so end users do not install any additional software. The build forces no-pkg-config / static (`OPUS_NO_PKG`/`LIBOPUS_NO_PKG`, `OPUS_STATIC`/`LIBOPUS_STATIC`) so a developer's Homebrew libopus is never linked, and verifies with `otool -L`. Ogg muxing uses a pure-Rust crate that is **container-level only and not Opus-aware** — we own all `OpusHead`/`OpusTags` and granule-position/pre-skip math.
- **Realtime path is unchanged** — it keeps streaming raw PCM16 per the realtime contract (compression applies only to file uploads, where it actually saves latency).

## Capabilities

### Modified Capabilities
- `speech-recognition-engine`: the pluggable upload encoder gains an Ogg/Opus encoder preferred on supported endpoints, with WAV as the default/fallback; codecs are linked in (no end-user install); realtime stays PCM16.

## Impact

- `crates/nyvox-core`: add a new `OggOpus` variant to the upload-format enum (the enum has `WebmOpus` but no `OggOpus`), plus an explicit `opus_upload_supported` capability field on the model catalog/profile (default false; true only for endpoints proven to accept Opus, e.g. the OpenAI default).
- `crates/nyvox-engine-openai/Cargo.toml`: add a vendored, statically-linked libopus binding (evaluate `libopus_sys` with `bundled`+`static`, or `audiopus_sys` with `OPUS_NO_PKG`/`OPUS_STATIC`) + a pure-Rust `ogg` muxer.
- `crates/nyvox-engine-openai/src/lib.rs`: implement `OggOpusUploadEncoder` behind the existing `UploadEncoder` trait (own the `OpusHead`/`OpusTags`, 48 kHz-timeline granule positions, and encoder-lookahead pre-skip — the `ogg` crate does none of this); wire encoder selection (Opus-preferred where `opus_upload_supported` + WAV fallback) for batch/SSE multipart; keep WAV path intact; report the selected codec + encoded size in diagnostics.
- Upload level-normalization (existing "Low-volume uploads are level-normalized") runs before Opus encoding, unchanged.
- Non-goals: realtime Opus; AAC/MP3/WebM encoders; any end-user-installed runtime library; changing the canonical 16 kHz mono i16 in-process contract.
