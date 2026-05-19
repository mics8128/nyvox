use std::time::Duration;

use crate::types::{StableErrorCode, UploadEncoderKind};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticsSnapshot {
    pub permissions: PermissionDiagnostics,
    pub provider: ProviderDiagnostics,
    pub last_session: Option<SessionDiagnostics>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PermissionDiagnostics {
    pub microphone_ready: bool,
    pub accessibility_ready: bool,
    pub input_monitoring_ready: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderDiagnostics {
    pub sanitized_host: String,
    pub credential_present: bool,
    pub capability: ProviderCapability,
    pub selected_encoder: UploadEncoderKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProviderCapability {
    Unknown,
    BatchOnly,
    BatchSse,
    Realtime,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionDiagnostics {
    pub status: SessionDiagnosticStatus,
    pub capture: Option<Duration>,
    pub upload_encoding: Option<Duration>,
    pub recognition: Option<Duration>,
    pub post_processing: Option<Duration>,
    pub insertion: Option<Duration>,
    pub first_delta_latency: Option<Duration>,
    pub encoded_size_bytes: Option<u64>,
    pub dropped_audio_level_events: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SessionDiagnosticStatus {
    Completed,
    Cancelled,
    Failed(StableErrorCode),
}
