use std::time::Duration;

use crate::settings::VadBackend;
use crate::types::AudioSegment;
use webrtc_vad::{SampleRate, Vad, VadMode};

pub trait VoiceActivityDetector {
    fn detect(&mut self, audio: &AudioSegment) -> VoiceActivity;
    fn reset(&mut self) {}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VadBackendKind {
    EnergyThreshold,
    WebRtcReserved,
    SileroReserved,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VoiceActivity {
    pub is_speech: bool,
    pub rms_dbfs: f32,
    pub speech_duration: Duration,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EnergyVadConfig {
    pub threshold_dbfs: f32,
    pub min_speech_duration: Duration,
}

impl Default for EnergyVadConfig {
    fn default() -> Self {
        Self {
            threshold_dbfs: -45.0,
            min_speech_duration: Duration::from_millis(200),
        }
    }
}

/// ~30ms at the 16kHz mono canonical rate. The speech decision is made on the
/// loudest window of this size, not the whole-segment mean.
const VAD_WINDOW_SAMPLES: usize = 480;

#[derive(Clone, Debug, Default)]
pub struct EnergyVoiceActivityDetector {
    config: EnergyVadConfig,
}

impl EnergyVoiceActivityDetector {
    pub fn new(config: EnergyVadConfig) -> Self {
        Self { config }
    }
}

impl VoiceActivityDetector for EnergyVoiceActivityDetector {
    fn detect(&mut self, audio: &AudioSegment) -> VoiceActivity {
        let rms_dbfs = rms_dbfs(&audio.pcm_i16);
        // Require a sustained amount of *voiced* audio: sum the duration of windows
        // whose energy clears the threshold and compare that to min_speech_duration.
        // Counting voiced windows (not the whole-segment mean) ignores leading or
        // trailing silence and mid-utterance pauses, so quiet/sparse speech still
        // registers; requiring sustained voicing rejects a single short transient —
        // a click, bump, lip-smack, or breath — which would otherwise be sent to the
        // recognizer and echoed back as the prompt. (AGC can boost such a transient
        // above the threshold, so a single loud window is not enough on its own.)
        let voiced = voiced_duration(audio, VAD_WINDOW_SAMPLES, self.config.threshold_dbfs);
        let is_speech = voiced >= self.config.min_speech_duration;

        VoiceActivity {
            is_speech,
            rms_dbfs,
            speech_duration: if is_speech { voiced } else { Duration::ZERO },
        }
    }
}

/// Incremental "did the user actually speak" gate, fed RAW capture frames (before
/// any capture-time gain). It windows the stream at a fixed size across frame
/// boundaries, counts windows whose energy clears the threshold, and reports speech
/// once the voiced duration reaches `min_speech_duration`.
///
/// Why raw, not the cleaned/AGC'd audio: AGC boosts quiet audio while the gate is
/// open (e.g. room tone during the gate's hangover after a brief transient), which
/// can lift non-speech above the energy threshold and make a single click look like
/// speech. Deciding on the raw signal keeps "no voice → don't send" honest, so a
/// near-silent take is never sent to the recognizer (where it would echo the prompt).
#[derive(Clone, Debug)]
pub struct VoicedDurationGate {
    config: EnergyVadConfig,
    sample_rate_hz: u32,
    /// Leftover (< one window) samples carried to the next frame so windowing is
    /// continuous regardless of capture frame size.
    carry: Vec<i16>,
    voiced_windows: u64,
}

impl VoicedDurationGate {
    pub fn new(sample_rate_hz: u32) -> Self {
        Self::with_config(sample_rate_hz, EnergyVadConfig::default())
    }

    pub fn with_config(sample_rate_hz: u32, config: EnergyVadConfig) -> Self {
        Self {
            config,
            sample_rate_hz: sample_rate_hz.max(1),
            carry: Vec::with_capacity(VAD_WINDOW_SAMPLES * 2),
            voiced_windows: 0,
        }
    }

    /// Clear accumulated state for a new capture session.
    pub fn reset(&mut self) {
        self.carry.clear();
        self.voiced_windows = 0;
    }

    /// Feed one raw frame (pre-clean). Complete windows are evaluated immediately;
    /// the sub-window remainder is carried to the next frame.
    pub fn push_frame(&mut self, samples: &[i16]) {
        if samples.is_empty() {
            return;
        }
        self.carry.extend_from_slice(samples);
        let window = VAD_WINDOW_SAMPLES;
        let mut consumed = 0;
        while consumed + window <= self.carry.len() {
            if rms_dbfs(&self.carry[consumed..consumed + window]) >= self.config.threshold_dbfs {
                self.voiced_windows += 1;
            }
            consumed += window;
        }
        self.carry.drain(0..consumed);
    }

    /// Total voiced duration accumulated so far.
    pub fn voiced_duration(&self) -> Duration {
        Duration::from_secs_f64(
            (self.voiced_windows * VAD_WINDOW_SAMPLES as u64) as f64 / self.sample_rate_hz as f64,
        )
    }

    /// True once enough voiced audio has been seen to count as real speech.
    pub fn is_speech(&self) -> bool {
        self.voiced_duration() >= self.config.min_speech_duration
    }
}

pub enum SpeechActivityGate {
    Energy(VoicedDurationGate),
    WebRtc(WebRtcVoicedDurationGate),
}

impl SpeechActivityGate {
    pub fn new(sample_rate_hz: u32, backend: VadBackend) -> Self {
        match backend {
            VadBackend::Energy => Self::Energy(VoicedDurationGate::new(sample_rate_hz)),
            VadBackend::WebRtcRelaxed | VadBackend::WebRtcNormal | VadBackend::WebRtcAggressive => {
                Self::WebRtc(WebRtcVoicedDurationGate::new(sample_rate_hz, backend))
            }
        }
    }

    pub fn push_frame(&mut self, samples: &[i16]) {
        match self {
            Self::Energy(gate) => gate.push_frame(samples),
            Self::WebRtc(gate) => gate.push_frame(samples),
        }
    }

    pub fn is_speech(&self) -> bool {
        match self {
            Self::Energy(gate) => gate.is_speech(),
            Self::WebRtc(gate) => gate.is_speech(),
        }
    }

    pub fn backend(&self) -> VadBackend {
        match self {
            Self::Energy(_) => VadBackend::Energy,
            Self::WebRtc(gate) => gate.backend(),
        }
    }
}

pub struct WebRtcVoicedDurationGate {
    backend: VadBackend,
    vad: Vad,
    sample_rate_hz: u32,
    carry: Vec<i16>,
    voiced_frames: u64,
    min_speech_duration: Duration,
    frame_samples: usize,
}

impl WebRtcVoicedDurationGate {
    pub fn new(sample_rate_hz: u32, backend: VadBackend) -> Self {
        let sample_rate_hz = match sample_rate_hz {
            8_000 | 16_000 | 32_000 | 48_000 => sample_rate_hz,
            _ => 16_000,
        };
        let mode = match backend {
            VadBackend::WebRtcRelaxed => VadMode::Quality,
            VadBackend::WebRtcNormal => VadMode::LowBitrate,
            VadBackend::WebRtcAggressive => VadMode::Aggressive,
            VadBackend::Energy => VadMode::Quality,
        };
        let rate = match sample_rate_hz {
            8_000 => SampleRate::Rate8kHz,
            16_000 => SampleRate::Rate16kHz,
            32_000 => SampleRate::Rate32kHz,
            48_000 => SampleRate::Rate48kHz,
            _ => SampleRate::Rate16kHz,
        };
        Self {
            backend,
            vad: Vad::new_with_rate_and_mode(rate, mode),
            sample_rate_hz,
            carry: Vec::with_capacity(VAD_WINDOW_SAMPLES * 2),
            voiced_frames: 0,
            min_speech_duration: EnergyVadConfig::default().min_speech_duration,
            frame_samples: ((sample_rate_hz as f64) * 0.03).round() as usize,
        }
    }

    pub fn backend(&self) -> VadBackend {
        self.backend
    }

    pub fn push_frame(&mut self, samples: &[i16]) {
        if samples.is_empty() {
            return;
        }
        self.carry.extend_from_slice(samples);
        let mut consumed = 0;
        while consumed + self.frame_samples <= self.carry.len() {
            let frame = &self.carry[consumed..consumed + self.frame_samples];
            if self.vad.is_voice_segment(frame).unwrap_or(false) {
                self.voiced_frames += 1;
            }
            consumed += self.frame_samples;
        }
        self.carry.drain(0..consumed);
    }

    pub fn voiced_duration(&self) -> Duration {
        Duration::from_secs_f64(
            (self.voiced_frames * self.frame_samples as u64) as f64 / self.sample_rate_hz as f64,
        )
    }

    pub fn is_speech(&self) -> bool {
        self.voiced_duration() >= self.min_speech_duration
    }
}

/// Total duration of "voiced" windows — those whose RMS is at or above
/// `threshold_dbfs`. Windows are `window` samples wide; the segment's own duration
/// maps samples → time so the result is correct regardless of sample rate.
fn voiced_duration(audio: &AudioSegment, window: usize, threshold_dbfs: f32) -> Duration {
    let total = audio.pcm_i16.len();
    if total == 0 {
        return Duration::ZERO;
    }
    let window = window.clamp(1, total);
    let voiced_samples: usize = audio
        .pcm_i16
        .chunks(window)
        .filter(|chunk| rms_dbfs(chunk) >= threshold_dbfs)
        .map(|chunk| chunk.len())
        .sum();
    audio.duration.mul_f64(voiced_samples as f64 / total as f64)
}

pub fn rms_dbfs(samples: &[i16]) -> f32 {
    if samples.is_empty() {
        return f32::NEG_INFINITY;
    }

    let mean_square = samples
        .iter()
        .map(|sample| {
            let normalized = *sample as f64 / i16::MAX as f64;
            normalized * normalized
        })
        .sum::<f64>()
        / samples.len() as f64;

    if mean_square <= f64::EPSILON {
        f32::NEG_INFINITY
    } else {
        (20.0 * mean_square.sqrt().log10()) as f32
    }
}

#[cfg(test)]
mod tests {
    use crate::types::SegmentId;

    use super::*;

    #[test]
    fn silence_is_not_speech() {
        let mut detector = EnergyVoiceActivityDetector::default();
        let audio = AudioSegment::new(SegmentId(1), vec![0; 3_200], Duration::from_millis(200));

        let activity = detector.detect(&audio);

        assert!(!activity.is_speech);
        assert_eq!(activity.rms_dbfs, f32::NEG_INFINITY);
    }

    #[test]
    fn loud_enough_audio_above_min_duration_is_speech() {
        let mut detector = EnergyVoiceActivityDetector::default();
        let audio = AudioSegment::new(SegmentId(1), vec![4_000; 3_200], Duration::from_millis(200));

        let activity = detector.detect(&audio);

        assert!(activity.is_speech);
        assert!(activity.rms_dbfs > -40.0);
        assert_eq!(activity.speech_duration, Duration::from_millis(200));
    }

    #[test]
    fn sparse_voiced_speech_surrounded_by_silence_is_detected() {
        // ~240 ms of voiced windows inside 1 s of otherwise-silent audio: the
        // whole-segment mean is diluted by silence, but the voiced duration clears
        // min_speech_duration, so it must register as speech (sparse/quiet speech is
        // not dropped just because of surrounding silence).
        let mut detector = EnergyVoiceActivityDetector::default();
        let mut pcm = vec![0i16; 16_000];
        for sample in pcm.iter_mut().take(VAD_WINDOW_SAMPLES * 8) {
            *sample = 4_000;
        }
        let audio = AudioSegment::new(SegmentId(2), pcm, Duration::from_secs(1));

        let activity = detector.detect(&audio);

        assert!(activity.is_speech);
    }

    #[test]
    fn short_loud_transient_is_not_speech() {
        // A single brief loud blip (a click/bump/lip-smack) inside an otherwise
        // silent recording: it has a loud window but far too little voiced duration,
        // so it must NOT be treated as speech (and must not be sent to the
        // recognizer, where it would echo the prompt back).
        let mut detector = EnergyVoiceActivityDetector::default();
        let mut pcm = vec![0i16; 16_000];
        for sample in pcm.iter_mut().take(VAD_WINDOW_SAMPLES * 2) {
            *sample = 8_000;
        }
        let audio = AudioSegment::new(SegmentId(3), pcm, Duration::from_secs(1));

        let activity = detector.detect(&audio);

        assert!(!activity.is_speech);
    }

    #[test]
    fn short_audio_is_not_speech_even_when_loud() {
        let mut detector = EnergyVoiceActivityDetector::default();
        let audio = AudioSegment::new(SegmentId(1), vec![4_000; 1_600], Duration::from_millis(100));

        let activity = detector.detect(&audio);

        assert!(!activity.is_speech);
    }

    #[test]
    fn voiced_gate_rejects_a_short_transient_fed_in_chunks() {
        // A brief loud blip (a couple of windows) followed by lots of silence — fed
        // in irregular chunk sizes to exercise the carry-over windowing — must NOT
        // count as speech.
        let mut gate = VoicedDurationGate::new(16_000);
        gate.push_frame(&vec![9_000; VAD_WINDOW_SAMPLES * 2]); // ~60 ms loud
        for _ in 0..40 {
            gate.push_frame(&vec![0; 333]); // odd-sized silent chunks
        }
        assert!(!gate.is_speech());
        assert!(gate.voiced_duration() < Duration::from_millis(200));
    }

    #[test]
    fn voiced_gate_accepts_sustained_speech_across_frames() {
        // ~300 ms of sustained voiced audio, split across odd-sized frames, clears
        // the gate even though no single frame is a whole number of windows.
        let mut gate = VoicedDurationGate::new(16_000);
        let voiced = vec![5_000i16; 4_800]; // 300 ms at 16 kHz
        for chunk in voiced.chunks(257) {
            gate.push_frame(chunk);
        }
        assert!(gate.is_speech());
    }

    #[test]
    fn voiced_gate_reset_clears_accumulation() {
        let mut gate = VoicedDurationGate::new(16_000);
        gate.push_frame(&vec![5_000; 4_800]);
        assert!(gate.is_speech());
        gate.reset();
        assert!(!gate.is_speech());
        assert_eq!(gate.voiced_duration(), Duration::ZERO);
    }

    #[test]
    fn speech_gate_uses_selected_backend() {
        let energy = SpeechActivityGate::new(16_000, VadBackend::Energy);
        let webrtc = SpeechActivityGate::new(16_000, VadBackend::WebRtcNormal);

        assert_eq!(energy.backend(), VadBackend::Energy);
        assert_eq!(webrtc.backend(), VadBackend::WebRtcNormal);
    }

    #[test]
    fn webrtc_gate_rejects_silence() {
        let mut gate = WebRtcVoicedDurationGate::new(16_000, VadBackend::WebRtcNormal);
        gate.push_frame(&vec![0; 16_000]);

        assert!(!gate.is_speech());
        assert_eq!(gate.voiced_duration(), Duration::ZERO);
    }
}
