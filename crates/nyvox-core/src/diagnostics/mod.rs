use std::time::{Duration, SystemTime};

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
}
