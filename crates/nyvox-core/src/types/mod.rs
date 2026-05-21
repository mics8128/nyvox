use std::time::Duration;

/// Canonical in-process audio format: 16 kHz, mono, signed 16-bit PCM.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioSegment {
    pub id: SegmentId,
    pub pcm_i16: Vec<i16>,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub duration: Duration,
}

impl AudioSegment {
    pub const CANONICAL_SAMPLE_RATE_HZ: u32 = 16_000;
    pub const CANONICAL_CHANNELS: u16 = 1;

    pub fn new(id: SegmentId, pcm_i16: Vec<i16>, duration: Duration) -> Self {
        Self {
            id,
            pcm_i16,
            sample_rate_hz: Self::CANONICAL_SAMPLE_RATE_HZ,
            channels: Self::CANONICAL_CHANNELS,
            duration,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SegmentId(pub u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UploadPayloadMetadata {
    pub encoder: UploadEncoderKind,
    pub content_type: String,
    pub filename: String,
    pub extension: String,
    pub encoded_size_bytes: u64,
    pub duration: Duration,
    pub codec: String,
    pub container: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UploadEncoderKind {
    WavPcm16,
    /// Ogg-muxed Opus, the compressed upload encoder (~10x smaller than PCM16).
    OggOpus,
    WebmOpus,
    M4aAac,
    Mp3,
    ProviderSpecific,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TranscriptResult {
    pub request_id: RecognitionRequestId,
    pub text: String,
    pub language: Option<RecognizedLanguage>,
    pub finality: TranscriptFinality,
    pub timing: TimingMetrics,
    pub model: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RecognitionRequestId(pub u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecognitionOptions {
    pub language_preference: LanguagePreference,
    pub model: Option<String>,
    /// The saved recognition prompt (user-editable, defaults to a TC hint).
    pub prompt: Option<String>,
    /// Optional active-title context fragment (e.g. `Current title: <title>`),
    /// kept separate from `prompt` so diagnostics can distinguish saved prompt
    /// from title context. Combined into the provider prompt field only on
    /// prompt-capable paths. `None` when title sharing is off, no title exists,
    /// the target is Nyvox, or the path cannot carry a prompt.
    pub context_title_prompt: Option<String>,
    pub partial_transcripts: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LanguagePreference {
    TraditionalChinese,
    English,
    MixedTraditionalChineseEnglish,
    Auto,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecognizedLanguage {
    pub primary: LanguagePreference,
    pub confidence_millis: Option<u16>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TranscriptFinality {
    Partial { sequence: u64 },
    Final,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TimingMetrics {
    pub queue_wait: Option<Duration>,
    pub upload_encoding: Option<Duration>,
    pub network_round_trip: Option<Duration>,
    pub inference: Option<Duration>,
    pub first_delta_latency: Option<Duration>,
    pub total: Option<Duration>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SessionState {
    Idle,
    Starting,
    Recording,
    TailFinalizing,
    Recognizing,
    Inserting,
    Completed,
    Failed,
    Cancelled,
    Resetting,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SessionEvent {
    pub sequence: u64,
    pub session_id: SessionId,
    pub kind: SessionEventKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SessionId(pub u64);

#[derive(Clone, Debug, PartialEq)]
pub enum SessionEventKind {
    StateTransition {
        from: SessionState,
        to: SessionState,
    },
    AudioLevel {
        normalized_level: f32,
        capture_time: Duration,
    },
    SegmentReady {
        segment_id: SegmentId,
        index: u32,
        duration: Duration,
    },
    PartialTranscript {
        request_id: RecognitionRequestId,
        sequence: u64,
        text: String,
    },
    Diagnostics(DiagnosticEvent),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticEvent {
    pub code: StableErrorCode,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StableErrorCode {
    ConfigurationMissing,
    CredentialMissing,
    CredentialStorageUnavailable,
    PermissionMicrophoneMissing,
    PermissionAccessibilityMissing,
    PermissionInputMonitoringMissing,
    DeviceUnavailable,
    HotkeyPermissionMissing,
    NetworkUnreachable,
    ProviderAuthFailed,
    ProviderRateLimited,
    ProviderQuotaExhausted,
    ProviderIncompatible,
    RealtimeUnavailable,
    RealtimeBackpressure,
    RealtimeProtocolError,
    RecognitionTimeout,
    EncoderFailure,
    UnsupportedAudioFormat,
    StreamingFailed,
    InsertionTargetMissing,
    InsertionTargetLost,
    SecureInputBlocked,
    PlatformNotSupportedYet,
    EmptyInput,
    SessionBusy,
    ResetTimeout,
    Internal,
}
