use std::collections::VecDeque;
use std::time::Duration;

use crate::session::CaptureLimits;
use crate::types::{AudioSegment, SegmentId, StableErrorCode};

#[derive(Clone, Debug)]
pub struct BoundedAudioBuffer {
    limits: CaptureLimits,
    samples: VecDeque<i16>,
    total_samples_seen: u64,
}

impl BoundedAudioBuffer {
    pub fn new(limits: CaptureLimits) -> Self {
        Self {
            limits,
            samples: VecDeque::new(),
            total_samples_seen: 0,
        }
    }

    pub fn push_samples(&mut self, samples: &[i16]) {
        self.samples.extend(samples.iter().copied());
        self.total_samples_seen += samples.len() as u64;
        self.truncate_to_capacity();
    }

    pub fn clear(&mut self) {
        self.samples.clear();
        self.total_samples_seen = 0;
    }

    pub fn buffered_duration(&self) -> Duration {
        samples_to_duration(self.samples.len() as u64)
    }

    pub fn total_recorded_duration(&self) -> Duration {
        samples_to_duration(self.total_samples_seen)
    }

    pub fn is_below_min_recording(&self) -> bool {
        self.total_recorded_duration() < self.limits.min_recording
    }

    pub fn has_reached_max_recording(&self) -> bool {
        self.total_recorded_duration() >= self.limits.max_recording
    }

    pub fn segment_with_context(
        &self,
        id: SegmentId,
        speech_start: Duration,
        speech_end: Duration,
    ) -> AudioSegment {
        let start = speech_start.saturating_sub(self.limits.pre_roll);
        let end = speech_end + self.limits.post_roll;

        let buffer_start_sample = self.total_samples_seen - self.samples.len() as u64;
        let desired_start = duration_to_samples(start);
        let desired_end = duration_to_samples(end).min(self.total_samples_seen);
        let start_index = desired_start.max(buffer_start_sample);
        let end_index = desired_end.max(start_index).min(self.total_samples_seen);

        let local_start = (start_index - buffer_start_sample) as usize;
        let local_end = (end_index - buffer_start_sample) as usize;
        let pcm_i16 = self
            .samples
            .iter()
            .skip(local_start)
            .take(local_end.saturating_sub(local_start))
            .copied()
            .collect::<Vec<_>>();

        AudioSegment::new(id, pcm_i16, samples_to_duration(end_index - start_index))
    }

    fn truncate_to_capacity(&mut self) {
        let capacity = duration_to_samples(
            self.limits.max_recording + self.limits.pre_roll + self.limits.post_roll,
        ) as usize;

        while self.samples.len() > capacity {
            self.samples.pop_front();
        }
    }
}

impl Default for BoundedAudioBuffer {
    fn default() -> Self {
        Self::new(CaptureLimits::default())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CapturedAudioFormat {
    pub sample_rate_hz: u32,
    pub channels: u16,
}

pub fn normalize_to_canonical_audio(
    id: SegmentId,
    interleaved_i16: &[i16],
    format: CapturedAudioFormat,
) -> Result<AudioSegment, StableErrorCode> {
    if format.sample_rate_hz == 0 || format.channels == 0 {
        return Err(StableErrorCode::UnsupportedAudioFormat);
    }

    let mono = downmix_to_mono(interleaved_i16, format.channels)?;
    let resampled = resample_linear_i16(
        &mono,
        format.sample_rate_hz,
        AudioSegment::CANONICAL_SAMPLE_RATE_HZ,
    );

    Ok(AudioSegment::new(
        id,
        resampled.clone(),
        samples_to_duration(resampled.len() as u64),
    ))
}

/// Lightweight always-on capture cleanup.
///
/// This is intentionally conservative: it removes per-frame DC offset and
/// attenuates very quiet frames instead of trying to do aggressive spectral
/// subtraction. The goal is to reduce steady floor noise without damaging speech
/// enough to hurt transcription.
pub fn reduce_basic_noise_i16(samples: &mut [i16]) {
    if samples.is_empty() {
        return;
    }

    remove_dc_offset(samples);
    apply_soft_noise_gate(samples);
}

fn remove_dc_offset(samples: &mut [i16]) {
    let mean = samples.iter().map(|sample| *sample as i64).sum::<i64>() / samples.len() as i64;
    if mean == 0 {
        return;
    }
    for sample in samples {
        *sample = (*sample as i64 - mean).clamp(i16::MIN as i64, i16::MAX as i64) as i16;
    }
}

fn apply_soft_noise_gate(samples: &mut [i16]) {
    const GATE_OPEN_RMS: f64 = 360.0; // about -39 dBFS
    const GATE_FLOOR_RMS: f64 = 90.0; // about -51 dBFS
    const MIN_GAIN: f64 = 0.18;

    let rms = (samples
        .iter()
        .map(|sample| {
            let value = *sample as f64;
            value * value
        })
        .sum::<f64>()
        / samples.len() as f64)
        .sqrt();
    if rms >= GATE_OPEN_RMS {
        return;
    }

    let gain = if rms <= GATE_FLOOR_RMS {
        MIN_GAIN
    } else {
        let position = (rms - GATE_FLOOR_RMS) / (GATE_OPEN_RMS - GATE_FLOOR_RMS);
        MIN_GAIN + (1.0 - MIN_GAIN) * position
    };
    for sample in samples {
        *sample = (*sample as f64 * gain)
            .round()
            .clamp(i16::MIN as f64, i16::MAX as f64) as i16;
    }
}

#[derive(Clone, Debug)]
pub struct StreamingLinearResampler {
    source_format: CapturedAudioFormat,
    target_rate_hz: u32,
    target_channels: u16,
    source_position: f64,
    previous_sample: Option<i16>,
}

impl StreamingLinearResampler {
    pub fn new(
        source_format: CapturedAudioFormat,
        target_rate_hz: u32,
        target_channels: u16,
    ) -> Result<Self, StableErrorCode> {
        if source_format.sample_rate_hz == 0
            || source_format.channels == 0
            || target_rate_hz == 0
            || target_channels != 1
        {
            return Err(StableErrorCode::UnsupportedAudioFormat);
        }

        Ok(Self {
            source_format,
            target_rate_hz,
            target_channels,
            source_position: 0.0,
            previous_sample: None,
        })
    }

    pub fn target_format(&self) -> CapturedAudioFormat {
        CapturedAudioFormat {
            sample_rate_hz: self.target_rate_hz,
            channels: self.target_channels,
        }
    }

    pub fn process(&mut self, interleaved_i16: &[i16]) -> Result<Vec<i16>, StableErrorCode> {
        let mono = downmix_to_mono(interleaved_i16, self.source_format.channels)?;
        if mono.is_empty() {
            return Ok(Vec::new());
        }

        if self.source_format.sample_rate_hz == self.target_rate_hz {
            return Ok(mono);
        }

        let mut source =
            Vec::with_capacity(mono.len() + usize::from(self.previous_sample.is_some()));
        if let Some(sample) = self.previous_sample {
            source.push(sample);
        }
        source.extend_from_slice(&mono);

        let scale = self.source_format.sample_rate_hz as f64 / self.target_rate_hz as f64;
        let mut output = Vec::new();
        let max_position = (source.len() - 1) as f64;
        while self.source_position < max_position {
            let lower = self.source_position.floor() as usize;
            let upper = (lower + 1).min(source.len() - 1);
            let fraction = self.source_position - lower as f64;
            let lower_value = source[lower] as f64;
            let upper_value = source[upper] as f64;
            output.push(
                (lower_value + (upper_value - lower_value) * fraction)
                    .round()
                    .clamp(i16::MIN as f64, i16::MAX as f64) as i16,
            );
            self.source_position += scale;
        }

        let consumed_whole_samples = self.source_position.floor();
        self.source_position -= consumed_whole_samples;
        self.previous_sample = mono.last().copied();
        Ok(output)
    }
}

fn downmix_to_mono(interleaved_i16: &[i16], channels: u16) -> Result<Vec<i16>, StableErrorCode> {
    let channels = channels as usize;
    if channels == 0 || interleaved_i16.len() % channels != 0 {
        return Err(StableErrorCode::UnsupportedAudioFormat);
    }

    if channels == 1 {
        return Ok(interleaved_i16.to_vec());
    }

    Ok(interleaved_i16
        .chunks_exact(channels)
        .map(|frame| {
            let sum = frame.iter().map(|sample| *sample as i32).sum::<i32>();
            (sum / channels as i32).clamp(i16::MIN as i32, i16::MAX as i32) as i16
        })
        .collect())
}

fn resample_linear_i16(samples: &[i16], source_rate: u32, target_rate: u32) -> Vec<i16> {
    if samples.is_empty() || source_rate == target_rate {
        return samples.to_vec();
    }

    let output_len =
        ((samples.len() as f64 * target_rate as f64) / source_rate as f64).round() as usize;
    let output_len = output_len.max(1);
    let scale = source_rate as f64 / target_rate as f64;

    (0..output_len)
        .map(|index| {
            let source_position = index as f64 * scale;
            let lower = source_position.floor() as usize;
            let upper = (lower + 1).min(samples.len() - 1);
            let fraction = source_position - lower as f64;
            let lower_value = samples[lower] as f64;
            let upper_value = samples[upper] as f64;
            (lower_value + (upper_value - lower_value) * fraction)
                .round()
                .clamp(i16::MIN as f64, i16::MAX as f64) as i16
        })
        .collect()
}

pub fn samples_to_duration(samples: u64) -> Duration {
    Duration::from_secs_f64(samples as f64 / AudioSegment::CANONICAL_SAMPLE_RATE_HZ as f64)
}

pub fn duration_to_samples(duration: Duration) -> u64 {
    (duration.as_secs_f64() * AudioSegment::CANONICAL_SAMPLE_RATE_HZ as f64).round() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits() -> CaptureLimits {
        CaptureLimits {
            min_recording: Duration::from_millis(300),
            max_recording: Duration::from_secs(1),
            pre_roll: Duration::from_millis(200),
            post_roll: Duration::from_millis(300),
            final_capture_tail: crate::session::DEFAULT_FINAL_CAPTURE_TAIL,
            audio_level_cadence: Duration::from_millis(33),
        }
    }

    #[test]
    fn tracks_min_and_max_recording_duration() {
        let mut buffer = BoundedAudioBuffer::new(limits());

        buffer.push_samples(&vec![
            0;
            duration_to_samples(Duration::from_millis(299))
                as usize
        ]);
        assert!(buffer.is_below_min_recording());
        assert!(!buffer.has_reached_max_recording());

        buffer.push_samples(&vec![
            0;
            duration_to_samples(Duration::from_millis(701))
                as usize
        ]);
        assert!(!buffer.is_below_min_recording());
        assert!(buffer.has_reached_max_recording());
    }

    #[test]
    fn keeps_buffer_bounded_by_max_recording_plus_rolls() {
        let mut buffer = BoundedAudioBuffer::new(limits());
        let two_seconds = duration_to_samples(Duration::from_secs(2)) as usize;

        buffer.push_samples(&vec![0; two_seconds]);

        assert_eq!(buffer.buffered_duration(), Duration::from_millis(1500),);
    }

    #[test]
    fn normalizes_stereo_48khz_to_canonical_16khz_mono() {
        let input = (0..48_000).flat_map(|_| [100, 300]).collect::<Vec<_>>();

        let segment = normalize_to_canonical_audio(
            SegmentId(1),
            &input,
            CapturedAudioFormat {
                sample_rate_hz: 48_000,
                channels: 2,
            },
        )
        .unwrap();

        assert_eq!(
            segment.sample_rate_hz,
            AudioSegment::CANONICAL_SAMPLE_RATE_HZ
        );
        assert_eq!(segment.channels, AudioSegment::CANONICAL_CHANNELS);
        assert_eq!(segment.pcm_i16.len(), 16_000);
        assert!(segment.pcm_i16.iter().all(|sample| *sample == 200));
    }

    #[test]
    fn rejects_invalid_channel_layout() {
        let result = normalize_to_canonical_audio(
            SegmentId(1),
            &[1, 2, 3],
            CapturedAudioFormat {
                sample_rate_hz: 48_000,
                channels: 2,
            },
        );

        assert_eq!(result, Err(StableErrorCode::UnsupportedAudioFormat));
    }

    #[test]
    fn streaming_resampler_converts_directly_to_realtime_rate_across_chunks() {
        let mut resampler = StreamingLinearResampler::new(
            CapturedAudioFormat {
                sample_rate_hz: 48_000,
                channels: 2,
            },
            24_000,
            1,
        )
        .unwrap();
        let first = (0..2_400).flat_map(|_| [100, 300]).collect::<Vec<_>>();
        let second = (0..2_400).flat_map(|_| [100, 300]).collect::<Vec<_>>();

        let mut output = resampler.process(&first).unwrap();
        output.extend(resampler.process(&second).unwrap());

        assert_eq!(resampler.target_format().sample_rate_hz, 24_000);
        assert_eq!(resampler.target_format().channels, 1);
        assert!(output.len() >= 2_399);
        assert!(output.len() <= 2_401);
        assert!(output.iter().all(|sample| *sample == 200));
    }

    #[test]
    fn basic_noise_reduction_removes_dc_offset() {
        let mut samples = vec![1_000, 1_100, 900, 1_000];

        reduce_basic_noise_i16(&mut samples);

        let mean = samples.iter().map(|sample| *sample as i32).sum::<i32>() / samples.len() as i32;
        assert_eq!(mean, 0);
    }

    #[test]
    fn basic_noise_reduction_attenuates_quiet_floor_without_muting() {
        let mut samples = vec![80, -80, 80, -80];

        reduce_basic_noise_i16(&mut samples);

        assert!(samples.iter().all(|sample| sample.abs() > 0));
        assert!(samples.iter().all(|sample| sample.abs() < 80));
    }

    #[test]
    fn basic_noise_reduction_preserves_loud_speech_scale() {
        let mut samples = vec![2_000, -2_000, 2_000, -2_000];

        reduce_basic_noise_i16(&mut samples);

        assert_eq!(samples, vec![2_000, -2_000, 2_000, -2_000]);
    }

    #[test]
    fn segment_includes_pre_and_post_roll() {
        let mut buffer = BoundedAudioBuffer::new(limits());
        buffer.push_samples(&vec![
            1;
            duration_to_samples(Duration::from_secs(1)) as usize
        ]);

        let segment = buffer.segment_with_context(
            SegmentId(7),
            Duration::from_millis(400),
            Duration::from_millis(600),
        );

        assert_eq!(segment.id, SegmentId(7));
        assert_eq!(segment.duration, Duration::from_millis(700));
        assert_eq!(
            segment.pcm_i16.len(),
            duration_to_samples(Duration::from_millis(700)) as usize
        );
    }
}
