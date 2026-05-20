# cpal Capture — implementation notes

Date: 2026-05-20. Crate: `cpal` 0.17.3 (CoreAudio on macOS).

## What was wired
- `default_host().default_input_device()` → `default_input_config()` for native
  sample rate / channels / sample format.
- `build_input_stream::<T>` per sample format (I16/I32/I8/U16/F32); each callback
  converts samples to i16 via `i16::from_sample(s)` (dasp `Sample` trait) and sends
  `CaptureCommand::Frame { samples, format }` to the worker. Callback does no session
  work (real-time-thread safe).
- Worker: `normalize_to_canonical_audio` (downmix + resample → 16 kHz mono i16) →
  `BoundedAudioBuffer::push_samples`; throttled `rms_dbfs` → normalized level → HUD.
- Stream handle held on the worker thread (cpal `Stream` is `!Send`); dropped on stop/cancel.

## API specifics (0.17.3)
- `SampleRate = u32` (type alias) — `supported.sample_rate()` returns u32 directly.
- Sample conversion method `from_sample` is on the `Sample` trait (`use cpal::Sample`).

## Must verify on real macOS (folded into task 7.4)
- [ ] First capture triggers the microphone TCC prompt (needs `NSMicrophoneUsageDescription`,
      added via `src-tauri/Info.plist`). In `tauri dev` the raw binary may not embed the
      plist — verify with `tauri build` if the prompt/string is wrong.
- [ ] Real device audio produces a moving HUD waveform (levels non-zero while speaking).
- [ ] Denying mic permission surfaces a failure (mapped to `PermissionMicrophoneMissing`).
- [ ] No input device → `DeviceUnavailable`, no stuck recording.

## Known mapping caveat
A `build_input_stream` failure on first capture is mapped to `PermissionMicrophoneMissing`
(the common first-run TCC-denied cause); a missing device maps to `DeviceUnavailable`.
cpal cannot always distinguish permission vs device — revisit if real testing shows
mis-categorisation.
