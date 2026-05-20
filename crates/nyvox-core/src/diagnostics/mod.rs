use std::time::{Duration, Instant, SystemTime};

use crate::engine::RealtimeSessionDiagnostics;
use crate::session::ReadinessReport;
use crate::settings::{ApiKeyCredential, CredentialSource, VoiceInputSettings};
use crate::types::{StableErrorCode, TimingMetrics, UploadEncoderKind, UploadPayloadMetadata};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticsSnapshot {
    pub permissions: PermissionDiagnostics,
    pub provider: ProviderDiagnostics,
    pub network: NetworkDiagnostics,
    pub last_session: Option<SessionDiagnostics>,
    pub privacy: PrivacyDiagnostics,
}

impl DiagnosticsSnapshot {
    pub fn assert_privacy_safe(&self) -> Result<(), StableErrorCode> {
        if self.privacy.contains_api_key
            || self.privacy.contains_raw_audio
            || self.privacy.contains_target_text
        {
            Err(StableErrorCode::Internal)
        } else {
            Ok(())
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PermissionDiagnostics {
    pub microphone_ready: bool,
    pub accessibility_ready: bool,
    pub input_monitoring_ready: bool,
    pub remediation: Vec<PermissionRemediation>,
}

impl PermissionDiagnostics {
    pub fn from_readiness(report: &ReadinessReport) -> Self {
        let mut remediation = Vec::new();
        if report.microphone_permission.is_err() {
            remediation.push(PermissionRemediation::MicrophoneSystemSettings);
        }
        if report.accessibility_permission.is_err() {
            remediation.push(PermissionRemediation::AccessibilitySystemSettings);
        }
        if report.input_monitoring_permission.is_err() {
            remediation.push(PermissionRemediation::InputMonitoringSystemSettings);
        }

        Self {
            microphone_ready: report.microphone_permission.is_ok(),
            accessibility_ready: report.accessibility_permission.is_ok(),
            input_monitoring_ready: report.input_monitoring_permission.is_ok(),
            remediation,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PermissionRemediation {
    MicrophoneSystemSettings,
    AccessibilitySystemSettings,
    InputMonitoringSystemSettings,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderDiagnostics {
    pub sanitized_host: String,
    pub credential_present: bool,
    pub credential_source: Option<CredentialSource>,
    pub capability: ProviderCapability,
    pub selected_encoder: UploadEncoderKind,
    pub accepted_upload: Option<UploadPayloadMetadata>,
    pub model: String,
    pub remediation: Vec<ProviderRemediation>,
}

impl ProviderDiagnostics {
    pub fn from_settings(
        settings: &VoiceInputSettings,
        credential: Option<&ApiKeyCredential>,
        capability: ProviderCapability,
        accepted_upload: Option<UploadPayloadMetadata>,
    ) -> Self {
        let mut remediation = Vec::new();
        if credential.is_none() {
            remediation.push(ProviderRemediation::AddCredential);
        }
        if matches!(capability, ProviderCapability::Unknown) {
            remediation.push(ProviderRemediation::RunCapabilityProbe);
        }

        Self {
            sanitized_host: sanitize_endpoint_host(&settings.endpoint_base_url),
            credential_present: credential.is_some(),
            credential_source: credential.map(|credential| credential.source),
            capability,
            selected_encoder: UploadEncoderKind::WavPcm16,
            accepted_upload,
            model: settings.model.clone(),
            remediation,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProviderRemediation {
    AddCredential,
    RunCapabilityProbe,
    ChangeEndpointOrModel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProviderCapability {
    Unknown,
    BatchOnly,
    BatchSse,
    Realtime,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetworkDiagnostics {
    pub reachable: bool,
    pub sanitized_host: String,
    pub last_known_reachable: Option<SystemTime>,
    pub error: Option<StableErrorCode>,
    pub retry_suggestion: Option<String>,
}

impl NetworkDiagnostics {
    pub fn reachable(endpoint: &str, now: SystemTime) -> Self {
        Self {
            reachable: true,
            sanitized_host: sanitize_endpoint_host(endpoint),
            last_known_reachable: Some(now),
            error: None,
            retry_suggestion: None,
        }
    }

    pub fn unreachable(endpoint: &str) -> Self {
        Self {
            reachable: false,
            sanitized_host: sanitize_endpoint_host(endpoint),
            last_known_reachable: None,
            error: Some(StableErrorCode::NetworkUnreachable),
            retry_suggestion: Some(
                "Check network connection and endpoint host, then retry.".to_owned(),
            ),
        }
    }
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
    pub backend: String,
    pub sanitized_endpoint_host: String,
    pub model: String,
    pub selected_encoder: UploadEncoderKind,
}

impl SessionDiagnostics {
    pub fn from_timings(
        status: SessionDiagnosticStatus,
        settings: &VoiceInputSettings,
        timing: &TimingMetrics,
        insertion: Option<Duration>,
        encoded: Option<&UploadPayloadMetadata>,
        dropped_audio_level_events: u64,
    ) -> Self {
        Self {
            status,
            capture: None,
            upload_encoding: timing.upload_encoding,
            recognition: timing.total,
            post_processing: None,
            insertion,
            first_delta_latency: timing.first_delta_latency,
            encoded_size_bytes: encoded.map(|metadata| metadata.encoded_size_bytes),
            dropped_audio_level_events,
            backend: "openai-compatible".to_owned(),
            sanitized_endpoint_host: sanitize_endpoint_host(&settings.endpoint_base_url),
            model: settings.model.clone(),
            selected_encoder: encoded
                .map(|metadata| metadata.encoder)
                .unwrap_or(UploadEncoderKind::WavPcm16),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SessionDiagnosticStatus {
    Completed,
    Cancelled,
    Failed(StableErrorCode),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OptimizedVoiceInputDiagnostics {
    pub status: OptimizedVoiceInputStatus,
    pub timings: OptimizedStageTimings,
    pub queue: OptimizedQueueDiagnostics,
    pub event_counts: OptimizedRealtimeEventCounts,
    pub sanitized_endpoint_host: String,
    pub model: String,
    pub realtime_model: String,
    pub error_code: Option<StableErrorCode>,
    pub budget_misses: Vec<LatencyBudgetMiss>,
}

impl OptimizedVoiceInputDiagnostics {
    pub fn from_realtime_session(
        status: OptimizedVoiceInputStatus,
        settings: &VoiceInputSettings,
        realtime_model: impl Into<String>,
        session: &RealtimeSessionDiagnostics,
        queue: OptimizedQueueDiagnostics,
        event_counts: OptimizedRealtimeEventCounts,
        error_code: Option<StableErrorCode>,
    ) -> Self {
        let mut diagnostics = Self {
            status,
            timings: OptimizedStageTimings {
                realtime_ready: session.connection_ready,
                first_audio_append: session.first_audio_append,
                first_delta: session.first_delta,
                commit_to_committed: session.commit_to_committed,
                commit_to_final: session.committed_to_final,
                ..OptimizedStageTimings::default()
            },
            queue: OptimizedQueueDiagnostics {
                append_queue_depth_max: session.append_queue_depth_max,
                dropped_or_late_frames: session.dropped_or_late_frames,
                ..queue
            },
            event_counts,
            sanitized_endpoint_host: sanitize_endpoint_host(&settings.endpoint_base_url),
            model: settings.model.clone(),
            realtime_model: realtime_model.into(),
            error_code,
            budget_misses: Vec::new(),
        };
        diagnostics.budget_misses = diagnostics.compute_budget_misses();
        diagnostics
    }

    pub fn compute_budget_misses(&self) -> Vec<LatencyBudgetMiss> {
        let mut misses = Vec::new();
        maybe_miss(
            &mut misses,
            "audio_callback_enqueue_p95",
            self.queue.callback_enqueue_p95,
            Duration::from_millis(1),
        );
        maybe_miss(
            &mut misses,
            "realtime_ready",
            self.timings.realtime_ready,
            Duration::from_millis(1_200),
        );
        maybe_miss(
            &mut misses,
            "first_audio_append",
            self.timings.first_audio_append,
            Duration::from_millis(50),
        );
        maybe_miss(
            &mut misses,
            "first_delta",
            self.timings.first_delta,
            Duration::from_millis(700),
        );
        maybe_miss(
            &mut misses,
            "commit_to_final",
            self.timings.commit_to_final,
            Duration::from_millis(800),
        );
        maybe_miss(
            &mut misses,
            "insertion_handoff",
            self.timings.insertion,
            Duration::from_millis(150),
        );
        maybe_miss(
            &mut misses,
            "hud_success_dispatch",
            self.timings.hud_success_dispatch,
            Duration::from_millis(150),
        );
        misses
    }

    pub fn assert_privacy_safe(&self) -> Result<(), StableErrorCode> {
        if self.sanitized_endpoint_host.contains("sk-")
            || self.model.contains("sk-")
            || self.realtime_model.contains("sk-")
        {
            Err(StableErrorCode::Internal)
        } else {
            Ok(())
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OptimizedVoiceInputStatus {
    #[default]
    NotTested,
    VerifiedRealtime,
    Downgraded,
    Failed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OptimizedStageTimings {
    pub session_start_to_recording: Option<Duration>,
    pub realtime_ready: Option<Duration>,
    pub first_audio_append: Option<Duration>,
    pub first_delta: Option<Duration>,
    pub stop_signal_to_tail_start: Option<Duration>,
    pub tail_capture: Option<Duration>,
    pub tail_complete_to_commit: Option<Duration>,
    pub commit_to_committed: Option<Duration>,
    pub commit_to_final: Option<Duration>,
    pub post_processing: Option<Duration>,
    pub insertion: Option<Duration>,
    pub hud_success_dispatch: Option<Duration>,
    pub stop_signal_to_output: Option<Duration>,
}

#[derive(Clone, Debug)]
pub struct OptimizedStageTimestamps {
    pub session_start: Instant,
    pub recording_started: Option<Instant>,
    pub realtime_ready: Option<Instant>,
    pub first_audio_append: Option<Instant>,
    pub first_delta: Option<Instant>,
    pub stop_signal: Option<Instant>,
    pub tail_start: Option<Instant>,
    pub tail_end: Option<Instant>,
    pub commit: Option<Instant>,
    pub committed_item: Option<Instant>,
    pub final_event: Option<Instant>,
    pub post_processing_complete: Option<Instant>,
    pub insertion_complete: Option<Instant>,
    pub hud_success_emitted: Option<Instant>,
}

impl OptimizedStageTimestamps {
    pub fn new(session_start: Instant) -> Self {
        Self {
            session_start,
            recording_started: None,
            realtime_ready: None,
            first_audio_append: None,
            first_delta: None,
            stop_signal: None,
            tail_start: None,
            tail_end: None,
            commit: None,
            committed_item: None,
            final_event: None,
            post_processing_complete: None,
            insertion_complete: None,
            hud_success_emitted: None,
        }
    }

    pub fn to_timings(&self) -> OptimizedStageTimings {
        OptimizedStageTimings {
            session_start_to_recording: since(self.session_start, self.recording_started),
            realtime_ready: since(self.session_start, self.realtime_ready),
            first_audio_append: since(self.session_start, self.first_audio_append),
            first_delta: since(self.session_start, self.first_delta),
            stop_signal_to_tail_start: between(self.stop_signal, self.tail_start),
            tail_capture: between(self.tail_start, self.tail_end),
            tail_complete_to_commit: between(self.tail_end, self.commit),
            commit_to_committed: between(self.commit, self.committed_item),
            commit_to_final: between(self.commit, self.final_event),
            post_processing: between(self.final_event, self.post_processing_complete),
            insertion: between(self.post_processing_complete, self.insertion_complete),
            hud_success_dispatch: between(self.insertion_complete, self.hud_success_emitted),
            stop_signal_to_output: between(self.stop_signal, self.hud_success_emitted),
        }
    }
}

fn since(start: Instant, end: Option<Instant>) -> Option<Duration> {
    end.map(|end| end.saturating_duration_since(start))
}

fn between(start: Option<Instant>, end: Option<Instant>) -> Option<Duration> {
    start
        .zip(end)
        .map(|(start, end)| end.saturating_duration_since(start))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OptimizedQueueDiagnostics {
    pub callback_enqueue_p95: Option<Duration>,
    pub append_queue_depth_max: usize,
    pub dropped_or_late_frames: u64,
    pub resample_cost_per_audio_second: Option<Duration>,
    pub hud_coalesced_events: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OptimizedRealtimeEventCounts {
    pub ready: u32,
    pub committed: u32,
    pub delta: u32,
    pub completed: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LatencyBudgetMiss {
    pub stage: &'static str,
    pub duration: Duration,
    pub budget: Duration,
}

fn maybe_miss(
    misses: &mut Vec<LatencyBudgetMiss>,
    stage: &'static str,
    duration: Option<Duration>,
    budget: Duration,
) {
    if let Some(duration) = duration {
        if duration > budget {
            misses.push(LatencyBudgetMiss {
                stage,
                duration,
                budget,
            });
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PrivacyDiagnostics {
    pub contains_api_key: bool,
    pub contains_raw_audio: bool,
    pub contains_target_text: bool,
    pub raw_audio_retention_enabled: bool,
}

pub fn sanitize_endpoint_host(endpoint: &str) -> String {
    let without_scheme = endpoint
        .trim()
        .strip_prefix("https://")
        .or_else(|| endpoint.trim().strip_prefix("http://"))
        .or_else(|| endpoint.trim().strip_prefix("wss://"))
        .or_else(|| endpoint.trim().strip_prefix("ws://"))
        .unwrap_or(endpoint.trim());
    without_scheme
        .split('/')
        .next()
        .unwrap_or_default()
        .split('@')
        .next_back()
        .unwrap_or_default()
        .to_owned()
}

pub fn build_diagnostics_snapshot(
    readiness: &ReadinessReport,
    settings: &VoiceInputSettings,
    credential: Option<&ApiKeyCredential>,
    capability: ProviderCapability,
    accepted_upload: Option<UploadPayloadMetadata>,
    last_session: Option<SessionDiagnostics>,
    network: NetworkDiagnostics,
) -> DiagnosticsSnapshot {
    DiagnosticsSnapshot {
        permissions: PermissionDiagnostics::from_readiness(readiness),
        provider: ProviderDiagnostics::from_settings(
            settings,
            credential,
            capability,
            accepted_upload,
        ),
        network,
        last_session,
        privacy: PrivacyDiagnostics::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::ReadinessReport;

    #[test]
    fn permission_diagnostics_include_remediation_links() {
        let report = ReadinessReport {
            microphone_permission: Err(StableErrorCode::PermissionMicrophoneMissing),
            accessibility_permission: Ok(()),
            input_monitoring_permission: Err(StableErrorCode::PermissionInputMonitoringMissing),
            input_device: Ok(()),
        };

        let diagnostics = PermissionDiagnostics::from_readiness(&report);

        assert!(!diagnostics.microphone_ready);
        assert!(diagnostics.accessibility_ready);
        assert!(diagnostics
            .remediation
            .contains(&PermissionRemediation::MicrophoneSystemSettings));
        assert!(diagnostics
            .remediation
            .contains(&PermissionRemediation::InputMonitoringSystemSettings));
    }

    #[test]
    fn endpoint_diagnostics_sanitize_host_and_credential_source() {
        let settings = VoiceInputSettings::default();
        let credential = ApiKeyCredential {
            value: "sk-secret".to_owned(),
            source: CredentialSource::Environment,
        };

        let diagnostics = ProviderDiagnostics::from_settings(
            &settings,
            Some(&credential),
            ProviderCapability::BatchSse,
            None,
        );

        assert_eq!(diagnostics.sanitized_host, "api.openai.com");
        assert!(diagnostics.credential_present);
        assert_eq!(
            diagnostics.credential_source,
            Some(CredentialSource::Environment)
        );
        assert!(diagnostics.remediation.is_empty());
    }

    #[test]
    fn missing_credential_prevents_ready_provider_status() {
        let diagnostics = ProviderDiagnostics::from_settings(
            &VoiceInputSettings::default(),
            None,
            ProviderCapability::Unknown,
            None,
        );

        assert!(diagnostics
            .remediation
            .contains(&ProviderRemediation::AddCredential));
        assert!(diagnostics
            .remediation
            .contains(&ProviderRemediation::RunCapabilityProbe));
    }

    #[test]
    fn network_diagnostics_report_unreachable_without_secret_path() {
        let diagnostics = NetworkDiagnostics::unreachable("https://secret@example.test/v1");

        assert_eq!(diagnostics.sanitized_host, "example.test");
        assert_eq!(diagnostics.error, Some(StableErrorCode::NetworkUnreachable));
        assert!(!diagnostics.reachable);
    }

    #[test]
    fn realtime_endpoint_diagnostics_sanitize_websocket_host() {
        assert_eq!(
            sanitize_endpoint_host("wss://api.openai.com/v1/realtime?intent=transcription"),
            "api.openai.com"
        );
    }

    #[test]
    fn privacy_snapshot_rejects_sensitive_content_flags() {
        let snapshot = DiagnosticsSnapshot {
            permissions: PermissionDiagnostics::default(),
            provider: ProviderDiagnostics::from_settings(
                &VoiceInputSettings::default(),
                None,
                ProviderCapability::Unknown,
                None,
            ),
            network: NetworkDiagnostics::unreachable("https://api.openai.com"),
            last_session: None,
            privacy: PrivacyDiagnostics::default(),
        };

        assert_eq!(snapshot.assert_privacy_safe(), Ok(()));

        let unsafe_snapshot = DiagnosticsSnapshot {
            privacy: PrivacyDiagnostics {
                contains_api_key: true,
                ..PrivacyDiagnostics::default()
            },
            ..snapshot
        };
        assert_eq!(
            unsafe_snapshot.assert_privacy_safe(),
            Err(StableErrorCode::Internal)
        );
    }

    #[test]
    fn optimized_diagnostics_collect_budget_misses_without_content() {
        let settings = VoiceInputSettings::default();
        let realtime = RealtimeSessionDiagnostics {
            connection_ready: Some(Duration::from_millis(1_300)),
            first_audio_append: Some(Duration::from_millis(60)),
            first_delta: Some(Duration::from_millis(750)),
            committed_to_final: Some(Duration::from_millis(900)),
            appended_frames: 3,
            dropped_or_late_frames: 2,
            append_queue_depth_max: 64,
            item_id_matched: true,
            manual_commit_used: true,
            ..RealtimeSessionDiagnostics::default()
        };

        let diagnostics = OptimizedVoiceInputDiagnostics::from_realtime_session(
            OptimizedVoiceInputStatus::VerifiedRealtime,
            &settings,
            "gpt-4o-mini-transcribe",
            &realtime,
            OptimizedQueueDiagnostics {
                callback_enqueue_p95: Some(Duration::from_millis(2)),
                ..OptimizedQueueDiagnostics::default()
            },
            OptimizedRealtimeEventCounts {
                ready: 2,
                committed: 1,
                delta: 0,
                completed: 1,
            },
            None,
        );

        assert_eq!(diagnostics.sanitized_endpoint_host, "api.openai.com");
        assert_eq!(diagnostics.queue.append_queue_depth_max, 64);
        assert_eq!(diagnostics.queue.dropped_or_late_frames, 2);
        assert_eq!(
            diagnostics
                .budget_misses
                .iter()
                .map(|miss| miss.stage)
                .collect::<Vec<_>>(),
            vec![
                "audio_callback_enqueue_p95",
                "realtime_ready",
                "first_audio_append",
                "first_delta",
                "commit_to_final"
            ]
        );
        assert_eq!(diagnostics.assert_privacy_safe(), Ok(()));
    }

    #[test]
    fn optimized_stage_timestamps_compute_relative_durations() {
        let start = Instant::now();
        let timestamps = OptimizedStageTimestamps {
            recording_started: Some(start + Duration::from_millis(5)),
            realtime_ready: Some(start + Duration::from_millis(250)),
            first_audio_append: Some(start + Duration::from_millis(30)),
            first_delta: Some(start + Duration::from_millis(500)),
            stop_signal: Some(start + Duration::from_millis(1_000)),
            tail_start: Some(start + Duration::from_millis(1_010)),
            tail_end: Some(start + Duration::from_millis(2_210)),
            commit: Some(start + Duration::from_millis(2_215)),
            committed_item: Some(start + Duration::from_millis(2_240)),
            final_event: Some(start + Duration::from_millis(2_700)),
            post_processing_complete: Some(start + Duration::from_millis(2_720)),
            insertion_complete: Some(start + Duration::from_millis(2_780)),
            hud_success_emitted: Some(start + Duration::from_millis(2_790)),
            ..OptimizedStageTimestamps::new(start)
        };

        let timings = timestamps.to_timings();

        assert_eq!(timings.tail_capture, Some(Duration::from_millis(1_200)));
        assert_eq!(timings.commit_to_committed, Some(Duration::from_millis(25)));
        assert_eq!(
            timings.stop_signal_to_output,
            Some(Duration::from_millis(1_790))
        );
    }
}
