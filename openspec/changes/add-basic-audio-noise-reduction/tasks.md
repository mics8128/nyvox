## 1. Core Cleanup

- [x] 1.1 Add a platform-neutral PCM cleanup helper in `nyvox-core`.
- [x] 1.2 Remove DC offset before applying noise-floor attenuation.
- [x] 1.3 Add a soft noise gate that attenuates quiet floor noise without hard muting speech.

## 2. Capture Integration

- [x] 2.1 Apply cleanup to buffered/batch capture audio after normalization.
- [x] 2.2 Apply cleanup to realtime append audio after streaming resampling.
- [x] 2.3 Keep the cleanup path independent of provider settings and raw-audio persistence.

## 3. Verification

- [x] 3.1 Add unit tests for DC offset removal, quiet-floor attenuation, and speech-scale preservation.
- [x] 3.2 Run core audio noise-reduction tests.
- [x] 3.3 Run the workspace test suite.
