use std::time::Duration;

use crate::types::AudioSegment;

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
            threshold_dbfs: -40.0,
            min_speech_duration: Duration::from_millis(200),
        }
    }
}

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
        let is_speech = rms_dbfs >= self.config.threshold_dbfs
            && audio.duration >= self.config.min_speech_duration;

        VoiceActivity {
            is_speech,
            rms_dbfs,
            speech_duration: if is_speech {
                audio.duration
            } else {
                Duration::ZERO
            },
        }
    }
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
    fn short_audio_is_not_speech_even_when_loud() {
        let mut detector = EnergyVoiceActivityDetector::default();
        let audio = AudioSegment::new(SegmentId(1), vec![4_000; 1_600], Duration::from_millis(100));

        let activity = detector.detect(&audio);

        assert!(!activity.is_speech);
    }
}
