## 1. Dependencies (no end-user install)

- [x] 1.1 Add a vendored, statically-linked libopus binding to `crates/nyvox-engine-openai/Cargo.toml` — prefer `libopus_sys` with `bundled`+`static`; if `audiopus_sys`, force static + no-pkg-config (`OPUS_STATIC`/`LIBOPUS_STATIC`, `OPUS_NO_PKG`/`LIBOPUS_NO_PKG`) in build.rs/CI so a developer's Homebrew libopus is never linked. Add a pure-Rust Ogg muxer (e.g. `ogg`).
- [x] 1.2 Verify the built binary has no external libopus dynamic link (`otool -L` clean); document the build-machine-only toolchain requirement (C compiler + CMake).

## 2. Core enum + capability (nyvox-core)

- [x] 2.1 Add an `OggOpus` variant to the upload-format enum in `nyvox-core` (alongside the existing `WavPcm16`/`WebmOpus`/...).
- [x] 2.2 Add an explicit `opus_upload_supported` capability field to the model catalog/profile (default false; true for the OpenAI default endpoint). Do NOT infer it from `batch_supported`/`sse_supported`.

## 3. Ogg/Opus encoder

- [x] 3.1 Implement `OggOpusUploadEncoder` behind the existing `UploadEncoder` trait: encode 16 kHz mono i16 with libopus (`OPUS_APPLICATION_VOIP`, VBR **32 kbps** named constant, 20 ms frames). The `ogg` crate is container-only — own all codec headers/timing: write `OpusHead` (channels 1, original input rate 16000, **pre-skip = libopus encoder lookahead converted from the 16 kHz input rate to the 48 kHz Opus timeline, ×3**) and `OpusTags`, and set **granule positions on the 48 kHz Opus timeline** (final granulepos controls end-trim/sample count).
- [x] 3.2 Produce the multipart payload (`.ogg`, `audio/ogg`) with content type, filename, duration, encoded size, codec/container metadata; keep pre-upload level normalization before encoding.
- [x] 3.3 Unit test: decode the generated file with a **real Opus decoder** and assert duration + decoded sample count (not just file existence); a known input round-trips at the right rate/channels.

## 4. Selection, fallback, diagnostics

- [x] 4.1 Prefer Opus on batch/SSE only when `opus_upload_supported` is true; otherwise use WAV (default for unknown/custom endpoints). No runtime probe.
- [x] 4.2 Replace the current hard-fail-on-unsupported behavior for the Opus path with a per-upload WAV fallback on any Opus init/encode error; never hard-fail a session because of codec choice; keep realtime PCM16.
- [x] 4.3 Record the selected codec + encoded size in diagnostics (`selected_upload_encoder`).

## 5. Validation

- [x] 5.1 `cargo test --workspace`, `cargo clippy --workspace`, `pnpm --dir ui build`, `openspec validate --all --strict`.
- [ ] 5.2 Manual: compare Opus vs WAV upload size for a sample take (covered by a unit test asserting >4× smaller); confirm `otool -L` shows no external libopus (done). Live transcription-accuracy check still pending a real API key / network.
