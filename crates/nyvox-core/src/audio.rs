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

/// Tuning seam for [`CaptureAudioCleaner`].
///
/// Every threshold, margin, rate, and ceiling lives here so the cleanup behaviour
/// is configurable in one place (a future "cleanup strength" setting can build on
/// it). All levels are expressed against the i16 full-scale of 32768, so an RMS of
/// `x` is `20 * log10(x / 32768)` dBFS. Defaults follow the change design:
/// adaptive floor, balanced hysteresis gate with hangover, and capped/limited AGC.
#[derive(Clone, Copy, Debug)]
pub struct CaptureCleanupTuning {
    /// Floor estimate falls quickly toward a new (quieter) background per frame.
    pub floor_adapt_down: f64,
    /// Floor estimate rises slowly so sustained speech is never learned as floor.
    pub floor_adapt_up: f64,
    /// Absolute minimum open threshold (RMS); a dead-silent room cannot drop the
    /// floor low enough for faint room tone to re-open the gate. ~-50 dBFS.
    pub min_open_rms: f64,
    /// Linear multiplier applied to the floor for the gate-open threshold (+9 dB).
    pub open_margin: f64,
    /// Linear multiplier applied to the floor for the gate-close threshold (+4 dB,
    /// below open → hysteresis).
    pub close_margin: f64,
    /// How long the gate stays open after the signal drops below close, so brief
    /// word gaps and trailing speech are not eaten.
    pub hangover: Duration,
    /// Soft gain applied while the gate is closed (no hard mute).
    pub closed_gain: f64,
    /// AGC target RMS (~-22 dBFS).
    pub agc_target_rms: f64,
    /// AGC ceiling on the boost factor (~+15 dB).
    pub agc_max_gain: f64,
    /// AGC smoothing toward a higher gain (per frame). Larger reacts faster.
    pub agc_attack: f64,
    /// AGC smoothing toward a lower gain (per frame).
    pub agc_release: f64,
    /// Limiter peak ceiling (~-1 dBFS); output peaks are scaled to never exceed it.
    pub limiter_ceiling: f64,
}

impl CaptureCleanupTuning {
    /// Default tuning matching the change design (see `design.md`).
    pub const DEFAULT: Self = Self {
        floor_adapt_down: 0.20,
        floor_adapt_up: 0.01,
        min_open_rms: 104.0,     // ~-50 dBFS at i16 full-scale 32768
        open_margin: 2.818_383,  // +9 dB
        close_margin: 1.584_893, // +4 dB
        hangover: Duration::from_millis(250),
        closed_gain: 0.18,
        agc_target_rms: 2602.0,  // ~-22 dBFS
        agc_max_gain: 5.623_413, // +15 dB
        agc_attack: 0.30,
        agc_release: 0.10,
        limiter_ceiling: 29204.0, // ~-1 dBFS
    };
}

impl Default for CaptureCleanupTuning {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Gate state after a frame, used by the realtime path to decide whether the
/// cleaned audio should still be streamed to the provider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateState {
    /// The gate is open (speech) or within the hangover hold; stream the frame.
    Open,
    /// The gate has been closed past the hangover (sustained non-speech); the
    /// realtime path may stop appending these frames.
    Closed,
}

/// Stateful, always-on capture cleanup shared by both capture paths.
///
/// One instance per session per processing thread (never on the cpal callback).
/// Each frame is processed in O(n) time-domain: per-frame DC removal, an adaptive
/// noise floor that the gate references, a balanced hysteresis gate with a
/// hangover hold and a soft (not hard-muted) closed gain, and a capped + limited
/// AGC that boosts quiet speech only while the gate is open. Tuning lives in
/// [`CaptureCleanupTuning`]; gating cadence is derived from the frame's sample
/// rate so the hangover is a wall-clock duration regardless of frame size.
#[derive(Clone, Debug)]
pub struct CaptureAudioCleaner {
    tuning: CaptureCleanupTuning,
    sample_rate_hz: u32,
    /// Hangover hold length in samples, derived from the sample rate so it is a
    /// wall-clock duration regardless of the (variable) cpal callback frame size.
    hangover_samples: u64,
    /// Adaptive background-level estimate (RMS); seeded on the first frame.
    floor_rms: Option<f64>,
    gate_open: bool,
    /// Samples remaining in the hangover hold once the signal drops below close.
    hangover_remaining: u64,
    /// Smoothed AGC gain carried across frames to avoid pumping.
    agc_gain: f64,
}

impl CaptureAudioCleaner {
    /// Construct a cleaner for a path's canonical sample rate (16 kHz buffered,
    /// 24 kHz realtime). The sample rate only sets the hangover frame count.
    pub fn new(sample_rate_hz: u32) -> Self {
        Self::with_tuning(sample_rate_hz, CaptureCleanupTuning::DEFAULT)
    }

    pub fn with_tuning(sample_rate_hz: u32, tuning: CaptureCleanupTuning) -> Self {
        let sample_rate_hz = sample_rate_hz.max(1);
        let hangover_samples =
            (tuning.hangover.as_secs_f64() * sample_rate_hz as f64).round() as u64;
        Self {
            tuning,
            sample_rate_hz,
            hangover_samples,
            floor_rms: None,
            gate_open: false,
            hangover_remaining: 0,
            agc_gain: 1.0,
        }
    }

    /// Clean one frame in place and report whether it should still be streamed.
    ///
    /// An empty frame is a no-op reported as [`GateState::Closed`].
    pub fn process_frame(&mut self, samples: &mut [i16]) -> GateState {
        if samples.is_empty() {
            return if self.gate_open {
                GateState::Open
            } else {
                GateState::Closed
            };
        }

        remove_dc_offset(samples);

        let frame_len = samples.len() as u64;
        let rms = frame_rms(samples);
        let floor = *self
            .floor_rms
            .get_or_insert(rms.max(self.tuning.min_open_rms));
        let open_threshold = (floor * self.tuning.open_margin).max(self.tuning.min_open_rms);
        let close_threshold = floor * self.tuning.close_margin;

        // Update the gate with hysteresis + hangover. The floor only adapts while
        // the gate is closed so sustained speech is never learned as background.
        // The hangover is counted in samples so it is a wall-clock hold no matter
        // how large each frame is.
        if self.gate_open {
            if rms >= close_threshold {
                self.hangover_remaining = self.hangover_samples;
            } else if self.hangover_remaining > 0 {
                self.hangover_remaining = self.hangover_remaining.saturating_sub(frame_len);
                if self.hangover_remaining == 0 {
                    self.gate_open = false;
                }
            } else {
                self.gate_open = false;
            }
        } else if rms >= open_threshold {
            self.gate_open = true;
            self.hangover_remaining = self.hangover_samples;
        }

        if !self.gate_open {
            self.adapt_floor(rms);
        }

        if self.gate_open {
            // AGC + limiter only while gated open so pure noise is never boosted.
            self.apply_agc(samples, rms);
            GateState::Open
        } else {
            // Soft attenuation toward the floor (no hard mute) and reset AGC so a
            // reopen starts from unity rather than a stale boost.
            self.agc_gain = 1.0;
            apply_gain(samples, self.tuning.closed_gain);
            GateState::Closed
        }
    }

    /// Whether the gate is currently open or within its hangover hold.
    pub fn is_gate_open(&self) -> bool {
        self.gate_open
    }

    /// The path's sample rate; the hangover hold is measured against it.
    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    fn adapt_floor(&mut self, rms: f64) {
        let current = self.floor_rms.unwrap_or(rms);
        let rate = if rms < current {
            self.tuning.floor_adapt_down // fast toward a new quiet floor
        } else {
            self.tuning.floor_adapt_up // slow upward so noise, not speech, is learned
        };
        let updated = current + (rms - current) * rate;
        self.floor_rms = Some(updated.max(0.0));
    }

    fn apply_agc(&mut self, samples: &mut [i16], rms: f64) {
        let desired = if rms > 0.0 {
            (self.tuning.agc_target_rms / rms).clamp(1.0, self.tuning.agc_max_gain)
        } else {
            1.0
        };
        // Attack when boosting up, release when easing down, to avoid pumping.
        let rate = if desired > self.agc_gain {
            self.tuning.agc_attack
        } else {
            self.tuning.agc_release
        };
        self.agc_gain += (desired - self.agc_gain) * rate;
        self.agc_gain = self.agc_gain.clamp(1.0, self.tuning.agc_max_gain);

        apply_gain(samples, self.agc_gain);
        apply_limiter(samples, self.tuning.limiter_ceiling);
    }
}

fn frame_rms(samples: &[i16]) -> f64 {
    (samples
        .iter()
        .map(|sample| {
            let value = *sample as f64;
            value * value
        })
        .sum::<f64>()
        / samples.len() as f64)
        .sqrt()
}

fn apply_gain(samples: &mut [i16], gain: f64) {
    if (gain - 1.0).abs() < f64::EPSILON {
        return;
    }
    for sample in samples {
        *sample = (*sample as f64 * gain)
            .round()
            .clamp(i16::MIN as f64, i16::MAX as f64) as i16;
    }
}

/// Scale the frame down (only) so no peak exceeds the limiter ceiling, preventing
/// AGC-boosted peaks from clipping the i16 range.
fn apply_limiter(samples: &mut [i16], ceiling: f64) {
    let peak = samples
        .iter()
        .map(|sample| (*sample as f64).abs())
        .fold(0.0_f64, f64::max);
    if peak <= ceiling || peak == 0.0 {
        return;
    }
    let scale = ceiling / peak;
    for sample in samples {
        *sample = (*sample as f64 * scale)
            .round()
            .clamp(i16::MIN as f64, i16::MAX as f64) as i16;
    }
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

    /// Build a square-wave frame of the given peak amplitude (constant |rms| =
    /// amplitude), a convenient deterministic stand-in for a steady tone level.
    fn tone_frame(amplitude: i16, len: usize) -> Vec<i16> {
        (0..len)
            .map(|i| if i % 2 == 0 { amplitude } else { -amplitude })
            .collect()
    }

    fn rms_i16(samples: &[i16]) -> f64 {
        super::frame_rms(samples)
    }

    #[test]
    fn cleaner_removes_dc_offset() {
        let mut cleaner = CaptureAudioCleaner::new(16_000);
        // Loud, so the gate opens and AGC (gain >= 1) does not re-introduce a bias.
        let mut samples = vec![5_000, 5_100, 4_900, 5_000];

        cleaner.process_frame(&mut samples);

        let mean = samples.iter().map(|sample| *sample as i32).sum::<i32>() / samples.len() as i32;
        // DC removal centers the frame; AGC scales symmetrically so it stays ~0.
        assert!(mean.abs() <= 1, "expected near-zero mean, got {mean}");
    }

    #[test]
    fn cleaner_floor_adapts_down_to_a_quieter_room() {
        let mut cleaner = CaptureAudioCleaner::new(16_000);
        // Seed a high floor with quiet (gate-closed) noise, then drop the level.
        let mut loud_noise = tone_frame(900, 480);
        cleaner.process_frame(&mut loud_noise);
        let initial_floor = cleaner.floor_rms.unwrap();

        for _ in 0..50 {
            let mut quiet = tone_frame(120, 480);
            cleaner.process_frame(&mut quiet);
        }
        let adapted_floor = cleaner.floor_rms.unwrap();

        assert!(
            adapted_floor < initial_floor,
            "floor should fall toward the new quiet room: {adapted_floor} < {initial_floor}"
        );
        // Fast-down adaptation reaches near the new level quickly.
        assert!(
            adapted_floor < 200.0,
            "floor did not track down: {adapted_floor}"
        );
    }

    #[test]
    fn cleaner_keeps_speech_open_through_short_pause() {
        let mut cleaner = CaptureAudioCleaner::new(16_000);
        // Establish a low floor with quiet noise so the gate can open on speech.
        for _ in 0..30 {
            let mut quiet = tone_frame(60, 480);
            cleaner.process_frame(&mut quiet);
        }
        // Speech opens the gate.
        let mut speech = tone_frame(6_000, 480);
        assert_eq!(cleaner.process_frame(&mut speech), GateState::Open);

        // A brief pause (a couple of near-silent frames, well under the 250 ms
        // hangover) must NOT close the gate or attenuate the audio to the floor.
        for _ in 0..2 {
            let mut pause = tone_frame(60, 480);
            assert_eq!(
                cleaner.process_frame(&mut pause),
                GateState::Open,
                "short pause should stay open via hangover"
            );
            assert!(
                pause
                    .iter()
                    .any(|s| s.abs() > (60.0 * cleaner.tuning.closed_gain) as i16),
                "hangover should not apply the closed (soft-mute) gain"
            );
        }

        // Sustained silence past the hangover eventually closes the gate.
        let mut closed_at_some_point = false;
        for _ in 0..30 {
            let mut silence = tone_frame(40, 480);
            if cleaner.process_frame(&mut silence) == GateState::Closed {
                closed_at_some_point = true;
                break;
            }
        }
        assert!(
            closed_at_some_point,
            "sustained silence should close the gate"
        );
    }

    #[test]
    fn cleaner_boosts_quiet_speech_but_caps_and_never_clips() {
        let mut cleaner = CaptureAudioCleaner::new(16_000);
        for _ in 0..30 {
            let mut quiet = tone_frame(60, 480);
            cleaner.process_frame(&mut quiet);
        }

        // Quiet speech, above the open threshold but well below the AGC target.
        let target_rms = cleaner.tuning.agc_target_rms;
        let mut louder = 0.0;
        let mut last_peak = 0;
        for _ in 0..40 {
            let mut quiet_speech = tone_frame(800, 480);
            let before = rms_i16(&quiet_speech);
            assert_eq!(cleaner.process_frame(&mut quiet_speech), GateState::Open);
            let after = rms_i16(&quiet_speech);
            assert!(after >= before, "AGC should not reduce quiet speech");
            louder = after;
            last_peak = quiet_speech.iter().map(|s| s.abs()).max().unwrap_or(0);
        }
        assert!(louder > 800.0, "quiet speech should be boosted: {louder}");
        // Boost is capped near the target, never runaway, and never clips.
        assert!(
            louder <= target_rms * 1.2,
            "AGC overshot the target: {louder}"
        );
        assert!(
            last_peak < i16::MAX,
            "limiter should keep peaks below full-scale"
        );

        // Loud speech already at/above target is not amplified further and never
        // clips, even fed a near-full-scale frame.
        let mut loud = tone_frame(30_000, 480);
        cleaner.process_frame(&mut loud);
        let loud_peak = loud.iter().map(|s| s.abs()).max().unwrap_or(0);
        assert!(
            loud_peak <= cleaner.tuning.limiter_ceiling as i16 + 1,
            "limiter ceiling held"
        );
    }

    #[test]
    fn cleaner_does_not_amplify_noise_only() {
        let mut cleaner = CaptureAudioCleaner::new(16_000);
        // Pure low-level floor noise: the gate stays closed and AGC never runs, so
        // the output is attenuated (soft gain), never boosted.
        let mut last_state = GateState::Open;
        for _ in 0..40 {
            let mut noise = tone_frame(70, 480);
            let before = rms_i16(&noise);
            last_state = cleaner.process_frame(&mut noise);
            let after = rms_i16(&noise);
            assert!(
                after <= before,
                "noise-only must never be amplified: {after} > {before}"
            );
        }
        assert_eq!(
            last_state,
            GateState::Closed,
            "noise-only should leave the gate closed"
        );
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
