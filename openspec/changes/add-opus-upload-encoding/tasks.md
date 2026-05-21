## 1. Dependencies (no end-user install)

- [ ] 1.1 Add a libopus binding that vendors + statically links libopus (e.g. `audiopus`/`audiopus_sys`) and a pure-Rust Ogg muxer (e.g. `ogg`) to `crates/nyvox-engine-openai/Cargo.toml`.
- [ ] 1.2 Confirm the built binary statically links libopus (no external dylib, e.g. `otool -L`); confirm the build toolchain requirement (C compiler / CMake) is documented for the build machine only.

## 2. Ogg/Opus encoder

- [ ] 2.1 Implement `OggOpusUploadEncoder` behind the existing `UploadEncoder` trait: encode 16 kHz mono i16 with libopus (VOIP/speech, VBR ~24 kbps, 20 ms frames) and mux into a valid Ogg/Opus stream (OpusHead with channel count + 16000 input rate + encoder pre-skip, OpusTags). Keep the bitrate a named constant.
- [ ] 2.2 Produce the multipart payload (`.ogg`, `audio/ogg`) with content type, filename, duration, encoded size, codec/container metadata; keep pre-upload level normalization before encoding.
- [ ] 2.3 Unit test: encoded output is a valid Ogg/Opus file that decodes back to approximately the input (length/rate/channels), and a known-input round-trips.

## 3. Selection, fallback, diagnostics

- [ ] 3.1 Prefer Opus on batch/SSE when the endpoint is known/proven to accept it (catalog/profile capability); otherwise use WAV.
- [ ] 3.2 Fall back to WAV on any Opus init/encode error; never hard-fail a session because of codec choice; keep realtime PCM16.
- [ ] 3.3 Record the selected codec + encoded size in diagnostics (`selected_upload_encoder`).

## 4. Validation

- [ ] 4.1 `cargo test --workspace`, `cargo clippy --workspace`, `pnpm --dir ui build`, `openspec validate --all --strict`.
- [ ] 4.2 Manual: compare Opus vs WAV upload size for a sample take; confirm transcription accuracy is unchanged; confirm `otool -L` shows no external libopus.
