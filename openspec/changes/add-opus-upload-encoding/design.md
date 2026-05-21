## Context

`crates/nyvox-engine-openai/src/lib.rs` encodes uploads through an `UploadEncoder` abstraction; only `WavPcm16UploadEncoder` is implemented (16 kHz mono PCM WAV multipart), while `WebmOpus`/`M4aAac`/`Mp3` enum variants return `UnsupportedAudioFormat`. Diagnostics already carry `selected_upload_encoder`. The canonical in-process format is 16 kHz mono i16; the batch/SSE path uploads a whole file after capture; the realtime path streams raw PCM16 and must stay that way (provider requires PCM16). The spec requirement "Pluggable upload audio encoding" already anticipates a compressed encoder with WAV fallback, and "Low-volume uploads are level-normalized" peak-normalizes quiet takes before upload.

User constraint: compile-time C dependency is fine; the end user must not install anything separately → vendor + statically link libopus.

## Goals / Non-Goals

**Goals:** ~10× smaller batch uploads via Ogg/Opus at speech quality; no end-user install; prefer Opus only where supported with safe WAV fallback; realtime untouched; canonical contract unchanged.

**Non-Goals:** realtime Opus; AAC/MP3/WebM; runtime-installed libraries; a user-facing codec setting in v1.

## Decisions

1. **Codec + container: Ogg/Opus.**
   Encode 16 kHz mono i16 with libopus, application = VOIP (speech), VBR ~24 kbps, 20 ms frames; mux packets into an Ogg stream (OpusHead with channel count 1, input sample rate 16000, encoder pre-skip; OpusTags). Upload as `.ogg`, content type `audio/ogg`. OpenAI's transcription endpoint accepts ogg/oga.

   Alternative considered: WebM/Opus (matches the existing `WebmOpus` enum name). Rejected for v1 — Ogg is simpler to mux correctly than WebM; the enum can gain an `OggOpus` variant.

2. **Dependencies: vendored libopus + pure-Rust Ogg.**
   Use a libopus binding that builds a vendored copy and **statically links** it (e.g. `audiopus` / `audiopus_sys`), so the shipped app needs no separately installed library; the build machine needs a C toolchain (acceptable). Ogg muxing uses a pure-Rust crate (e.g. `ogg`). Verify the final binary has no external libopus dynamic link (e.g. `otool -L` shows none).

   Alternative considered: pure-Rust `opus-rs`. Rejected — immature (v0.x), too risky for the recognition hot path.

3. **Selection + fallback.**
   Prefer Opus when the configured endpoint is known/proven to accept it (OpenAI default; via catalog/profile capability), else use WAV. Any Opus init/encode error falls back to WAV for that upload. Record the selected codec + encoded size in diagnostics. This reuses the existing "encoder unsupported → WAV fallback + diagnostics" rule.

4. **Pipeline placement.**
   Encoding stays inside the upload-encoder boundary; capture, session lifecycle, post-processing, insertion, and the realtime path are untouched. Existing pre-upload level normalization runs before Opus encoding.

## Risks / Trade-offs

- **Build toolchain**: vendored libopus needs a C compiler (and possibly CMake) at build time — a build-machine requirement only; confirm CI/build has it. End users unaffected.
- **Static linking**: must confirm libopus is statically linked (no runtime dylib dependency); add a check.
- **Provider format support**: custom endpoints may not accept Opus → gate on capability and fall back to WAV; never hard-fail because of codec choice.
- **Accuracy at low bitrate**: 24 kbps is transparent for ASR in practice; keep the bitrate a named constant so it can move to 32 kbps if any regression appears.
- **Encode CPU/latency**: Opus encode is far cheaper than the upload time it saves; net win on slow links, neutral on fast links for short clips.

## Migration Plan

1. Add deps (vendored/static libopus + pure-Rust ogg); confirm static link.
2. Implement `OggOpusUploadEncoder` behind `UploadEncoder`; unit-test that it produces a valid Ogg/Opus file decodable back to ~the input.
3. Wire selection (Opus-preferred + WAV fallback) + diagnostics.
4. Validate: `cargo test --workspace`, `cargo clippy`, `pnpm --dir ui build`, `openspec validate --all --strict`; manual: compare encoded size vs WAV, confirm transcription accuracy unchanged, confirm `otool -L` shows no external libopus.

Rollback: select the WAV encoder (drop Opus preference); the encoder is isolated behind the trait.

## Open Questions (for review / Codex)

- Default bitrate 24 vs 32 kbps for best size/accuracy on multilingual dictation?
- Ogg vs WebM container — any provider that prefers one? (Leaning Ogg.)
- Should encoder choice become a user setting now, or stay automatic (capability-gated) for v1? (Leaning automatic.)
