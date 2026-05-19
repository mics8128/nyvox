use std::collections::VecDeque;
use std::time::Duration;

use crate::types::{SessionEvent, SessionEventKind, SessionId, SessionState, StableErrorCode};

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
    pub audio_level_cadence: Duration,
}

impl Default for CaptureLimits {
    fn default() -> Self {
        Self {
            min_recording: Duration::from_millis(300),
            max_recording: Duration::from_secs(60),
            pre_roll: Duration::from_millis(200),
            post_roll: Duration::from_millis(300),
            audio_level_cadence: Duration::from_millis(33),
        }
    }
}

#[derive(Clone, Debug)]
pub struct CoreVoiceCaptureSession {
    session_id: SessionId,
    state: SessionState,
    next_sequence: u64,
    events: VecDeque<SessionEvent>,
}

impl CoreVoiceCaptureSession {
    pub fn new(session_id: SessionId) -> Self {
        Self {
            session_id,
            state: SessionState::Idle,
            next_sequence: 1,
            events: VecDeque::new(),
        }
    }

    pub fn begin_insertion(&mut self) -> Result<(), StableErrorCode> {
        self.expect_state(SessionState::Recognizing)?;
        self.transition(SessionState::Inserting);
        Ok(())
    }

    pub fn complete(&mut self) -> Result<(), StableErrorCode> {
        match self.state {
            SessionState::Recognizing | SessionState::Inserting => {
                self.transition(SessionState::Completed);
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
        self.push_event(SessionEventKind::Diagnostics(
            crate::types::DiagnosticEvent {
                code: error,
                message: "session failed".to_owned(),
            },
        ));
        Ok(())
    }

    pub fn reset_to_idle(&mut self) -> Result<(), StableErrorCode> {
        match self.state {
            SessionState::Completed | SessionState::Failed | SessionState::Cancelled => {
                self.transition(SessionState::Idle);
                Ok(())
            }
            _ => Err(StableErrorCode::Internal),
        }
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

        self.transition(SessionState::Starting);
        self.transition(SessionState::Recording);
        Ok(())
    }

    fn stop(&mut self) -> Result<(), StableErrorCode> {
        self.expect_state(SessionState::Recording)?;
        self.transition(SessionState::Recognizing);
        Ok(())
    }

    fn cancel(&mut self) -> Result<(), StableErrorCode> {
        match self.state {
            SessionState::Starting
            | SessionState::Recording
            | SessionState::Recognizing
            | SessionState::Inserting => {
                self.transition(SessionState::Cancelled);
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
    fn start_rejects_overlapping_session() {
        let mut session = CoreVoiceCaptureSession::default();

        session.start().unwrap();

        assert_eq!(session.start(), Err(StableErrorCode::SessionBusy));
        assert_eq!(session.state(), SessionState::Recording);
    }

    #[test]
    fn stop_moves_recording_to_recognizing() {
        let mut session = CoreVoiceCaptureSession::default();

        session.start().unwrap();
        session.stop().unwrap();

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
}
