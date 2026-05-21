## Context

`crates/nyvox-engine-openai/src/lib.rs` encodes uploads through an `UploadEncoder` abstraction; only `WavPcm16UploadEncoder` is implemented (16 kHz mono PCM WAV multipart), while `WebmOpus`/`M4aAac`/`Mp3` enum variants return `UnsupportedAudioFormat`. Diagnostics already carry `selected_upload_encoder`. The canonical in-process format is 16 kHz mono i16; the batch/SSE path uploads a whole file after capture; the realtime path streams raw PCM16 and must stay that way (provider requires PCM16). The spec requirement "Pluggable upload audio encoding" already anticipates a compressed encoder with WAV fallback, and "Low-volume uploads are level-normalized" peak-normalizes quiet takes before upload.

User constraint: compile-time C dependency is fine; the end user must not install anything separately → vendor + statically link libopus.

## Goals / Non-Goals

**Goals:** ~10× smaller batch uploads via Ogg/Opus at speech quality; no end-user install; prefer Opus only where supported with safe WAV fallback; realtime untouched; canonical contract unchanged.

**Non-Goals:** realtime Opus; AAC/MP3/WebM; runtime-installed libraries; a user-facing codec setting in v1.

## Decisions

1. **Codec + container: Ogg/Opus.**
   Encode 16 kHz mono i16 with libopus, application = `OPUS_APPLICATION_VOIP` (speech intelligibility; **not** `RESTRICTED_LOWDELAY`, which is for realtime streaming, not file upload), VBR **32 kbps default**, 20 ms frames; mux packets into an Ogg stream. **The Ogg muxer is container-level only and not Opus-aware — we own all codec headers and timing:** write `OpusHead` (channel count 1, original input sample rate 16000, **pre-skip = the encoder lookahead reported by libopus**) and `OpusTags`, and set **granule positions on Opus's 48 kHz timeline** (not the 16 kHz input timeline). The final granule position controls end-trimming / decoded sample count even though seeking is irrelevant for a one-shot upload; wrong pre-skip/granulepos yields wrong duration, clipped leading/trailing audio, or provider-side decode rejection. Upload as `.ogg`, content type `audio/ogg`. OpenAI's transcription endpoint accepts ogg/oga.

   Bitrate rationale: 32 kbps (not 24) is the initial default — multilingual dictation (zh/ja) is more sensitive to consonant/fricative/timing detail, and 32 kbps mono is still ~8× smaller than 256 kbps PCM16 WAV, so the latency win remains large. Keep it a named constant; lower toward 24 kbps only in a follow-up if WER tests on zh/ja show no regression.

   Alternative considered: WebM/Opus (matches the existing `WebmOpus` enum name). Rejected for v1 — Ogg is simpler to mux correctly than WebM; add a new `OggOpus` variant to the core enum.

2. **Dependencies: vendored libopus + pure-Rust Ogg.**
   Use a libopus binding that builds a **vendored** copy and **statically links** it, so the shipped app needs no separately installed library; the build machine needs a C toolchain + **CMake** (acceptable). Evaluate **`libopus_sys` with `bundled` + `static`** (explicitly vendors Opus sources, newer than `audiopus_sys`'s Opus 1.3 binding) as the primary choice; if using `audiopus_sys`, force static + no-pkg-config (`OPUS_STATIC`/`LIBOPUS_STATIC`, `OPUS_NO_PKG`/`LIBOPUS_NO_PKG`) in build.rs/CI so a developer's Homebrew libopus is never accidentally linked. Ogg muxing uses a pure-Rust crate (e.g. `ogg`'s `PacketWriter`). **Verify (not optionally) the final binary has no external libopus dynamic link via `otool -L`.**

   Alternative considered: pure-Rust `opus-rs`. Rejected — immature (v0.x), too risky for the recognition hot path.

3. **Selection + fallback (a behavior change).**
   Prefer Opus only when the configured endpoint has an **explicit `opus_upload_supported` capability flag** (OpenAI default = true; unknown/custom endpoints default to **WAV**, which is already implemented and tested for both batch and SSE multipart). Do **not** infer Opus support from `batch_supported`/`sse_supported` (they prove endpoint shape, not accepted codecs) and do **not** use a runtime probe (latency, quota, false confidence from a synthetic clip). `upload_encoder` currently **hard-fails** on unsupported variants — this change replaces that hard-fail for the Opus path with the automatic preference + a **per-upload WAV fallback** on any Opus init/encode error. Record the selected codec + encoded size in diagnostics. This extends the existing "encoder unsupported → WAV fallback + diagnostics" rule.

4. **Pipeline placement.**
   Encoding stays inside the upload-encoder boundary; capture, session lifecycle, post-processing, insertion, and the realtime path are untouched. Existing pre-upload level normalization runs before Opus encoding.

## Risks / Trade-offs

- **Build toolchain**: vendored libopus needs a C compiler (and possibly CMake) at build time — a build-machine requirement only; confirm CI/build has it. End users unaffected.
- **Static linking**: must confirm libopus is statically linked (no runtime dylib dependency); add a check.
- **Provider format support**: custom endpoints may not accept Opus → gate on capability and fall back to WAV; never hard-fail because of codec choice.
- **Accuracy at low bitrate**: default 32 kbps VBR for multilingual headroom; keep the bitrate a named constant so a follow-up can lower toward 24 kbps if WER on zh/ja shows no regression.
- **Ogg/Opus correctness**: the muxer is not Opus-aware, so wrong pre-skip or 48 kHz granulepos math = wrong duration / clipped audio / decode rejection. Mitigation: unit tests decode the generated file with a real Opus decoder and assert duration + sample count (not just file existence).
- **Encode CPU/latency**: Opus encode is far cheaper than the upload time it saves; net win on slow links, neutral on fast links for short clips.

## Migration Plan

1. Add deps (vendored/static libopus + pure-Rust ogg); confirm static link.
2. Implement `OggOpusUploadEncoder` behind `UploadEncoder`; unit-test that it produces a valid Ogg/Opus file decodable back to ~the input.
3. Wire selection (Opus-preferred + WAV fallback) + diagnostics.
4. Validate: `cargo test --workspace`, `cargo clippy`, `pnpm --dir ui build`, `openspec validate --all --strict`; manual: compare encoded size vs WAV, confirm transcription accuracy unchanged, confirm `otool -L` shows no external libopus.

Rollback: select the WAV encoder (drop Opus preference); the encoder is isolated behind the trait.

## Resolved (Codex review)

- **Bitrate:** start at 32 kbps VBR (not 24) for zh/ja headroom; revisit downward only after WER tests.
- **Container:** Ogg (simpler correct muxing than WebM); add an `OggOpus` core enum variant.
- **Encoder choice:** stay automatic + capability-gated (`opus_upload_supported`) for v1; no user setting, no runtime probe.
- **Vendoring:** prefer `libopus_sys` (`bundled`+`static`); force static/no-pkg-config; `otool -L` verification is required.
- **Validation:** unit tests must decode with a real Opus decoder and check duration/sample count.

## Open Questions

- Confirm the chosen sys crate actually statically links on the CI/build image (CMake present), with `otool -L` clean — verify empirically during task 1.
