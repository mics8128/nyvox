use std::collections::VecDeque;
use std::time::Duration;

use crate::settings::ActivationMode;
use crate::types::{
    DiagnosticEvent, SegmentId, SessionEvent, SessionEventKind, SessionId, SessionState,
    StableErrorCode,
};

pub const DEFAULT_FINAL_CAPTURE_TAIL: Duration = Duration::from_millis(1_200);

pub trait VoiceCaptureSession {
    fn state(&self) -> SessionState;
    fn start(&mut self) -> Result<(), StableErrorCode>;
    fn stop(&mut self) -> Result<(), StableErrorCode>;
    fn cancel(&mut self) -> Result<(), StableErrorCode>;
    fn next_event(&mut self) -> Option<SessionEvent>;
}

#[derive(Clone, Debug, PartialEq)]
pub struct CaptureLimits {
    pub min_recording: Duration,
    pub max_recording: Duration,
    pub pre_roll: Duration,
    pub post_roll: Duration,
    pub final_capture_tail: Duration,
    pub audio_level_cadence: Duration,
}

impl Default for CaptureLimits {
    fn default() -> Self {
        Self {
            min_recording: Duration::from_millis(300),
            max_recording: Duration::from_secs(60),
            pre_roll: Duration::from_millis(200),
            post_roll: Duration::from_millis(300),
            final_capture_tail: DEFAULT_FINAL_CAPTURE_TAIL,
            audio_level_cadence: Duration::from_millis(33),
        }
    }
}

pub trait SessionReadinessProbe {
    fn check_readiness(&self) -> ReadinessReport;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadinessReport {
    pub microphone_permission: Result<(), StableErrorCode>,
    pub accessibility_permission: Result<(), StableErrorCode>,
    pub input_monitoring_permission: Result<(), StableErrorCode>,
    pub input_device: Result<(), StableErrorCode>,
}

impl ReadinessReport {
    pub fn ready() -> Self {
        Self {
            microphone_permission: Ok(()),
            accessibility_permission: Ok(()),
            input_monitoring_permission: Ok(()),
            input_device: Ok(()),
        }
    }

    pub fn ensure_ready(&self) -> Result<(), StableErrorCode> {
        self.microphone_permission?;
        self.accessibility_permission?;
        self.input_monitoring_permission?;
        self.input_device?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SegmentReadyMetadata {
    pub segment_id: SegmentId,
    pub index: u32,
    pub duration: Duration,
}

#[derive(Clone, Debug)]
pub struct CoreVoiceCaptureSession {
    session_id: SessionId,
    state: SessionState,
    next_sequence: u64,
    events: VecDeque<SessionEvent>,
    configured_activation_mode: ActivationMode,
    active_activation_mode: Option<ActivationMode>,
    audio_level_queue_limit: usize,
    dropped_audio_level_events: u64,
    finalized_segments: u32,
    total_speech_duration: Duration,
}

impl CoreVoiceCaptureSession {
    const DEFAULT_AUDIO_LEVEL_QUEUE_LIMIT: usize = 120;

    pub fn new(session_id: SessionId) -> Self {
        Self {
            session_id,
            state: SessionState::Idle,
            next_sequence: 1,
            events: VecDeque::new(),
            configured_activation_mode: ActivationMode::PushToTalk,
            active_activation_mode: None,
            audio_level_queue_limit: Self::DEFAULT_AUDIO_LEVEL_QUEUE_LIMIT,
            dropped_audio_level_events: 0,
            finalized_segments: 0,
            total_speech_duration: Duration::ZERO,
        }
    }

    pub fn with_audio_level_queue_limit(session_id: SessionId, limit: usize) -> Self {
        let mut session = Self::new(session_id);
        session.audio_level_queue_limit = limit;
        session
    }

    pub fn configured_activation_mode(&self) -> ActivationMode {
        self.configured_activation_mode
    }

    pub fn active_activation_mode(&self) -> Option<ActivationMode> {
        self.active_activation_mode
    }

    pub fn dropped_audio_level_events(&self) -> u64 {
        self.dropped_audio_level_events
    }

    pub fn total_speech_duration(&self) -> Duration {
        self.total_speech_duration
    }

    pub fn final_capture_tail(&self) -> Duration {
        DEFAULT_FINAL_CAPTURE_TAIL
    }

    pub fn set_activation_mode(&mut self, mode: ActivationMode) {
        self.configured_activation_mode = mode;
    }

    pub fn start_with_readiness(
        &mut self,
        readiness: &dyn SessionReadinessProbe,
    ) -> Result<(), StableErrorCode> {
        readiness.check_readiness().ensure_ready()?;
        self.start()
    }

    pub fn handle_hotkey_pressed(&mut self) -> Result<(), StableErrorCode> {
        match self.state {
            SessionState::Idle => self.start(),
            SessionState::Recording
                if self.active_activation_mode == Some(ActivationMode::Toggle) =>
            {
                self.stop()
            }
            SessionState::Recording => Err(StableErrorCode::SessionBusy),
            SessionState::Resetting => Err(StableErrorCode::SessionBusy),
            _ => Err(StableErrorCode::SessionBusy),
        }
    }

    pub fn handle_hotkey_released(&mut self) -> Result<(), StableErrorCode> {
        match (self.state, self.active_activation_mode) {
            (SessionState::Recording, Some(ActivationMode::PushToTalk)) => {
                self.begin_final_tail().map(|_| ())
            }
            (SessionState::Recording, Some(ActivationMode::Toggle)) => Ok(()),
            _ => Err(StableErrorCode::Internal),
        }
    }

    pub fn emit_audio_level(
        &mut self,
        normalized_level: f32,
        capture_time: Duration,
    ) -> Result<(), StableErrorCode> {
        self.expect_state(SessionState::Recording)?;

        if self.pending_audio_level_events() >= self.audio_level_queue_limit {
            self.dropped_audio_level_events += 1;
            return Ok(());
        }

        self.push_event(SessionEventKind::AudioLevel {
            normalized_level: normalized_level.clamp(0.0, 1.0),
            capture_time,
        });
        Ok(())
    }

    pub fn vad_silence_finalizes_segment(
        &mut self,
        segment_id: SegmentId,
        duration: Duration,
    ) -> Result<SegmentReadyMetadata, StableErrorCode> {
        self.expect_state(SessionState::Recording)?;

        let metadata = SegmentReadyMetadata {
            segment_id,
            index: self.finalized_segments,
            duration,
        };
        self.finalized_segments += 1;
        self.total_speech_duration += duration;
        self.push_event(SessionEventKind::SegmentReady {
            segment_id: metadata.segment_id,
            index: metadata.index,
            duration: metadata.duration,
        });
        Ok(metadata)
    }

    pub fn complete_silence_only(&mut self) -> Result<(), StableErrorCode> {
        if !matches!(
            self.state,
            SessionState::Recording | SessionState::TailFinalizing
        ) {
            return Err(StableErrorCode::Internal);
        }

        if self.total_speech_duration > Duration::ZERO {
            return Err(StableErrorCode::Internal);
        }

        self.transition(SessionState::Completed);
        self.active_activation_mode = None;
        self.push_event(SessionEventKind::Diagnostics(DiagnosticEvent {
            code: StableErrorCode::EmptyInput,
            message: "silence-only capture short-circuited recognition".to_owned(),
        }));
        Ok(())
    }

    pub fn begin_insertion(&mut self) -> Result<(), StableErrorCode> {
        self.expect_state(SessionState::Recognizing)?;
        self.transition(SessionState::Inserting);
        Ok(())
    }

    pub fn begin_final_tail(&mut self) -> Result<Duration, StableErrorCode> {
        self.expect_state(SessionState::Recording)?;
        self.transition(SessionState::TailFinalizing);
        Ok(DEFAULT_FINAL_CAPTURE_TAIL)
    }

    pub fn finish_final_tail(&mut self) -> Result<(), StableErrorCode> {
        self.expect_state(SessionState::TailFinalizing)?;
        self.transition(SessionState::Recognizing);
        Ok(())
    }

    pub fn complete(&mut self) -> Result<(), StableErrorCode> {
        match self.state {
            SessionState::Recognizing | SessionState::Inserting => {
                self.transition(SessionState::Completed);
                self.active_activation_mode = None;
                Ok(())
            }
            _ => Err(StableErrorCode::Internal),
        }
    }

    pub fn fail(&mut self, error: StableErrorCode) -> Result<(), StableErrorCode> {
        if self.state == SessionState::Idle {
            return Err(StableErrorCode::Internal);
        }

        self.transition(SessionState::Failed);
        self.active_activation_mode = None;
        self.push_event(SessionEventKind::Diagnostics(DiagnosticEvent {
            code: error,
            message: "session failed".to_owned(),
        }));
        Ok(())
    }

    pub fn begin_reset(&mut self) -> Result<(), StableErrorCode> {
        match self.state {
            SessionState::Failed | SessionState::Cancelled | SessionState::Completed => {
                self.transition(SessionState::Resetting);
                self.release_session_buffers();
                Ok(())
            }
            _ => Err(StableErrorCode::Internal),
        }
    }

    pub fn finish_reset(&mut self) -> Result<(), StableErrorCode> {
        self.expect_state(SessionState::Resetting)?;
        self.transition(SessionState::Idle);
        Ok(())
    }

    pub fn force_reset_timeout(&mut self) -> Result<(), StableErrorCode> {
        self.expect_state(SessionState::Resetting)?;
        self.release_session_buffers();
        self.push_event(SessionEventKind::Diagnostics(DiagnosticEvent {
            code: StableErrorCode::ResetTimeout,
            message: "terminal-state reset exceeded bounded window".to_owned(),
        }));
        self.transition(SessionState::Idle);
        Ok(())
    }

    pub fn reset_to_idle(&mut self) -> Result<(), StableErrorCode> {
        self.begin_reset()?;
        self.finish_reset()
    }

    fn expect_state(&self, expected: SessionState) -> Result<(), StableErrorCode> {
        if self.state == expected {
            Ok(())
        } else {
            Err(StableErrorCode::Internal)
        }
    }

    fn transition(&mut self, to: SessionState) {
        let from = self.state;
        self.state = to;
        self.push_event(SessionEventKind::StateTransition { from, to });
    }

    fn push_event(&mut self, kind: SessionEventKind) {
        let event = SessionEvent {
            sequence: self.next_sequence,
            session_id: self.session_id,
            kind,
        };
        self.next_sequence += 1;
        self.events.push_back(event);
    }

    fn pending_audio_level_events(&self) -> usize {
        self.events
            .iter()
            .filter(|event| matches!(event.kind, SessionEventKind::AudioLevel { .. }))
            .count()
    }

    fn release_session_buffers(&mut self) {
        self.active_activation_mode = None;
        self.finalized_segments = 0;
        self.total_speech_duration = Duration::ZERO;
    }
}

impl Default for CoreVoiceCaptureSession {
    fn default() -> Self {
        Self::new(SessionId(1))
    }
}

impl VoiceCaptureSession for CoreVoiceCaptureSession {
    fn state(&self) -> SessionState {
        self.state
    }

    fn start(&mut self) -> Result<(), StableErrorCode> {
        if self.state != SessionState::Idle {
            return Err(StableErrorCode::SessionBusy);
        }

        self.active_activation_mode = Some(self.configured_activation_mode);
        self.finalized_segments = 0;
        self.total_speech_duration = Duration::ZERO;
        self.transition(SessionState::Starting);
        self.transition(SessionState::Recording);
        Ok(())
    }

    fn stop(&mut self) -> Result<(), StableErrorCode> {
        self.begin_final_tail()?;
        Ok(())
    }

    fn cancel(&mut self) -> Result<(), StableErrorCode> {
        match self.state {
            SessionState::Starting
            | SessionState::Recording
            | SessionState::TailFinalizing
            | SessionState::Recognizing
            | SessionState::Inserting => {
                self.transition(SessionState::Cancelled);
                self.active_activation_mode = None;
                Ok(())
            }
            SessionState::Idle
            | SessionState::Completed
            | SessionState::Failed
            | SessionState::Cancelled
            | SessionState::Resetting => Err(StableErrorCode::Internal),
        }
    }

    fn next_event(&mut self) -> Option<SessionEvent> {
        self.events.pop_front()
    }
}

#[cfg(test)]
mod tests {
    use crate::types::SessionEventKind;

    use super::*;

    struct StaticReadinessProbe(ReadinessReport);

    impl SessionReadinessProbe for StaticReadinessProbe {
        fn check_readiness(&self) -> ReadinessReport {
            self.0.clone()
        }
    }

    #[test]
    fn start_moves_idle_to_recording_and_emits_ordered_events() {
        let mut session = CoreVoiceCaptureSession::default();

        session.start().unwrap();

        assert_eq!(session.state(), SessionState::Recording);
        let first = session.next_event().unwrap();
        let second = session.next_event().unwrap();
        assert_eq!(first.sequence, 1);
        assert_eq!(second.sequence, 2);
        assert_eq!(
            first.kind,
            SessionEventKind::StateTransition {
                from: SessionState::Idle,
                to: SessionState::Starting,
            }
        );
        assert_eq!(
            second.kind,
            SessionEventKind::StateTransition {
                from: SessionState::Starting,
                to: SessionState::Recording,
            }
        );
    }

    #[test]
    fn start_with_readiness_rejects_missing_microphone_permission() {
        let mut session = CoreVoiceCaptureSession::default();
        let readiness = StaticReadinessProbe(ReadinessReport {
            microphone_permission: Err(StableErrorCode::PermissionMicrophoneMissing),
            ..ReadinessReport::ready()
        });

        assert_eq!(
            session.start_with_readiness(&readiness),
            Err(StableErrorCode::PermissionMicrophoneMissing)
        );
        assert_eq!(session.state(), SessionState::Idle);
        assert!(session.next_event().is_none());
    }

    #[test]
    fn start_with_readiness_rejects_unavailable_input_device() {
        let mut session = CoreVoiceCaptureSession::default();
        let readiness = StaticReadinessProbe(ReadinessReport {
            input_device: Err(StableErrorCode::DeviceUnavailable),
            ..ReadinessReport::ready()
        });

        assert_eq!(
            session.start_with_readiness(&readiness),
            Err(StableErrorCode::DeviceUnavailable)
        );
        assert_eq!(session.state(), SessionState::Idle);
    }

    #[test]
    fn start_rejects_overlapping_session() {
        let mut session = CoreVoiceCaptureSession::default();

        session.start().unwrap();

        assert_eq!(session.start(), Err(StableErrorCode::SessionBusy));
        assert_eq!(session.state(), SessionState::Recording);
    }

    #[test]
    fn push_to_talk_press_starts_and_release_stops_after_tail() {
        let mut session = CoreVoiceCaptureSession::default();

        session.handle_hotkey_pressed().unwrap();
        assert_eq!(session.state(), SessionState::Recording);
        assert_eq!(
            session.active_activation_mode(),
            Some(ActivationMode::PushToTalk)
        );

        session.handle_hotkey_released().unwrap();
        assert_eq!(session.state(), SessionState::TailFinalizing);
        assert_eq!(session.final_capture_tail(), DEFAULT_FINAL_CAPTURE_TAIL);
        session.finish_final_tail().unwrap();
        assert_eq!(session.state(), SessionState::Recognizing);
    }

    #[test]
    fn toggle_press_starts_and_second_press_stops() {
        let mut session = CoreVoiceCaptureSession::default();
        session.set_activation_mode(ActivationMode::Toggle);

        session.handle_hotkey_pressed().unwrap();
        assert_eq!(session.state(), SessionState::Recording);
        assert_eq!(
            session.active_activation_mode(),
            Some(ActivationMode::Toggle)
        );

        session.handle_hotkey_released().unwrap();
        assert_eq!(session.state(), SessionState::Recording);

        session.handle_hotkey_pressed().unwrap();
        assert_eq!(session.state(), SessionState::TailFinalizing);
        session.finish_final_tail().unwrap();
        assert_eq!(session.state(), SessionState::Recognizing);
    }

    #[test]
    fn activation_mode_change_applies_only_to_subsequent_sessions() {
        let mut session = CoreVoiceCaptureSession::default();

        session.handle_hotkey_pressed().unwrap();
        session.set_activation_mode(ActivationMode::Toggle);

        assert_eq!(session.configured_activation_mode(), ActivationMode::Toggle);
        assert_eq!(
            session.active_activation_mode(),
            Some(ActivationMode::PushToTalk)
        );

        session.handle_hotkey_released().unwrap();
        assert_eq!(session.state(), SessionState::TailFinalizing);
        session.finish_final_tail().unwrap();
        assert_eq!(session.state(), SessionState::Recognizing);
    }

    #[test]
    fn vad_silence_while_push_to_talk_held_finalizes_segment_without_stopping() {
        let mut session = CoreVoiceCaptureSession::default();

        session.handle_hotkey_pressed().unwrap();
        let metadata = session
            .vad_silence_finalizes_segment(SegmentId(9), Duration::from_millis(700))
            .unwrap();

        assert_eq!(session.state(), SessionState::Recording);
        assert_eq!(metadata.index, 0);
        assert_eq!(session.total_speech_duration(), Duration::from_millis(700));
        assert!(matches!(
            session.events.back().map(|event| &event.kind),
            Some(SessionEventKind::SegmentReady { segment_id, .. }) if *segment_id == SegmentId(9)
        ));
    }

    #[test]
    fn vad_silence_in_toggle_finalizes_segment_until_user_toggles_off() {
        let mut session = CoreVoiceCaptureSession::default();
        session.set_activation_mode(ActivationMode::Toggle);

        session.handle_hotkey_pressed().unwrap();
        session
            .vad_silence_finalizes_segment(SegmentId(1), Duration::from_millis(500))
            .unwrap();
        assert_eq!(session.state(), SessionState::Recording);

        session.handle_hotkey_pressed().unwrap();
        assert_eq!(session.state(), SessionState::TailFinalizing);
        session.finish_final_tail().unwrap();
        assert_eq!(session.state(), SessionState::Recognizing);
    }

    #[test]
    fn event_stream_drops_audio_level_events_before_state_or_segment_events() {
        let mut session = CoreVoiceCaptureSession::with_audio_level_queue_limit(SessionId(1), 1);
        session.start().unwrap();

        session
            .emit_audio_level(0.1, Duration::from_millis(1))
            .unwrap();
        session
            .emit_audio_level(0.2, Duration::from_millis(2))
            .unwrap();
        session
            .vad_silence_finalizes_segment(SegmentId(2), Duration::from_millis(300))
            .unwrap();

        assert_eq!(session.dropped_audio_level_events(), 1);
        let events = std::iter::from_fn(|| session.next_event()).collect::<Vec<_>>();
        assert_eq!(
            events
                .iter()
                .filter(|event| matches!(event.kind, SessionEventKind::AudioLevel { .. }))
                .count(),
            1
        );
        assert!(events
            .iter()
            .any(|event| matches!(event.kind, SessionEventKind::SegmentReady { .. })));
        assert!(events
            .windows(2)
            .all(|window| window[0].sequence < window[1].sequence));
    }

    #[test]
    fn silence_only_short_circuits_without_recognition() {
        let mut session = CoreVoiceCaptureSession::default();

        session.start().unwrap();
        session.complete_silence_only().unwrap();

        assert_eq!(session.state(), SessionState::Completed);
        assert!(std::iter::from_fn(|| session.next_event()).any(|event| {
            matches!(
                event.kind,
                SessionEventKind::Diagnostics(DiagnosticEvent {
                    code: StableErrorCode::EmptyInput,
                    ..
                })
            )
        }));
    }

    #[test]
    fn stop_moves_recording_to_tail_then_recognizing() {
        let mut session = CoreVoiceCaptureSession::default();

        session.start().unwrap();
        session.stop().unwrap();

        assert_eq!(session.state(), SessionState::TailFinalizing);
        session.finish_final_tail().unwrap();
        assert_eq!(session.state(), SessionState::Recognizing);
    }

    #[test]
    fn cancel_active_session_moves_to_cancelled() {
        let mut session = CoreVoiceCaptureSession::default();

        session.start().unwrap();
        session.cancel().unwrap();

        assert_eq!(session.state(), SessionState::Cancelled);
    }

    #[test]
    fn insertion_and_completion_states_are_reachable() {
        let mut session = CoreVoiceCaptureSession::default();

        session.start().unwrap();
        session.stop().unwrap();
        session.finish_final_tail().unwrap();
        session.begin_insertion().unwrap();
        session.complete().unwrap();

        assert_eq!(session.state(), SessionState::Completed);
    }

    #[test]
    fn fail_state_is_reachable_from_active_session() {
        let mut session = CoreVoiceCaptureSession::default();

        session.start().unwrap();
        session.fail(StableErrorCode::NetworkUnreachable).unwrap();

        assert_eq!(session.state(), SessionState::Failed);
    }

    #[test]
    fn terminal_state_reset_returns_to_idle_and_rejects_hotkey_during_reset() {
        let mut session = CoreVoiceCaptureSession::default();

        session.start().unwrap();
        session.cancel().unwrap();
        session.begin_reset().unwrap();

        assert_eq!(session.state(), SessionState::Resetting);
        assert_eq!(
            session.handle_hotkey_pressed(),
            Err(StableErrorCode::SessionBusy)
        );

        session.finish_reset().unwrap();
        assert_eq!(session.state(), SessionState::Idle);
    }

    #[test]
    fn reset_timeout_records_diagnostic_and_returns_to_idle() {
        let mut session = CoreVoiceCaptureSession::default();

        session.start().unwrap();
        session.fail(StableErrorCode::NetworkUnreachable).unwrap();
        session.begin_reset().unwrap();
        session.force_reset_timeout().unwrap();

        assert_eq!(session.state(), SessionState::Idle);
        assert!(std::iter::from_fn(|| session.next_event()).any(|event| {
            matches!(
                event.kind,
                SessionEventKind::Diagnostics(DiagnosticEvent {
                    code: StableErrorCode::ResetTimeout,
                    ..
                })
            )
        }));
    }
}
