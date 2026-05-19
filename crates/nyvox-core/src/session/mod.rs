use std::time::Duration;

use crate::types::{SessionEvent, SessionState, StableErrorCode};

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
