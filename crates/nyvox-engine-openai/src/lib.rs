//! OpenAI-compatible recognition backend.
//!
//! The MVP backend uses the OpenAI-compatible `POST /v1/audio/transcriptions`
//! batch endpoint and keeps SSE / Realtime behind the shared engine boundary for
//! later tasks.

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::io::{BufRead, BufReader};
use std::net::TcpStream;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine as _;
use nyvox_core::audio::samples_to_duration;
use nyvox_core::engine::{
    EncodedUploadPayload, RealtimeRecognitionContract, RealtimeRecognitionEngine,
    RealtimeRecognitionOptions, RealtimeSessionDiagnostics, RealtimeTranscriptEvent,
    RealtimeTranscriptionSession, SpeechRecognitionEngine, UploadAudioEncoder,
};
use nyvox_core::settings::RealtimeShape;
use nyvox_core::types::{
    AudioSegment, LanguagePreference, RecognitionOptions, RecognitionRequestId, RecognizedLanguage,
    StableErrorCode, TimingMetrics, TranscriptFinality, TranscriptResult, UploadEncoderKind,
    UploadPayloadMetadata,
};
use reqwest::blocking::{multipart, Client};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, CONTENT_TYPE, RETRY_AFTER};
use reqwest::StatusCode;
use serde::Deserialize;
use serde_json::json;
use tungstenite::client::IntoClientRequest;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{connect, Message, WebSocket};

const DEFAULT_BASE_URL: &str = "https://api.openai.com";
const DEFAULT_MODEL: &str = "gpt-4o-mini-transcribe";
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(60);

/// Opt-in recognition logging to stderr, enabled by setting the `NYVOX_LOG`
/// environment variable (e.g. `NYVOX_LOG=1 pnpm tauri dev`). Used on the SSE
/// failure paths so debugging `StreamingFailed` shows the concrete reason while
/// staying quiet by default (and in tests).
macro_rules! rec_log {
    ($($arg:tt)*) => {
        if std::env::var_os("NYVOX_LOG").is_some() {
            eprintln!("[nyvox-sse] {}", format_args!($($arg)*));
        }
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RealtimeSessionShape {
    ServerVad,
    ManualCommit,
    ManualCommitLowDelay,
}

/// Candidate shapes tried by the unknown-model behavioral probe and by the
/// fallback try-all session opener. Catalog/profile-driven sessions pick one
/// shape directly via [`RealtimeSessionShape::for_profile_shape`] instead.
const REALTIME_SESSION_SHAPES: [RealtimeSessionShape; 3] = [
    RealtimeSessionShape::ManualCommitLowDelay,
    RealtimeSessionShape::ServerVad,
    RealtimeSessionShape::ManualCommit,
];

impl RealtimeSessionShape {
    /// Map a persisted profile realtime shape to the wire session shape:
    /// `continuous` (token-by-token, VAD off) → manual-commit low-delay;
    /// `server-vad` (segments at pauses) → server VAD.
    fn for_profile_shape(shape: RealtimeShape) -> Self {
        match shape {
            RealtimeShape::Continuous => RealtimeSessionShape::ManualCommitLowDelay,
            // Default unknown/none to server VAD: the gpt-4o/whisper-1 family.
            RealtimeShape::ServerVad | RealtimeShape::None => RealtimeSessionShape::ServerVad,
        }
    }

    /// The profile realtime shape this wire shape corresponds to, used when the
    /// behavioral probe records which shape streamed.
    fn profile_shape(self) -> RealtimeShape {
        match self {
            RealtimeSessionShape::ServerVad => RealtimeShape::ServerVad,
            RealtimeSessionShape::ManualCommit | RealtimeSessionShape::ManualCommitLowDelay => {
                RealtimeShape::Continuous
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenAiCompatibleConfig {
    pub base_url: String,
    pub api_key: Option<String>,
    pub model: String,
    pub timeout: Duration,
    pub language: LanguagePreference,
    pub prompt: Option<String>,
    pub headers: Vec<(String, String)>,
    pub upload_encoder: UploadEncoderKind,
    pub retry: RecognitionRetryConfig,
}

impl OpenAiCompatibleConfig {
    pub fn new(api_key: impl Into<String>) -> Self {
        Self {
            api_key: Some(api_key.into()),
            ..Self::default()
        }
    }

    pub fn transcription_url(&self) -> Result<String, StableErrorCode> {
        let base = self.base_url.trim();
        if base.is_empty() {
            return Err(StableErrorCode::ConfigurationMissing);
        }

        let base = base.trim_end_matches('/');
        if base.ends_with("/audio/transcriptions") {
            Ok(base.to_owned())
        } else if base.ends_with("/v1") {
            Ok(format!("{base}/audio/transcriptions"))
        } else {
            Ok(format!("{base}/v1/audio/transcriptions"))
        }
    }

    /// `GET /v1/models` discovery URL derived from the base URL.
    pub fn models_url(&self) -> Result<String, StableErrorCode> {
        let base = self.base_url.trim();
        if base.is_empty() {
            return Err(StableErrorCode::ConfigurationMissing);
        }
        let mut base = base.trim_end_matches('/').to_owned();
        if base.ends_with("/audio/transcriptions") {
            base.truncate(base.len() - "/audio/transcriptions".len());
        }
        if base.ends_with("/v1") {
            Ok(format!("{base}/models"))
        } else {
            Ok(format!("{base}/v1/models"))
        }
    }

    /// True when the configured base URL points at the canonical OpenAI host
    /// (`api.openai.com`), the only endpoint proven to accept Ogg/Opus uploads.
    /// Custom/proxy hosts are treated as Opus-unsupported and stay on WAV.
    pub fn is_openai_default_endpoint(&self) -> bool {
        let base = self.base_url.trim().trim_end_matches('/');
        let host = base
            .strip_prefix("https://")
            .or_else(|| base.strip_prefix("http://"))
            .unwrap_or(base);
        let host = host.split('/').next().unwrap_or(host);
        host.eq_ignore_ascii_case("api.openai.com")
    }

    pub fn realtime_url(&self) -> Result<String, StableErrorCode> {
        self.realtime_url_with_query("intent=transcription")
    }

    fn realtime_model_url(&self, model: &str) -> Result<String, StableErrorCode> {
        let model = model.trim().to_owned().pipe_non_empty()?;
        self.realtime_url_with_query(&format!("model={}", encode_query_component(&model)))
    }

    fn realtime_url_candidates(&self, model: &str) -> Result<Vec<String>, StableErrorCode> {
        let mut urls = vec![self.realtime_url()?];
        if let Ok(model_url) = self.realtime_model_url(model) {
            if !urls.contains(&model_url) {
                urls.push(model_url);
            }
        }
        Ok(urls)
    }

    fn realtime_url_with_query(&self, query: &str) -> Result<String, StableErrorCode> {
        let base = self.base_url.trim();
        if base.is_empty() {
            return Err(StableErrorCode::ConfigurationMissing);
        }

        let mut base = base.trim_end_matches('/').to_owned();
        if base.ends_with("/audio/transcriptions") {
            base.truncate(base.len() - "/audio/transcriptions".len());
        }
        if !base.ends_with("/v1") {
            base.push_str("/v1");
        }
        let realtime = if let Some(rest) = base.strip_prefix("https://") {
            format!("wss://{rest}/realtime?{query}")
        } else if let Some(rest) = base.strip_prefix("http://") {
            format!("ws://{rest}/realtime?{query}")
        } else {
            format!("wss://{base}/realtime?{query}")
        };
        Ok(realtime)
    }

    pub fn realtime_model(&self, options: &RecognitionOptions) -> Result<String, StableErrorCode> {
        options
            .model
            .as_ref()
            .unwrap_or(&self.model)
            .trim()
            .to_owned()
            .pipe_non_empty()
    }

    fn api_key(&self) -> Result<&str, StableErrorCode> {
        match self.api_key.as_deref().map(str::trim) {
            Some(key) if !key.is_empty() => Ok(key),
            _ => Err(StableErrorCode::CredentialMissing),
        }
    }

    fn model(&self, options: &RecognitionOptions) -> Result<String, StableErrorCode> {
        let model = options.model.as_ref().unwrap_or(&self.model).trim();
        if model.is_empty() {
            Err(StableErrorCode::ConfigurationMissing)
        } else {
            Ok(model.to_owned())
        }
    }

    fn prompt(&self, options: &RecognitionOptions) -> Option<String> {
        // The saved recognition prompt (request-level overrides the config-level
        // default), combined with the optional active-title context fragment. The
        // two are kept distinguishable upstream; here they merge into the single
        // provider `prompt` field. Empty/Nyvox/disabled cases arrive as `None`.
        let saved = options
            .prompt
            .as_ref()
            .or(self.prompt.as_ref())
            .map(|prompt| prompt.trim().to_owned())
            .filter(|prompt| !prompt.is_empty());
        nyvox_core::context::combine_recognition_prompt(
            saved.as_deref(),
            options.context_title_prompt.as_deref(),
        )
    }

    fn language(&self, options: &RecognitionOptions) -> Option<&'static str> {
        let preference = match options.language_preference {
            LanguagePreference::Auto => self.language,
            language => language,
        };

        match preference {
            LanguagePreference::TraditionalChinese
            | LanguagePreference::MixedTraditionalChineseEnglish => Some("zh"),
            LanguagePreference::English => Some("en"),
            LanguagePreference::Auto => None,
        }
    }

    fn header_map(&self) -> Result<HeaderMap, StableErrorCode> {
        let mut headers = HeaderMap::new();
        for (name, value) in &self.headers {
            let name = HeaderName::from_bytes(name.as_bytes())
                .map_err(|_| StableErrorCode::ConfigurationMissing)?;
            let value =
                HeaderValue::from_str(value).map_err(|_| StableErrorCode::ConfigurationMissing)?;
            headers.insert(name, value);
        }
        Ok(headers)
    }
}

impl Default for OpenAiCompatibleConfig {
    fn default() -> Self {
        Self {
            base_url: DEFAULT_BASE_URL.to_owned(),
            api_key: None,
            model: DEFAULT_MODEL.to_owned(),
            timeout: DEFAULT_TIMEOUT,
            language: LanguagePreference::MixedTraditionalChineseEnglish,
            prompt: None,
            headers: Vec::new(),
            upload_encoder: UploadEncoderKind::WavPcm16,
            retry: RecognitionRetryConfig::default(),
        }
    }
}

trait NonEmptyString {
    fn pipe_non_empty(self) -> Result<String, StableErrorCode>;
}

impl NonEmptyString for String {
    fn pipe_non_empty(self) -> Result<String, StableErrorCode> {
        if self.is_empty() {
            Err(StableErrorCode::ConfigurationMissing)
        } else {
            Ok(self)
        }
    }
}

fn encode_query_component(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(byte as char);
        } else {
            let _ = write!(&mut encoded, "%{byte:02X}");
        }
    }
    encoded
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecognitionRetryConfig {
    pub batch_max_retries: u8,
    pub sse_max_retries: u8,
    pub initial_backoff: Duration,
    pub max_backoff: Duration,
    pub default_rate_limit_backoff: Duration,
    pub max_rate_limit_wait: Duration,
}

impl Default for RecognitionRetryConfig {
    fn default() -> Self {
        Self {
            batch_max_retries: 2,
            sse_max_retries: 1,
            initial_backoff: Duration::from_millis(500),
            max_backoff: Duration::from_secs(4),
            default_rate_limit_backoff: Duration::from_secs(2),
            max_rate_limit_wait: Duration::from_secs(30),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecognitionDiagnosticsSnapshot {
    pub partial_deltas_dropped: u64,
    pub events_after_completed_ignored: u64,
    pub retry_attempts: Vec<RecognitionRetryAttempt>,
    pub rate_limit_waits: Vec<RateLimitWait>,
    pub provider_downgraded_to_batch: bool,
    pub recovered_via_batch: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecognitionRetryAttempt {
    pub attempt: u8,
    pub code: StableErrorCode,
    pub wait: Duration,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RateLimitWait {
    pub wait: Duration,
    pub hinted: bool,
}

// ---------------------------------------------------------------------------
// Built-in OpenAI model catalog
// ---------------------------------------------------------------------------

/// A built-in catalog entry carrying the *measured* truth for a known OpenAI
/// transcription model: which recognition paths it supports, the realtime
/// session shape that actually streams transcript deltas, whether a batch
/// fallback path exists, and curated speed/quality selection hints.
///
/// Values are measured against the live OpenAI endpoint (2026-05-21). The
/// catalog is the authoritative model capability source for the default OpenAI
/// endpoint. Custom OpenAI-compatible proxies may expose only a subset of host
/// paths, so endpoint-specific transport support is verified during connection
/// resolution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CatalogModel {
    pub id: &'static str,
    pub batch_supported: bool,
    pub sse_supported: bool,
    pub realtime_supported: bool,
    pub realtime_shape: RealtimeShape,
    /// True when the model itself has a batch path (so it can recover a dropped
    /// realtime session without a separate fallback model).
    pub has_batch_fallback: bool,
    /// Whether this model accepts Ogg/Opus uploads on the OpenAI default
    /// endpoint. Set explicitly per model (never inferred from batch/SSE
    /// support); only consulted when the endpoint itself is the OpenAI default
    /// (see [`OpenAiCompatibleConfig::is_openai_default_endpoint`]).
    pub opus_upload_supported: bool,
    /// The recommended default model for new setups.
    pub recommended_default: bool,
    /// Short experience hint (speed / quality / streaming tier).
    pub speed_hint: &'static str,
    /// Curated label for the streaming experience.
    pub streaming_hint: &'static str,
}

/// Built-in catalog of known OpenAI transcription models. See [`CatalogModel`].
pub const BUILTIN_CATALOG: &[CatalogModel] = &[
    CatalogModel {
        id: "gpt-4o-mini-transcribe",
        batch_supported: true,
        sse_supported: true,
        realtime_supported: true,
        realtime_shape: RealtimeShape::ServerVad,
        has_batch_fallback: true,
        opus_upload_supported: true,
        recommended_default: true,
        speed_hint: "快·便宜",
        streaming_hint: "穩定串流",
    },
    CatalogModel {
        id: "gpt-4o-transcribe",
        batch_supported: true,
        sse_supported: true,
        realtime_supported: true,
        realtime_shape: RealtimeShape::ServerVad,
        has_batch_fallback: true,
        opus_upload_supported: true,
        recommended_default: false,
        speed_hint: "準·標點最好",
        streaming_hint: "穩定串流",
    },
    CatalogModel {
        id: "whisper-1",
        batch_supported: true,
        // stream=true is silently ignored → full json, so NOT SSE.
        sse_supported: false,
        realtime_supported: true,
        realtime_shape: RealtimeShape::ServerVad,
        has_batch_fallback: true,
        opus_upload_supported: true,
        recommended_default: false,
        speed_hint: "穩",
        streaming_hint: "整段回傳",
    },
    CatalogModel {
        id: "gpt-realtime-whisper",
        // 404 on the batch endpoint → realtime-only, no batch fallback.
        batch_supported: false,
        sse_supported: false,
        realtime_supported: true,
        realtime_shape: RealtimeShape::Continuous,
        has_batch_fallback: false,
        // Realtime-only: no batch/SSE upload, so Opus upload does not apply.
        opus_upload_supported: false,
        recommended_default: false,
        speed_hint: "最滑順·即時專用",
        streaming_hint: "連續即時",
    },
];

/// Look up a model id in the built-in catalog.
pub fn catalog_lookup(model_id: &str) -> Option<&'static CatalogModel> {
    let trimmed = model_id.trim();
    BUILTIN_CATALOG.iter().find(|entry| entry.id == trimmed)
}

impl CatalogModel {
    /// The capability report this catalog entry resolves to, with zero probe.
    fn to_report(self) -> EndpointCapabilityReport {
        EndpointCapabilityReport {
            resolved: true,
            from_catalog: true,
            batch_supported: self.batch_supported,
            sse_supported: self.sse_supported,
            realtime_supported: self.realtime_supported,
            realtime_shape: if self.realtime_supported {
                self.realtime_shape
            } else {
                RealtimeShape::None
            },
            has_batch_fallback: self.has_batch_fallback,
            // The endpoint gate is applied by the caller; a catalog lookup alone
            // records the per-model truth, then `resolve_capabilities` clears it
            // for non-OpenAI-default endpoints.
            opus_upload_supported: self.opus_upload_supported,
            upload_metadata: None,
            warnings: Vec::new(),
            error: None,
        }
    }
}

/// Result of resolving an endpoint/model's capability, by catalog identity or by
/// behavioral probe. Carries per-path support, the working realtime session
/// shape, and whether a batch fallback path exists (so realtime-only models are
/// represented honestly). Replaces the old realtime⊇batch ladder report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndpointCapabilityReport {
    /// True once resolution produced a usable verdict (some path or a known
    /// catalog entry). False only on a hard failure.
    pub resolved: bool,
    /// True when resolved from the catalog (no network probe).
    pub from_catalog: bool,
    pub batch_supported: bool,
    pub sse_supported: bool,
    pub realtime_supported: bool,
    /// The realtime session shape that streams deltas, or `None` when realtime is
    /// unsupported.
    pub realtime_shape: RealtimeShape,
    /// Whether the model itself has a batch path (false → a separate batch
    /// fallback model is required to recover dropped realtime sessions).
    pub has_batch_fallback: bool,
    /// Whether the resolved endpoint/model accepts Ogg/Opus uploads. Set
    /// explicitly (catalog + OpenAI-default-endpoint gate); never inferred from
    /// batch/SSE support, and always `false` for behaviorally probed (unknown)
    /// endpoints so they stay on WAV.
    pub opus_upload_supported: bool,
    pub upload_metadata: Option<UploadPayloadMetadata>,
    pub warnings: Vec<String>,
    pub error: Option<StableErrorCode>,
}

impl EndpointCapabilityReport {
    /// Build from the independent probe results of an unknown model. `realtime`
    /// carries the working shape when realtime streamed.
    fn from_probe_results(
        batch: Result<UploadPayloadMetadata, StableErrorCode>,
        sse_supported: bool,
        realtime_shape: Option<RealtimeShape>,
        warnings: Vec<String>,
    ) -> Self {
        let (batch_supported, upload_metadata, batch_error) = match batch {
            Ok(metadata) => (true, Some(metadata), None),
            Err(error) => (false, None, Some(error)),
        };
        let realtime_supported = realtime_shape.is_some();
        let resolved = batch_supported || sse_supported || realtime_supported;
        let error = if resolved {
            None
        } else {
            batch_error.or(Some(StableErrorCode::RealtimeUnavailable))
        };

        Self {
            resolved,
            from_catalog: false,
            batch_supported,
            sse_supported,
            realtime_supported,
            realtime_shape: realtime_shape.unwrap_or(RealtimeShape::None),
            // An unknown model with a batch path can recover itself; realtime-only
            // unknown models have no in-model batch fallback.
            has_batch_fallback: batch_supported,
            // Behaviorally probed endpoints are unknown/custom: never assume Opus
            // upload support → stay on the verified WAV encoder.
            opus_upload_supported: false,
            upload_metadata,
            warnings,
            error,
        }
    }

    /// Plain capability label for diagnostics / dev display (not user copy).
    pub fn capability_label(&self) -> &'static str {
        if !self.resolved {
            "unknown"
        } else if self.realtime_supported && !self.batch_supported {
            "realtime-only"
        } else if self.realtime_supported {
            "realtime"
        } else if self.sse_supported {
            "batch+sse"
        } else if self.batch_supported {
            "batch-only"
        } else {
            "unknown"
        }
    }
}

fn endpoint_resolution_failure(error: StableErrorCode) -> EndpointCapabilityReport {
    EndpointCapabilityReport {
        resolved: false,
        from_catalog: false,
        batch_supported: false,
        sse_supported: false,
        realtime_supported: false,
        realtime_shape: RealtimeShape::None,
        has_batch_fallback: false,
        opus_upload_supported: false,
        upload_metadata: None,
        warnings: Vec::new(),
        error: Some(error),
    }
}

#[derive(Clone, Debug)]
pub struct OpenAiCompatibleEngine {
    config: OpenAiCompatibleConfig,
    client: Client,
    wav_encoder: WavPcm16UploadEncoder,
    opus_encoder: OggOpusUploadEncoder,
    diagnostics: Arc<Mutex<RecognitionDiagnosticsSnapshot>>,
}

/// Process-wide HTTP client shared by every engine instance.
///
/// `reqwest::blocking::Client` is `Arc`-backed, so cloning it shares the same
/// connection pool, DNS cache, and TLS sessions. Reusing one client across
/// recognitions keeps those warm between utterances instead of paying a fresh
/// DNS + TLS handshake per session. There is deliberately **no** client-level
/// timeout: every request sets its own `RequestBuilder::timeout(config.timeout)`,
/// so a single shared client serves all endpoint/timeout configurations.
fn shared_http_client() -> Result<Client, StableErrorCode> {
    static SHARED: OnceLock<Client> = OnceLock::new();
    if let Some(client) = SHARED.get() {
        return Ok(client.clone());
    }
    let built = Client::builder()
        .build()
        .map_err(|_| StableErrorCode::ConfigurationMissing)?;
    // If another thread initialized first, that instance wins and `built` is
    // dropped; either way every caller shares one pooled client.
    Ok(SHARED.get_or_init(|| built).clone())
}

impl OpenAiCompatibleEngine {
    pub fn new(config: OpenAiCompatibleConfig) -> Result<Self, StableErrorCode> {
        let client = shared_http_client()?;

        Ok(Self {
            config,
            client,
            wav_encoder: WavPcm16UploadEncoder,
            opus_encoder: OggOpusUploadEncoder,
            diagnostics: Arc::new(Mutex::new(RecognitionDiagnosticsSnapshot::default())),
        })
    }

    pub fn config(&self) -> &OpenAiCompatibleConfig {
        &self.config
    }

    pub fn diagnostics(&self) -> RecognitionDiagnosticsSnapshot {
        self.diagnostics.lock().expect("diagnostics lock").clone()
    }

    fn reset_diagnostics(&self) {
        *self.diagnostics.lock().expect("diagnostics lock") =
            RecognitionDiagnosticsSnapshot::default();
    }

    fn record_retry_attempt(&self, attempt: u8, code: StableErrorCode, wait: Duration) {
        self.diagnostics
            .lock()
            .expect("diagnostics lock")
            .retry_attempts
            .push(RecognitionRetryAttempt {
                attempt,
                code,
                wait,
            });
    }

    fn record_rate_limit_wait(&self, wait: Duration, hinted: bool) {
        self.diagnostics
            .lock()
            .expect("diagnostics lock")
            .rate_limit_waits
            .push(RateLimitWait { wait, hinted });
    }

    fn record_streaming_downgrade(&self) {
        self.diagnostics
            .lock()
            .expect("diagnostics lock")
            .provider_downgraded_to_batch = true;
    }

    fn record_batch_recovery(&self) {
        self.diagnostics
            .lock()
            .expect("diagnostics lock")
            .recovered_via_batch = true;
    }

    fn record_ordering_diagnostics(&self, ordering: &SseOrderingDiagnostics) {
        let mut diagnostics = self.diagnostics.lock().expect("diagnostics lock");
        diagnostics.partial_deltas_dropped += ordering.partial_deltas_dropped;
        diagnostics.events_after_completed_ignored += ordering.events_after_completed_ignored;
    }

    /// Discover the endpoint's model ids via `GET /v1/models`. One request that
    /// doubles as an auth + reachability check and the model list. Returns the
    /// raw ids; the caller intersects them with the catalog.
    pub fn discover_models(&self) -> Result<Vec<String>, StableErrorCode> {
        let api_key = self.config.api_key()?;
        let url = self.config.models_url()?;
        let response = self
            .client
            .get(url)
            .headers(self.config.header_map()?)
            .bearer_auth(api_key)
            .timeout(self.config.timeout)
            .send()
            .map_err(map_reqwest_error)?;
        let status = response.status();
        let body = response.text().map_err(map_reqwest_error)?;
        if !status.is_success() {
            return Err(map_provider_status(status, &body));
        }
        let parsed: OpenAiModelsResponse =
            serde_json::from_str(&body).map_err(|_| StableErrorCode::ProviderIncompatible)?;
        Ok(parsed
            .data
            .into_iter()
            .filter_map(|entry| entry.id)
            .filter(|id| !id.trim().is_empty())
            .collect())
    }

    /// Two-layer capability resolution: a catalog model id resolves model
    /// support from the catalog (D2); an unknown id is resolved by the behavioral
    /// probe (D3). For custom endpoints hosting a known model, endpoint-specific
    /// transport support (Opus upload and realtime WebSocket availability) is
    /// verified so a proxy cannot accidentally advertise paths it does not
    /// expose.
    pub fn resolve_capabilities(&self, options: &RecognitionOptions) -> EndpointCapabilityReport {
        let model = match self.config.model(options) {
            Ok(model) => model,
            Err(error) => {
                return EndpointCapabilityReport {
                    resolved: false,
                    from_catalog: false,
                    batch_supported: false,
                    sse_supported: false,
                    realtime_supported: false,
                    realtime_shape: RealtimeShape::None,
                    has_batch_fallback: false,
                    opus_upload_supported: false,
                    upload_metadata: None,
                    warnings: Vec::new(),
                    error: Some(error),
                };
            }
        };
        if let Some(entry) = catalog_lookup(&model) {
            let mut report = entry.to_report();
            if !self.config.is_openai_default_endpoint() {
                // The catalog records per-model Opus support, but proxies may
                // reject that file type. A failed codec probe only disables Opus
                // and leaves the path classification.
                if report.opus_upload_supported {
                    match self.probe_opus_upload_support(options) {
                        Ok(true) => {}
                        Ok(false) => {
                            report.opus_upload_supported = false;
                            report.warnings.push(
                                "ogg/opus upload probe was rejected; using wav-pcm16".to_owned(),
                            );
                        }
                        Err(error) => return endpoint_resolution_failure(error),
                    }
                }
                // Realtime support is endpoint-specific. Some proxies expose
                // /audio/transcriptions but return an HTML app for /realtime.
                if report.realtime_supported {
                    match self.probe_realtime(options) {
                        Ok(shape) => {
                            report.realtime_shape = shape;
                        }
                        Err(error) => {
                            report.realtime_supported = false;
                            report.realtime_shape = RealtimeShape::None;
                            report.warnings.push(format!(
                                "realtime endpoint probe failed: {error:?}"
                            ));
                        }
                    }
                }
                report.resolved =
                    report.batch_supported || report.sse_supported || report.realtime_supported;
                report.error = if report.resolved {
                    None
                } else {
                    Some(StableErrorCode::RealtimeUnavailable)
                };
            }
            return report;
        }
        self.probe_capabilities(options)
    }

    /// Check whether the configured endpoint accepts Ogg/Opus uploads. This is
    /// only used for custom endpoints hosting catalog models; the default OpenAI
    /// endpoint uses the catalog truth, and unknown models already use the
    /// broader behavioral probe path.
    fn probe_opus_upload_support(
        &self,
        options: &RecognitionOptions,
    ) -> Result<bool, StableErrorCode> {
        let probe_audio = AudioSegment::new(
            nyvox_core::types::SegmentId(0),
            vec![0; (AudioSegment::CANONICAL_SAMPLE_RATE_HZ / 10) as usize],
            Duration::from_millis(100),
        );
        let mut config = self.config.clone();
        config.upload_encoder = UploadEncoderKind::OggOpus;
        let engine = OpenAiCompatibleEngine::new(config)?;
        match engine.send_transcription_request(&probe_audio, options, false) {
            Ok(response) if response.status.is_success() => Ok(true),
            Ok(response) => match map_provider_status(response.status, &response.body) {
                StableErrorCode::ProviderIncompatible
                | StableErrorCode::UnsupportedAudioFormat
                | StableErrorCode::EncoderFailure => Ok(false),
                error => Err(error),
            },
            Err(StableErrorCode::UnsupportedAudioFormat | StableErrorCode::EncoderFailure) => {
                Ok(false)
            }
            Err(error) => Err(error),
        }
    }

    /// Behavioral probe for an unknown model (D3). Detects batch (200 vs a 404
    /// realtime-only endpoint), SSE (requiring a real `text/event-stream` with
    /// delta events, so a silently ignored `stream=true` is no-SSE), and
    /// realtime — accepted only when a short paused clip produces transcript
    /// deltas during speech, recording the working session shape.
    pub fn probe_capabilities(&self, options: &RecognitionOptions) -> EndpointCapabilityReport {
        let probe_audio = AudioSegment::new(
            nyvox_core::types::SegmentId(0),
            vec![0; (AudioSegment::CANONICAL_SAMPLE_RATE_HZ / 10) as usize],
            Duration::from_millis(100),
        );

        let mut warnings = Vec::new();
        let batch = match self.send_transcription_request(&probe_audio, options, false) {
            Ok(response) if response.status.is_success() => Ok(response.upload_metadata),
            Ok(response) => {
                let error = map_provider_status(response.status, &response.body);
                if response.status == StatusCode::NOT_FOUND {
                    warnings.push("batch endpoint returned 404 (realtime-only model)".to_owned());
                } else {
                    warnings.push(format!("batch probe failed: {error:?}"));
                }
                Err(error)
            }
            Err(error) => {
                warnings.push(format!("batch probe failed: {error:?}"));
                Err(error)
            }
        };

        let sse_supported = match self.send_transcription_request(&probe_audio, options, true) {
            Ok(response) if response.status.is_success() => {
                let content_type = response
                    .content_type
                    .as_deref()
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                // Require a real text/event-stream with delta events. A 200 that
                // returns a single JSON body (whisper-1's silent-ignore) is NOT
                // SSE.
                let is_sse = content_type.contains("text/event-stream")
                    && (response.body.contains("transcript.text.delta")
                        || response.body.contains("transcript.text.done"));
                if !is_sse {
                    warnings.push(
                        "stream=true returned a non-streaming body (no SSE delta events)"
                            .to_owned(),
                    );
                }
                is_sse
            }
            Ok(response) => {
                let error = map_provider_status(response.status, &response.body);
                warnings.push(format!("stream=true probe failed: {error:?}"));
                false
            }
            Err(error) => {
                warnings.push(format!("stream=true probe failed: {error:?}"));
                false
            }
        };

        // Realtime is probed independently so endpoint-shape failures do not mask
        // a model that works over realtime. The probe records the working shape.
        let realtime_shape = match self.probe_realtime(options) {
            Ok(shape) => Some(shape),
            Err(error) => {
                warnings.push(format!("realtime probe failed: {error:?}"));
                None
            }
        };
        EndpointCapabilityReport::from_probe_results(batch, sse_supported, realtime_shape, warnings)
    }

    /// Corrected realtime probe: stream a short **paused** clip, try candidate
    /// session shapes (continuous-no-VAD and server-VAD), and accept realtime
    /// only when transcript **deltas arrive during the clip** — recording which
    /// profile shape streamed. Mere WebSocket session acceptance does NOT count.
    fn probe_realtime(
        &self,
        options: &RecognitionOptions,
    ) -> Result<RealtimeShape, StableErrorCode> {
        let realtime_model = self.config.model(options)?;
        let realtime_options = RealtimeRecognitionOptions::from_recognition_options(
            options,
            realtime_model.clone(),
            realtime_model,
        );
        let mut last_error = None;
        for url in self
            .config
            .realtime_url_candidates(&realtime_options.realtime_model)?
        {
            for shape in REALTIME_SESSION_SHAPES {
                match self.probe_realtime_candidate(&realtime_options, &url, shape) {
                    Ok(true) => return Ok(shape.profile_shape()),
                    Ok(false) => {}
                    Err(error) => last_error = Some(error),
                }
            }
        }
        Err(last_error.unwrap_or(StableErrorCode::RealtimeUnavailable))
    }

    fn probe_realtime_candidate(
        &self,
        realtime_options: &RealtimeRecognitionOptions,
        url: &str,
        shape: RealtimeSessionShape,
    ) -> Result<bool, StableErrorCode> {
        let mut session = self.open_realtime_session_at_url(realtime_options, url, shape)?;
        // Stream a short paused clip (tone · silence · tone). Deltas arriving
        // *before* the manual commit prove the model streams live during speech.
        let clip = realtime_paused_probe_clip();
        let mut streamed_during_clip = false;
        for (index, chunk) in clip.into_iter().enumerate() {
            if let Err(error) = session.append_audio(nyvox_core::engine::RealtimeAudioFrame {
                pcm_i16: chunk,
                format: nyvox_core::audio::CapturedAudioFormat {
                    sample_rate_hz: 24_000,
                    channels: 1,
                },
                capture_time: Duration::from_millis((index as u64 + 1) * 100),
            }) {
                let _ = session.close();
                return Err(error);
            }
            // Drain any events that arrived while still appending the clip.
            loop {
                match session.poll_event(Duration::from_millis(120)) {
                    Ok(Some(RealtimeTranscriptEvent::Delta { .. })) => {
                        streamed_during_clip = true;
                    }
                    Ok(Some(RealtimeTranscriptEvent::Closed)) => {
                        let _ = session.close();
                        return Err(StableErrorCode::RealtimeUnavailable);
                    }
                    Ok(Some(_)) => {}
                    Ok(None) => break,
                    Err(error) => {
                        let _ = session.close();
                        return Err(error);
                    }
                }
            }
        }
        if let Err(error) = session.commit() {
            let _ = session.close();
            return Err(error);
        }
        // Server-VAD models only segment (and stream) at pauses, so allow deltas
        // to arrive shortly after the trailing commit for that shape too.
        if !streamed_during_clip {
            for _ in 0..8 {
                match session.poll_event(Duration::from_millis(750)) {
                    Ok(Some(RealtimeTranscriptEvent::Delta { .. })) => {
                        streamed_during_clip = true;
                        break;
                    }
                    Ok(Some(RealtimeTranscriptEvent::Closed)) => {
                        let _ = session.close();
                        return Err(StableErrorCode::RealtimeUnavailable);
                    }
                    Ok(Some(_)) => {}
                    Ok(None) => break,
                    Err(error) => {
                        let _ = session.close();
                        return Err(error);
                    }
                }
            }
        }
        let _ = session.close();
        Ok(streamed_during_clip)
    }

    fn send_raw_transcription_request(
        &self,
        audio: &AudioSegment,
        options: &RecognitionOptions,
        stream: bool,
    ) -> Result<RawTranscriptionHttpResponse, StableErrorCode> {
        validate_canonical_audio(audio)?;
        let api_key = self.config.api_key()?;
        let model = self.config.model(options)?;
        let url = self.config.transcription_url()?;
        let encoding_started = Instant::now();
        let encoded = self.encode_upload(audio)?;
        let upload_encoding = encoding_started.elapsed();
        let metadata = encoded.metadata.clone();

        let file_part = multipart::Part::bytes(encoded.bytes)
            .file_name(metadata.filename.clone())
            .mime_str(&metadata.content_type)
            .map_err(|_| StableErrorCode::EncoderFailure)?;

        let mut form = multipart::Form::new()
            .part("file", file_part)
            .text("model", model)
            .text("response_format", "json");

        if stream {
            form = form.text("stream", "true");
        }

        if let Some(language) = self.config.language(options) {
            form = form.text("language", language);
        }

        if let Some(prompt) = self.config.prompt(options) {
            form = form.text("prompt", prompt);
        }

        let response = self
            .client
            .post(url)
            .headers(self.config.header_map()?)
            .bearer_auth(api_key)
            .timeout(self.config.timeout)
            .multipart(form)
            .send()
            .map_err(map_reqwest_error)?;

        let status = response.status();
        let content_type = response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .map(ToOwned::to_owned);
        let retry_after = response
            .headers()
            .get(RETRY_AFTER)
            .and_then(|value| value.to_str().ok())
            .and_then(parse_retry_after);

        Ok(RawTranscriptionHttpResponse {
            status,
            response,
            content_type,
            upload_metadata: metadata,
            upload_encoding,
            retry_after,
        })
    }

    fn send_transcription_request(
        &self,
        audio: &AudioSegment,
        options: &RecognitionOptions,
        stream: bool,
    ) -> Result<TranscriptionHttpResponse, StableErrorCode> {
        let raw = self.send_raw_transcription_request(audio, options, stream)?;
        let body = raw.response.text().map_err(map_reqwest_error)?;

        Ok(TranscriptionHttpResponse {
            status: raw.status,
            body,
            content_type: raw.content_type,
            upload_metadata: raw.upload_metadata,
            upload_encoding: raw.upload_encoding,
            retry_after: raw.retry_after,
        })
    }

    fn transcribe_batch_internal(
        &self,
        audio: &AudioSegment,
        options: &RecognitionOptions,
        reset_diagnostics: bool,
        allow_retries: bool,
    ) -> Result<TranscriptResult, StableErrorCode> {
        if reset_diagnostics {
            self.reset_diagnostics();
        }

        let max_retries = if allow_retries {
            self.config.retry.batch_max_retries
        } else {
            0
        };
        let mut attempt = 0_u8;

        loop {
            match self.transcribe_batch_once(audio, options) {
                Ok(result) => return Ok(result),
                Err(failure) if should_retry(failure.code) && attempt < max_retries => {
                    attempt += 1;
                    let (wait, hinted) = self.retry_wait_for(attempt, &failure);
                    if failure.code == StableErrorCode::ProviderRateLimited {
                        self.record_rate_limit_wait(wait, hinted);
                    }
                    self.record_retry_attempt(attempt, failure.code, wait);
                    sleep_for_retry(wait);
                }
                Err(failure) => return Err(failure.code),
            }
        }
    }

    fn transcribe_batch_once(
        &self,
        audio: &AudioSegment,
        options: &RecognitionOptions,
    ) -> Result<TranscriptResult, ProviderFailure> {
        let started = Instant::now();
        let model = self.config.model(options).map_err(ProviderFailure::from)?;

        let network_started = Instant::now();
        let response = self
            .send_transcription_request(audio, options, false)
            .map_err(ProviderFailure::from)?;
        let network_round_trip = network_started.elapsed();

        if !response.status.is_success() {
            return Err(ProviderFailure {
                code: map_provider_status(response.status, &response.body),
                retry_after: response.retry_after,
            });
        }

        let payload: OpenAiTranscriptionResponse = serde_json::from_str(&response.body)
            .map_err(|_| ProviderFailure::from(StableErrorCode::ProviderIncompatible))?;
        let text = payload
            .text
            .ok_or_else(|| ProviderFailure::from(StableErrorCode::ProviderIncompatible))?;

        Ok(TranscriptResult {
            request_id: RecognitionRequestId(0),
            text,
            language: Some(RecognizedLanguage {
                primary: options.language_preference,
                confidence_millis: None,
            }),
            finality: TranscriptFinality::Final,
            timing: TimingMetrics {
                upload_encoding: Some(response.upload_encoding),
                network_round_trip: Some(network_round_trip),
                total: Some(started.elapsed()),
                ..TimingMetrics::default()
            },
            model: Some(payload.model.unwrap_or(model)),
        })
    }

    fn transcribe_stream_once(
        &self,
        audio: &AudioSegment,
        options: &RecognitionOptions,
        partial: &mut dyn FnMut(TranscriptResult),
    ) -> Result<TranscriptResult, StreamFailure> {
        let started = Instant::now();
        let model = self.config.model(options).map_err(ProviderFailure::from)?;
        let network_started = Instant::now();
        let raw = self
            .send_raw_transcription_request(audio, options, true)
            .map_err(ProviderFailure::from)?;
        let network_round_trip = network_started.elapsed();

        if is_streaming_rejected(raw.status) {
            return Err(StreamFailure::DowngradeToBatch);
        }

        if !raw.status.is_success() {
            let retry_after = raw.retry_after;
            let body = raw.response.text().map_err(map_reqwest_error)?;
            return Err(ProviderFailure {
                code: map_provider_status(raw.status, &body),
                retry_after,
            }
            .into());
        }

        let content_type = raw.content_type.as_deref().unwrap_or_default();
        if !content_type
            .to_ascii_lowercase()
            .contains("text/event-stream")
        {
            rec_log!(
                "downgrade-to-batch: status={} content-type={:?} (provider did not stream SSE)",
                raw.status,
                content_type
            );
            return Err(StreamFailure::DowngradeToBatch);
        }

        let mut state = SseTranscriptState::new(model, options.language_preference, started);
        let upload_encoding = raw.upload_encoding;
        let reader = BufReader::new(raw.response);
        for line in reader.lines() {
            let line = line.map_err(|error| {
                rec_log!("sse line read error: {error}");
                StableErrorCode::StreamingFailed
            })?;
            state.ingest_line(&line, partial)?;
        }
        state.flush_event(partial)?;

        let ordering = state.ordering_diagnostics().clone();
        let delivered_partials = state.delivered_partial_count();
        let result = state.into_final_result(upload_encoding, network_round_trip);
        self.record_ordering_diagnostics(&ordering);

        match result {
            Ok(result) => Ok(result),
            Err(error) if delivered_partials > 0 => {
                rec_log!("final assembly failed after {delivered_partials} partial(s): {error:?}");
                Err(StreamFailure::AfterPartials)
            }
            Err(error) => {
                rec_log!("final assembly failed before any partial: {error:?}");
                Err(StreamFailure::Failed(ProviderFailure::from(error)))
            }
        }
    }

    pub fn transcribe_stream_required(
        &self,
        audio: &AudioSegment,
        options: &RecognitionOptions,
        partial: &mut dyn FnMut(TranscriptResult),
    ) -> Result<TranscriptResult, StableErrorCode> {
        self.reset_diagnostics();
        if !options.partial_transcripts {
            return Err(StableErrorCode::RealtimeUnavailable);
        }

        let max_retries = self.config.retry.sse_max_retries;
        let mut attempt = 0_u8;
        loop {
            match self.transcribe_stream_once(audio, options, partial) {
                Ok(result) => return Ok(result),
                Err(StreamFailure::DowngradeToBatch | StreamFailure::AfterPartials) => {
                    rec_log!(
                        "StreamingFailed: stream could not complete (attempt {attempt}); \
                         the caller may retry over the plain batch path"
                    );
                    return Err(StableErrorCode::StreamingFailed);
                }
                Err(StreamFailure::Failed(failure))
                    if should_retry(failure.code) && attempt < max_retries =>
                {
                    attempt += 1;
                    let (wait, hinted) = self.retry_wait_for(attempt, &failure);
                    if failure.code == StableErrorCode::ProviderRateLimited {
                        self.record_rate_limit_wait(wait, hinted);
                    }
                    self.record_retry_attempt(attempt, failure.code, wait);
                    sleep_for_retry(wait);
                }
                Err(StreamFailure::Failed(failure)) => return Err(failure.code),
            }
        }
    }

    fn retry_wait_for(&self, attempt: u8, failure: &ProviderFailure) -> (Duration, bool) {
        if failure.code == StableErrorCode::ProviderRateLimited {
            if let Some(wait) = failure.retry_after {
                return (wait.min(self.config.retry.max_rate_limit_wait), true);
            }
            return (self.config.retry.default_rate_limit_backoff, false);
        }

        let multiplier = 1_u32.checked_shl((attempt - 1) as u32).unwrap_or(u32::MAX);
        let wait = self
            .config
            .retry
            .initial_backoff
            .saturating_mul(multiplier)
            .min(self.config.retry.max_backoff);
        (wait, false)
    }

    /// Encode the upload payload for the configured encoder, with a per-upload
    /// WAV fallback so a codec problem never hard-fails a session.
    ///
    /// - `WavPcm16` (default): the verified WAV encoder.
    /// - `OggOpus`: try Opus; on any init/encode error fall back to WAV for this
    ///   one upload. The selection itself (whether `OggOpus` is configured) is
    ///   gated upstream by the endpoint capability (`opus_upload_supported`).
    /// - The remaining (unimplemented) compressed slots stay hard-unsupported.
    fn encode_upload(&self, audio: &AudioSegment) -> Result<EncodedUploadPayload, StableErrorCode> {
        match self.config.upload_encoder {
            UploadEncoderKind::WavPcm16 => self.wav_encoder.encode(audio),
            UploadEncoderKind::OggOpus => match self.opus_encoder.encode(audio) {
                Ok(encoded) => Ok(encoded),
                Err(error) => {
                    rec_log!("opus encode failed ({error:?}); falling back to WAV for this upload");
                    self.wav_encoder.encode(audio)
                }
            },
            UploadEncoderKind::WebmOpus
            | UploadEncoderKind::M4aAac
            | UploadEncoderKind::Mp3
            | UploadEncoderKind::ProviderSpecific => Err(StableErrorCode::UnsupportedAudioFormat),
        }
    }
}

impl Default for OpenAiCompatibleEngine {
    fn default() -> Self {
        Self::new(OpenAiCompatibleConfig::default())
            .expect("default OpenAI-compatible config should build a reqwest client")
    }
}

fn realtime_probe_samples(len: usize) -> Vec<i16> {
    let sample_rate = 24_000_f32;
    let frequency = 440_f32;
    (0..len)
        .map(|index| {
            let t = index as f32 / sample_rate;
            ((t * frequency * std::f32::consts::TAU).sin() * 8_000.0) as i16
        })
        .collect()
}

/// A short paused probe clip: tone · silence · tone, in 100 ms frames at 24 kHz.
/// Continuous-streaming models emit deltas during the tones; server-VAD models
/// segment at the silence. Used by the corrected realtime probe to require
/// during-speech streaming rather than mere session acceptance.
fn realtime_paused_probe_clip() -> Vec<Vec<i16>> {
    let tone = realtime_probe_samples(2_400);
    let silence = vec![0_i16; 2_400];
    vec![
        tone.clone(),
        tone.clone(),
        silence.clone(),
        silence,
        tone.clone(),
        tone,
    ]
}

#[derive(Debug)]
struct RawTranscriptionHttpResponse {
    status: StatusCode,
    response: reqwest::blocking::Response,
    content_type: Option<String>,
    upload_metadata: UploadPayloadMetadata,
    upload_encoding: Duration,
    retry_after: Option<Duration>,
}

#[derive(Clone, Debug)]
struct TranscriptionHttpResponse {
    status: StatusCode,
    body: String,
    content_type: Option<String>,
    upload_metadata: UploadPayloadMetadata,
    upload_encoding: Duration,
    retry_after: Option<Duration>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ProviderFailure {
    code: StableErrorCode,
    retry_after: Option<Duration>,
}

impl From<StableErrorCode> for ProviderFailure {
    fn from(code: StableErrorCode) -> Self {
        Self {
            code,
            retry_after: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StreamFailure {
    DowngradeToBatch,
    AfterPartials,
    Failed(ProviderFailure),
}

impl From<ProviderFailure> for StreamFailure {
    fn from(failure: ProviderFailure) -> Self {
        Self::Failed(failure)
    }
}

impl From<StableErrorCode> for StreamFailure {
    fn from(code: StableErrorCode) -> Self {
        Self::Failed(ProviderFailure::from(code))
    }
}

impl SpeechRecognitionEngine for OpenAiCompatibleEngine {
    fn transcribe_batch(
        &self,
        audio: &AudioSegment,
        options: &RecognitionOptions,
    ) -> Result<TranscriptResult, StableErrorCode> {
        self.transcribe_batch_internal(audio, options, true, true)
    }

    fn transcribe_stream(
        &self,
        audio: &AudioSegment,
        options: &RecognitionOptions,
        partial: &mut dyn FnMut(TranscriptResult),
    ) -> Result<TranscriptResult, StableErrorCode> {
        self.reset_diagnostics();

        if !options.partial_transcripts {
            return self.transcribe_batch_internal(audio, options, false, true);
        }

        let max_retries = self.config.retry.sse_max_retries;
        let mut attempt = 0_u8;

        loop {
            match self.transcribe_stream_once(audio, options, partial) {
                Ok(result) => return Ok(result),
                Err(StreamFailure::DowngradeToBatch) => {
                    self.record_streaming_downgrade();
                    return self.transcribe_batch_internal(audio, options, false, true);
                }
                Err(StreamFailure::AfterPartials) => {
                    self.record_batch_recovery();
                    return self.transcribe_batch_internal(audio, options, false, false);
                }
                Err(StreamFailure::Failed(failure))
                    if should_retry(failure.code) && attempt < max_retries =>
                {
                    attempt += 1;
                    let (wait, hinted) = self.retry_wait_for(attempt, &failure);
                    if failure.code == StableErrorCode::ProviderRateLimited {
                        self.record_rate_limit_wait(wait, hinted);
                    }
                    self.record_retry_attempt(attempt, failure.code, wait);
                    sleep_for_retry(wait);
                }
                Err(StreamFailure::Failed(failure)) => return Err(failure.code),
            }
        }
    }
}

impl RealtimeRecognitionEngine for OpenAiCompatibleEngine {
    fn realtime_contract(&self) -> RealtimeRecognitionContract {
        RealtimeRecognitionContract::openai_transcription_v1()
    }

    fn open_realtime_session(
        &self,
        options: &RealtimeRecognitionOptions,
    ) -> Result<Box<dyn RealtimeTranscriptionSession + Send>, StableErrorCode> {
        let _ = self.config.api_key()?;
        if options.realtime_model.trim().is_empty() {
            return Err(StableErrorCode::ConfigurationMissing);
        }
        // When the profile pinned a shape, open the session with it directly
        // instead of trying all shapes every session. Try-all remains as the
        // unknown-shape (probe) fallback.
        let shapes: &[RealtimeSessionShape] = match options.realtime_shape {
            RealtimeShape::None => &REALTIME_SESSION_SHAPES,
            shape => &[RealtimeSessionShape::for_profile_shape(shape)],
        };
        let mut last_error = None;
        for url in self
            .config
            .realtime_url_candidates(&options.realtime_model)?
        {
            for &shape in shapes {
                match self.open_realtime_session_at_url(options, &url, shape) {
                    Ok(session) => return Ok(Box::new(session)),
                    Err(error) => last_error = Some(error),
                }
            }
        }
        Err(last_error.unwrap_or(StableErrorCode::RealtimeUnavailable))
    }
}

impl OpenAiCompatibleEngine {
    fn open_realtime_session_at_url(
        &self,
        options: &RealtimeRecognitionOptions,
        url: &str,
        shape: RealtimeSessionShape,
    ) -> Result<OpenAiRealtimeSession, StableErrorCode> {
        let request = realtime_request_for_url(&self.config, url)?;
        let started = Instant::now();
        let (mut socket, _) = connect(request).map_err(map_tungstenite_error)?;
        configure_socket_deadlines(&mut socket, self.config.timeout);
        if let Err(error) = socket.send(Message::Text(realtime_session_update_json(options, shape)))
        {
            let _ = socket.close(None);
            return Err(map_tungstenite_error(error));
        }

        let mut session = OpenAiRealtimeSession {
            socket,
            diagnostics: RealtimeSessionDiagnostics {
                connection_ready: Some(started.elapsed()),
                manual_commit_used: true,
                ..RealtimeSessionDiagnostics::default()
            },
            opened_at: Instant::now(),
            committed_at: None,
            committed_item: None,
            next_sequence: 1,
            read_timeout: self.config.timeout,
            pending_events: VecDeque::new(),
        };

        match session.poll_event(Duration::from_secs(2)) {
            Ok(Some(RealtimeTranscriptEvent::Closed)) => {
                let _ = session.close();
                return Err(StableErrorCode::RealtimeUnavailable);
            }
            Ok(Some(event)) => {
                session.pending_events.push_back(event);
            }
            Ok(None) => {}
            Err(error) => {
                let _ = session.close();
                return Err(error);
            }
        }

        Ok(session)
    }
}

#[cfg(test)]
fn realtime_request(
    config: &OpenAiCompatibleConfig,
) -> Result<tungstenite::handshake::client::Request, StableErrorCode> {
    let url = config.realtime_url()?;
    realtime_request_for_url(config, &url)
}

fn realtime_request_for_url(
    config: &OpenAiCompatibleConfig,
    url: &str,
) -> Result<tungstenite::handshake::client::Request, StableErrorCode> {
    let mut request = url
        .into_client_request()
        .map_err(|_| StableErrorCode::ConfigurationMissing)?;
    let api_key = config.api_key()?;
    let headers = request.headers_mut();
    headers.insert(
        "authorization",
        format!("Bearer {api_key}")
            .parse()
            .map_err(|_| StableErrorCode::ConfigurationMissing)?,
    );
    for (name, value) in &config.headers {
        if name.eq_ignore_ascii_case("openai-beta") {
            continue;
        }
        let name = tungstenite::http::header::HeaderName::from_bytes(name.as_bytes())
            .map_err(|_| StableErrorCode::ConfigurationMissing)?;
        let value = tungstenite::http::HeaderValue::from_str(value)
            .map_err(|_| StableErrorCode::ConfigurationMissing)?;
        headers.insert(name, value);
    }
    Ok(request)
}

struct OpenAiRealtimeSession {
    socket: WebSocket<MaybeTlsStream<TcpStream>>,
    diagnostics: RealtimeSessionDiagnostics,
    opened_at: Instant,
    committed_at: Option<Instant>,
    committed_item: Option<String>,
    next_sequence: u64,
    read_timeout: Duration,
    pending_events: VecDeque<RealtimeTranscriptEvent>,
}

impl RealtimeTranscriptionSession for OpenAiRealtimeSession {
    fn append_audio(
        &mut self,
        frame: nyvox_core::engine::RealtimeAudioFrame,
    ) -> Result<(), StableErrorCode> {
        if frame.format.sample_rate_hz != 24_000 || frame.format.channels != 1 {
            return Err(StableErrorCode::UnsupportedAudioFormat);
        }
        let mut bytes = Vec::with_capacity(frame.pcm_i16.len() * 2);
        for sample in frame.pcm_i16 {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        let audio = base64::engine::general_purpose::STANDARD.encode(bytes);
        self.socket
            .send(Message::Text(
                json!({
                    "type": "input_audio_buffer.append",
                    "audio": audio
                })
                .to_string(),
            ))
            .map_err(map_tungstenite_error)?;
        self.diagnostics.appended_frames += 1;
        if self.diagnostics.first_audio_append.is_none() {
            self.diagnostics.first_audio_append = Some(self.opened_at.elapsed());
        }
        Ok(())
    }

    fn commit(&mut self) -> Result<(), StableErrorCode> {
        self.socket
            .send(Message::Text(
                json!({ "type": "input_audio_buffer.commit" }).to_string(),
            ))
            .map_err(map_tungstenite_error)?;
        self.committed_at = Some(Instant::now());
        self.diagnostics.manual_commit_used = true;
        Ok(())
    }

    fn poll_event(
        &mut self,
        timeout: Duration,
    ) -> Result<Option<RealtimeTranscriptEvent>, StableErrorCode> {
        self.read_one_event(timeout, true)
    }

    fn next_event(&mut self) -> Result<Option<RealtimeTranscriptEvent>, StableErrorCode> {
        self.read_one_event(self.read_timeout, false)
    }

    fn close(&mut self) -> Result<(), StableErrorCode> {
        self.socket.close(None).map_err(map_tungstenite_error)
    }

    fn diagnostics(&self) -> RealtimeSessionDiagnostics {
        self.diagnostics.clone()
    }
}

impl OpenAiRealtimeSession {
    fn read_one_event(
        &mut self,
        timeout: Duration,
        timeout_is_empty: bool,
    ) -> Result<Option<RealtimeTranscriptEvent>, StableErrorCode> {
        if let Some(event) = self.pending_events.pop_front() {
            return Ok(Some(event));
        }
        if timeout_is_empty && timeout.is_zero() {
            set_socket_nonblocking(&mut self.socket, true)?;
            let result = self.read_one_event_from_socket(true);
            let restore_result = set_socket_nonblocking(&mut self.socket, false);
            return match (result, restore_result) {
                (Ok(event), Ok(())) => Ok(event),
                (Err(code), _) => Err(code),
                (Ok(_), Err(code)) => Err(code),
            };
        }

        configure_socket_read_timeout(&mut self.socket, timeout);
        self.read_one_event_from_socket(timeout_is_empty)
    }

    fn read_one_event_from_socket(
        &mut self,
        timeout_is_empty: bool,
    ) -> Result<Option<RealtimeTranscriptEvent>, StableErrorCode> {
        loop {
            let message = match self.socket.read() {
                Ok(message) => message,
                Err(tungstenite::Error::Io(error))
                    if timeout_is_empty
                        && matches!(
                            error.kind(),
                            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                        ) =>
                {
                    return Ok(None)
                }
                Err(error) => return Err(map_tungstenite_error(error)),
            };
            let text = match message {
                Message::Text(text) => text,
                Message::Binary(_) | Message::Ping(_) | Message::Pong(_) | Message::Frame(_) => {
                    continue
                }
                Message::Close(_) => return Ok(Some(RealtimeTranscriptEvent::Closed)),
            };
            if let Some(event) = parse_realtime_event(&text, self)? {
                return Ok(Some(event));
            }
        }
    }
}

fn set_socket_nonblocking(
    socket: &mut WebSocket<MaybeTlsStream<TcpStream>>,
    nonblocking: bool,
) -> Result<(), StableErrorCode> {
    match socket.get_mut() {
        MaybeTlsStream::Plain(stream) => stream
            .set_nonblocking(nonblocking)
            .map_err(|_| StableErrorCode::NetworkUnreachable),
        MaybeTlsStream::Rustls(stream) => stream
            .sock
            .set_nonblocking(nonblocking)
            .map_err(|_| StableErrorCode::NetworkUnreachable),
        _ => Ok(()),
    }
}

fn configure_socket_deadlines(
    socket: &mut WebSocket<MaybeTlsStream<TcpStream>>,
    timeout: Duration,
) {
    configure_socket_read_timeout(socket, timeout);
    configure_socket_write_timeout(socket, timeout);
}

fn configure_socket_read_timeout(
    socket: &mut WebSocket<MaybeTlsStream<TcpStream>>,
    timeout: Duration,
) {
    match socket.get_mut() {
        MaybeTlsStream::Plain(stream) => {
            let _ = stream.set_read_timeout(Some(timeout));
        }
        MaybeTlsStream::Rustls(stream) => {
            let _ = stream.sock.set_read_timeout(Some(timeout));
        }
        _ => {}
    }
}

fn configure_socket_write_timeout(
    socket: &mut WebSocket<MaybeTlsStream<TcpStream>>,
    timeout: Duration,
) {
    match socket.get_mut() {
        MaybeTlsStream::Plain(stream) => {
            let _ = stream.set_write_timeout(Some(timeout));
        }
        MaybeTlsStream::Rustls(stream) => {
            let _ = stream.sock.set_write_timeout(Some(timeout));
        }
        _ => {}
    }
}

fn realtime_session_update_json(
    options: &RealtimeRecognitionOptions,
    shape: RealtimeSessionShape,
) -> String {
    let mut transcription = json!({
        "model": options.realtime_model,
        "language": language_preference_code(options.language_preference),
    });
    match shape {
        RealtimeSessionShape::ServerVad => {
            // server-vad can carry a transcription prompt: send the saved prompt
            // combined with the optional active-title context fragment.
            if let Some(prompt) = nyvox_core::context::combine_recognition_prompt(
                options.prompt.as_deref(),
                options.context_title_prompt.as_deref(),
            ) {
                transcription["prompt"] = json!(prompt);
            }
        }
        // continuous / manual-low-delay reject prompt fields → never include the
        // saved prompt or the active-title context here.
        RealtimeSessionShape::ManualCommit => {}
        RealtimeSessionShape::ManualCommitLowDelay => {
            transcription["delay"] = json!("low");
        }
    }

    json!({
        "type": "session.update",
        "session": {
            "type": "transcription",
            "audio": {
                "input": {
                    "format": {
                        "type": "audio/pcm",
                        "rate": 24000
                    },
                    "transcription": transcription,
                    "turn_detection": realtime_turn_detection_json(shape)
                }
            }
        }
    })
    .to_string()
}

fn realtime_turn_detection_json(shape: RealtimeSessionShape) -> serde_json::Value {
    match shape {
        RealtimeSessionShape::ServerVad => json!({
            "type": "server_vad",
            "silence_duration_ms": 500,
            "prefix_padding_ms": 300,
            "threshold": 0.5
        }),
        RealtimeSessionShape::ManualCommit | RealtimeSessionShape::ManualCommitLowDelay => {
            serde_json::Value::Null
        }
    }
}

fn parse_realtime_event(
    text: &str,
    session: &mut OpenAiRealtimeSession,
) -> Result<Option<RealtimeTranscriptEvent>, StableErrorCode> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|_| StableErrorCode::RealtimeProtocolError)?;
    parse_realtime_event_value(
        &value,
        &mut session.committed_item,
        &mut session.diagnostics,
        session.opened_at,
        session.committed_at,
        &mut session.next_sequence,
    )
}

fn parse_realtime_event_value(
    value: &serde_json::Value,
    committed_item: &mut Option<String>,
    diagnostics: &mut RealtimeSessionDiagnostics,
    opened_at: Instant,
    committed_at: Option<Instant>,
    next_sequence: &mut u64,
) -> Result<Option<RealtimeTranscriptEvent>, StableErrorCode> {
    let event_type = value
        .get("type")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    match event_type {
        "session.created" | "session.updated" | "transcription_session.created" => {
            let session_id = value
                .get("session")
                .and_then(|session| session.get("id"))
                .and_then(serde_json::Value::as_str)
                .or_else(|| value.get("id").and_then(serde_json::Value::as_str))
                .unwrap_or("realtime-session")
                .to_owned();
            Ok(Some(RealtimeTranscriptEvent::Ready { session_id }))
        }
        "input_audio_buffer.committed" => {
            let item_id = value
                .get("item_id")
                .and_then(serde_json::Value::as_str)
                .ok_or(StableErrorCode::RealtimeProtocolError)?
                .to_owned();
            *committed_item = Some(item_id.clone());
            diagnostics.committed_segments += 1;
            if let Some(committed_at) = committed_at {
                diagnostics.commit_to_committed = Some(committed_at.elapsed());
            }
            Ok(Some(RealtimeTranscriptEvent::Committed { item_id }))
        }
        "conversation.item.input_audio_transcription.delta" => {
            let item_id = value
                .get("item_id")
                .and_then(serde_json::Value::as_str)
                .map(ToOwned::to_owned);
            let text = value
                .get("delta")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned();
            if diagnostics.first_delta.is_none() {
                diagnostics.first_delta = Some(opened_at.elapsed());
            }
            let sequence = *next_sequence;
            *next_sequence += 1;
            Ok(Some(RealtimeTranscriptEvent::Delta {
                item_id,
                text,
                sequence,
            }))
        }
        "conversation.item.input_audio_transcription.completed" => {
            let item_id = value
                .get("item_id")
                .and_then(serde_json::Value::as_str)
                .map(ToOwned::to_owned);
            let transcript = value
                .get("transcript")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned();
            if item_id.is_some() && item_id == *committed_item {
                diagnostics.item_id_matched = true;
            }
            diagnostics.completed_segments += 1;
            if let Some(committed_at) = committed_at {
                diagnostics.committed_to_final = Some(committed_at.elapsed());
            }
            Ok(Some(RealtimeTranscriptEvent::Completed {
                item_id,
                transcript,
            }))
        }
        "conversation.item.input_audio_transcription.failed" => {
            Err(StableErrorCode::RealtimeProtocolError)
        }
        "error" => Err(map_realtime_error_event(value)),
        _ => Ok(None),
    }
}

fn map_realtime_error_event(value: &serde_json::Value) -> StableErrorCode {
    let error = value.get("error").unwrap_or(value);
    let mut text = String::new();
    for key in ["code", "message", "type"] {
        if let Some(value) = error.get(key).and_then(serde_json::Value::as_str) {
            text.push_str(value);
            text.push(' ');
        }
    }
    let text = text.to_ascii_lowercase();
    if text.contains("rate_limit") || text.contains("rate limit") {
        StableErrorCode::ProviderRateLimited
    } else if text.contains("quota") {
        StableErrorCode::ProviderQuotaExhausted
    } else if text.contains("auth")
        || text.contains("unauthorized")
        || text.contains("forbidden")
        || text.contains("api key")
    {
        StableErrorCode::ProviderAuthFailed
    } else if text.contains("timeout") {
        StableErrorCode::RecognitionTimeout
    } else if text.contains("unsupported")
        || text.contains("incompatible")
        || text.contains("invalid_request")
    {
        StableErrorCode::RealtimeUnavailable
    } else {
        StableErrorCode::RealtimeProtocolError
    }
}

fn language_preference_code(language: LanguagePreference) -> Option<&'static str> {
    match language {
        LanguagePreference::TraditionalChinese
        | LanguagePreference::MixedTraditionalChineseEnglish => Some("zh"),
        LanguagePreference::English => Some("en"),
        LanguagePreference::Auto => None,
    }
}

fn map_tungstenite_error(error: tungstenite::Error) -> StableErrorCode {
    match error {
        tungstenite::Error::ConnectionClosed
        | tungstenite::Error::AlreadyClosed
        | tungstenite::Error::Io(_) => StableErrorCode::NetworkUnreachable,
        tungstenite::Error::Http(response) => map_provider_status(response.status(), ""),
        tungstenite::Error::Protocol(_) | tungstenite::Error::Utf8 => {
            StableErrorCode::RealtimeProtocolError
        }
        _ => StableErrorCode::RealtimeUnavailable,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WavPcm16UploadEncoder;

/// Peak-normalization target for the uploaded file (~-3 dBFS), the gain ceiling
/// (so a quiet take is lifted without blowing up background noise), and the floor
/// below which a segment is treated as silence and left untouched.
const UPLOAD_TARGET_PEAK: f32 = 0.71 * i16::MAX as f32;
const UPLOAD_MAX_GAIN: f32 = 8.0;
const UPLOAD_SILENCE_PEAK: u16 = 64;

/// Lift a quiet segment toward [`UPLOAD_TARGET_PEAK`] before upload so low input
/// volume still transcribes well. Peak-based with a gain ceiling, so it never
/// clips and never amplifies a silent/near-silent buffer. Returns `None` when no
/// change is needed (already loud enough, or essentially silent).
fn peak_normalized(pcm: &[i16]) -> Option<Vec<i16>> {
    let peak = pcm.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
    if peak < UPLOAD_SILENCE_PEAK || peak as f32 >= UPLOAD_TARGET_PEAK {
        return None;
    }
    let gain = (UPLOAD_TARGET_PEAK / peak as f32).min(UPLOAD_MAX_GAIN);
    if gain <= 1.0 {
        return None;
    }
    rec_log!("upload gain x{gain:.2} (peak {peak} -> ~{UPLOAD_TARGET_PEAK:.0})");
    Some(
        pcm.iter()
            .map(|&s| {
                (s as f32 * gain)
                    .round()
                    .clamp(i16::MIN as f32, i16::MAX as f32) as i16
            })
            .collect(),
    )
}

impl UploadAudioEncoder for WavPcm16UploadEncoder {
    fn encode(&self, audio: &AudioSegment) -> Result<EncodedUploadPayload, StableErrorCode> {
        validate_canonical_audio(audio)?;

        // Auto-lift low-volume takes before writing the file that gets uploaded.
        let normalized = peak_normalized(&audio.pcm_i16);
        let samples: &[i16] = normalized.as_deref().unwrap_or(&audio.pcm_i16);

        let data_bytes = std::mem::size_of_val(samples);
        let riff_size = 36usize
            .checked_add(data_bytes)
            .ok_or(StableErrorCode::EncoderFailure)?;
        let riff_size = u32::try_from(riff_size).map_err(|_| StableErrorCode::EncoderFailure)?;
        let data_size = u32::try_from(data_bytes).map_err(|_| StableErrorCode::EncoderFailure)?;

        let mut bytes = Vec::with_capacity(44 + data_bytes);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&riff_size.to_le_bytes());
        bytes.extend_from_slice(b"WAVE");
        bytes.extend_from_slice(b"fmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&AudioSegment::CANONICAL_CHANNELS.to_le_bytes());
        bytes.extend_from_slice(&AudioSegment::CANONICAL_SAMPLE_RATE_HZ.to_le_bytes());
        let byte_rate = AudioSegment::CANONICAL_SAMPLE_RATE_HZ
            * AudioSegment::CANONICAL_CHANNELS as u32
            * std::mem::size_of::<i16>() as u32;
        bytes.extend_from_slice(&byte_rate.to_le_bytes());
        let block_align = AudioSegment::CANONICAL_CHANNELS * std::mem::size_of::<i16>() as u16;
        bytes.extend_from_slice(&block_align.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_size.to_le_bytes());
        for sample in samples {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }

        let encoded_size_bytes = bytes.len() as u64;
        Ok(EncodedUploadPayload {
            bytes,
            metadata: UploadPayloadMetadata {
                encoder: UploadEncoderKind::WavPcm16,
                content_type: "audio/wav".to_owned(),
                filename: format!("nyvox-segment-{}.wav", audio.id.0),
                extension: "wav".to_owned(),
                encoded_size_bytes,
                duration: audio.duration,
                codec: "pcm_s16le".to_owned(),
                container: "wav".to_owned(),
            },
        })
    }
}

// ---------------------------------------------------------------------------
// Ogg/Opus upload encoder
// ---------------------------------------------------------------------------

/// Target VBR bitrate for speech upload encoding. Opus is transparent for ASR
/// well below this; kept as a named constant so it can move if a regression
/// appears (design.md leaves 24 vs 32 kbps as a tuning knob — 32 kbps chosen for
/// multilingual dictation headroom).
const OPUS_UPLOAD_BITRATE_BPS: i32 = 32_000;
/// 20 ms Opus frame at the 16 kHz input rate = 320 samples/frame.
const OPUS_FRAME_SAMPLES_16K: usize = (AudioSegment::CANONICAL_SAMPLE_RATE_HZ as usize / 1000) * 20;
/// Opus's internal/decoder timeline is always 48 kHz; granule positions and the
/// `OpusHead` pre-skip are expressed there. 48000 / 16000 = 3 ticks per input
/// sample.
const OPUS_TIMEBASE_HZ: u64 = 48_000;
const OPUS_GRANULE_PER_INPUT_SAMPLE: u64 =
    OPUS_TIMEBASE_HZ / AudioSegment::CANONICAL_SAMPLE_RATE_HZ as u64;
/// Worst-case Opus packet size for a single 20 ms mono frame (well above the
/// ~80 bytes a 32 kbps VBR frame produces).
const OPUS_MAX_PACKET_BYTES: usize = 4_000;
const OPUS_VENDOR_STRING: &str = "nyvox-opus";

/// Ogg-muxed Opus upload encoder (16 kHz mono i16 → `.ogg`, `audio/ogg`). Owns
/// all codec headers and timing math itself: the pure-Rust `ogg` muxer is
/// container-level only and not Opus-aware. libopus is vendored + statically
/// linked (no end-user install). Any init/encode failure is surfaced to the
/// caller as an error so the upload path can fall back to WAV per-upload.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OggOpusUploadEncoder;

impl UploadAudioEncoder for OggOpusUploadEncoder {
    fn encode(&self, audio: &AudioSegment) -> Result<EncodedUploadPayload, StableErrorCode> {
        validate_canonical_audio(audio)?;

        // Auto-lift low-volume takes before encoding (same pre-upload step the WAV
        // path runs), then encode the normalized samples.
        let normalized = peak_normalized(&audio.pcm_i16);
        let samples: &[i16] = normalized.as_deref().unwrap_or(&audio.pcm_i16);

        let bytes = encode_ogg_opus(samples)?;
        let encoded_size_bytes = bytes.len() as u64;

        Ok(EncodedUploadPayload {
            bytes,
            metadata: UploadPayloadMetadata {
                encoder: UploadEncoderKind::OggOpus,
                content_type: "audio/ogg".to_owned(),
                filename: format!("nyvox-segment-{}.ogg", audio.id.0),
                extension: "ogg".to_owned(),
                encoded_size_bytes,
                duration: audio.duration,
                codec: "opus".to_owned(),
                container: "ogg".to_owned(),
            },
        })
    }
}

/// RAII wrapper around a libopus encoder so it is always destroyed, even on the
/// early-return error paths.
struct OpusEncoderHandle {
    raw: *mut libopus_sys::OpusEncoder,
}

impl OpusEncoderHandle {
    /// Create a 16 kHz mono VOIP encoder, VBR, at [`OPUS_UPLOAD_BITRATE_BPS`].
    fn new() -> Result<Self, StableErrorCode> {
        let mut error = 0_i32;
        // SAFETY: standard libopus create; `error` is written by the call and the
        // returned pointer is checked before use.
        let raw = unsafe {
            libopus_sys::opus_encoder_create(
                AudioSegment::CANONICAL_SAMPLE_RATE_HZ as i32,
                AudioSegment::CANONICAL_CHANNELS as i32,
                libopus_sys::OPUS_APPLICATION_VOIP as i32,
                &mut error as *mut i32,
            )
        };
        if raw.is_null() || error != libopus_sys::OPUS_OK as i32 {
            return Err(StableErrorCode::EncoderFailure);
        }
        let handle = Self { raw };
        // SAFETY: variadic CTLs on a valid encoder; each argument matches the
        // request's documented type (opus_int32).
        let configured = unsafe {
            let bitrate = libopus_sys::opus_encoder_ctl(
                handle.raw,
                libopus_sys::OPUS_SET_BITRATE_REQUEST as i32,
                OPUS_UPLOAD_BITRATE_BPS,
            );
            let vbr = libopus_sys::opus_encoder_ctl(
                handle.raw,
                libopus_sys::OPUS_SET_VBR_REQUEST as i32,
                1_i32,
            );
            let signal = libopus_sys::opus_encoder_ctl(
                handle.raw,
                libopus_sys::OPUS_SET_SIGNAL_REQUEST as i32,
                libopus_sys::OPUS_SIGNAL_VOICE as i32,
            );
            bitrate == libopus_sys::OPUS_OK as i32
                && vbr == libopus_sys::OPUS_OK as i32
                && signal == libopus_sys::OPUS_OK as i32
        };
        if !configured {
            return Err(StableErrorCode::EncoderFailure);
        }
        Ok(handle)
    }

    /// The `OpusHead` pre-skip on the 48 kHz Opus timeline.
    ///
    /// `OPUS_GET_LOOKAHEAD` returns the encoder's algorithmic delay in samples at
    /// the encoder's *input* rate (libopus computes it as `Fs/400 +
    /// delay_compensation`, both scaled by the input `Fs`), but RFC 7845 requires
    /// the `OpusHead` pre-skip field in 48 kHz samples. So the input-rate lookahead
    /// is converted to the 48 kHz timeline (`×3` for our 16 kHz input) before it is
    /// written to the header and used in the granule-position math.
    fn pre_skip_48k(&self) -> Result<u16, StableErrorCode> {
        let mut lookahead = 0_i32;
        // SAFETY: GET CTL on a valid encoder, writing through a valid pointer.
        let result = unsafe {
            libopus_sys::opus_encoder_ctl(
                self.raw,
                libopus_sys::OPUS_GET_LOOKAHEAD_REQUEST as i32,
                &mut lookahead as *mut i32,
            )
        };
        if result != libopus_sys::OPUS_OK as i32 || lookahead < 0 {
            return Err(StableErrorCode::EncoderFailure);
        }
        let pre_skip_48k = lookahead as u64 * OPUS_GRANULE_PER_INPUT_SAMPLE;
        u16::try_from(pre_skip_48k).map_err(|_| StableErrorCode::EncoderFailure)
    }

    /// Encode one 20 ms frame (`OPUS_FRAME_SAMPLES_16K` samples) into a packet.
    fn encode_frame(&self, frame: &[i16]) -> Result<Vec<u8>, StableErrorCode> {
        let mut packet = vec![0_u8; OPUS_MAX_PACKET_BYTES];
        // SAFETY: `frame` has exactly `frame_size` samples; `packet` has capacity
        // `max_data_bytes`; both pointers are valid for the call's duration.
        let written = unsafe {
            libopus_sys::opus_encode(
                self.raw,
                frame.as_ptr(),
                OPUS_FRAME_SAMPLES_16K as i32,
                packet.as_mut_ptr(),
                packet.len() as i32,
            )
        };
        if written < 0 {
            return Err(StableErrorCode::EncoderFailure);
        }
        packet.truncate(written as usize);
        Ok(packet)
    }
}

impl Drop for OpusEncoderHandle {
    fn drop(&mut self) {
        // SAFETY: `raw` was produced by `opus_encoder_create` and is freed once.
        unsafe { libopus_sys::opus_encoder_destroy(self.raw) };
    }
}

/// Build the `OpusHead` identification header (RFC 7845 §5.1). Channel count 1,
/// the *original* input sample rate (16000), and the encoder pre-skip on the
/// 48 kHz timeline; mapping family 0 (mono/stereo).
fn opus_head(pre_skip: u16) -> Vec<u8> {
    let mut head = Vec::with_capacity(19);
    head.extend_from_slice(b"OpusHead");
    head.push(1); // version
    head.push(AudioSegment::CANONICAL_CHANNELS as u8); // channel count
    head.extend_from_slice(&pre_skip.to_le_bytes()); // pre-skip (48 kHz samples)
    head.extend_from_slice(&AudioSegment::CANONICAL_SAMPLE_RATE_HZ.to_le_bytes()); // input rate
    head.extend_from_slice(&0_i16.to_le_bytes()); // output gain
    head.push(0); // channel mapping family 0
    head
}

/// Build the `OpusTags` comment header (RFC 7845 §5.2): vendor string + zero
/// user comments.
fn opus_tags() -> Vec<u8> {
    let vendor = OPUS_VENDOR_STRING.as_bytes();
    let mut tags = Vec::with_capacity(8 + 4 + vendor.len() + 4);
    tags.extend_from_slice(b"OpusTags");
    tags.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
    tags.extend_from_slice(vendor);
    tags.extend_from_slice(&0_u32.to_le_bytes()); // user comment list length
    tags
}

/// Encode 16 kHz mono i16 to a self-contained Ogg/Opus byte stream. Owns the
/// `OpusHead`/`OpusTags` headers and all granule-position math (on Opus's 48 kHz
/// timeline) so the resulting file has the correct duration and end-trim — the
/// `ogg` muxer is container-only and never touches the codec timing.
fn encode_ogg_opus(samples: &[i16]) -> Result<Vec<u8>, StableErrorCode> {
    use ogg::writing::{PacketWriteEndInfo, PacketWriter};

    let encoder = OpusEncoderHandle::new()?;
    let pre_skip = encoder.pre_skip_48k()?;

    let serial: u32 = 0x6E_79_76_78; // "nyvx"
    let mut output = Vec::new();
    let mut writer = PacketWriter::new(&mut output);

    // Each header occupies its own page (RFC 7845): OpusHead first, OpusTags
    // second. Their granule positions are 0.
    writer
        .write_packet(opus_head(pre_skip), serial, PacketWriteEndInfo::EndPage, 0)
        .map_err(|_| StableErrorCode::EncoderFailure)?;
    writer
        .write_packet(opus_tags(), serial, PacketWriteEndInfo::EndPage, 0)
        .map_err(|_| StableErrorCode::EncoderFailure)?;

    // Total decoded length on the 48 kHz timeline, including the pre-skip that the
    // decoder trims off the front. The final packet's granule position carries
    // this so the decoder knows exactly how many samples to keep (end-trim).
    let total_input_samples = samples.len() as u64;
    let final_granule = total_input_samples * OPUS_GRANULE_PER_INPUT_SAMPLE + pre_skip as u64;

    // Encode in 20 ms frames; the last frame is zero-padded to a full frame so
    // libopus always sees a valid frame size, and the end-trim from the final
    // granule position discards the padding on decode.
    let mut frame = [0_i16; OPUS_FRAME_SAMPLES_16K];
    let mut encoded_input_samples: u64 = 0;
    let mut chunks = samples.chunks(OPUS_FRAME_SAMPLES_16K).peekable();
    if chunks.peek().is_none() {
        // No audio at all: still emit a valid (empty) stream by force-ending the
        // tags page as the end of stream.
        writer
            .write_packet(
                Vec::new(),
                serial,
                PacketWriteEndInfo::EndStream,
                pre_skip as u64,
            )
            .map_err(|_| StableErrorCode::EncoderFailure)?;
        return Ok(output);
    }

    while let Some(chunk) = chunks.next() {
        let is_last = chunks.peek().is_none();
        frame[..chunk.len()].copy_from_slice(chunk);
        for sample in frame.iter_mut().skip(chunk.len()) {
            *sample = 0;
        }
        let packet = encoder.encode_frame(&frame)?;

        // Granule position is the count of 48 kHz samples decodable up to and
        // including this packet, measured on the same timeline as `pre_skip`. The
        // final packet reports the exact end-trimmed total.
        encoded_input_samples += OPUS_FRAME_SAMPLES_16K as u64;
        let granule = if is_last {
            final_granule
        } else {
            encoded_input_samples * OPUS_GRANULE_PER_INPUT_SAMPLE + pre_skip as u64
        };
        let end_info = if is_last {
            PacketWriteEndInfo::EndStream
        } else {
            PacketWriteEndInfo::NormalPacket
        };
        writer
            .write_packet(packet, serial, end_info, granule)
            .map_err(|_| StableErrorCode::EncoderFailure)?;
    }

    Ok(output)
}

#[derive(Debug, Deserialize)]
struct OpenAiTranscriptionResponse {
    text: Option<String>,
    model: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OpenAiModelsResponse {
    #[serde(default)]
    data: Vec<OpenAiModelEntry>,
}

#[derive(Debug, Deserialize)]
struct OpenAiModelEntry {
    id: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct SseOrderingDiagnostics {
    partial_deltas_dropped: u64,
    events_after_completed_ignored: u64,
}

#[derive(Debug)]
struct SseTranscriptState {
    model: String,
    language_preference: LanguagePreference,
    started: Instant,
    current_event: Option<String>,
    data_lines: Vec<String>,
    accumulated_text: String,
    final_text: Option<String>,
    completed: bool,
    next_sequence: u64,
    last_upstream_sequence: Option<u64>,
    delivered_partial_count: u64,
    first_delta_latency: Option<Duration>,
    ordering_diagnostics: SseOrderingDiagnostics,
}

impl SseTranscriptState {
    fn new(model: String, language_preference: LanguagePreference, started: Instant) -> Self {
        Self {
            model,
            language_preference,
            started,
            current_event: None,
            data_lines: Vec::new(),
            accumulated_text: String::new(),
            final_text: None,
            completed: false,
            next_sequence: 1,
            last_upstream_sequence: None,
            delivered_partial_count: 0,
            first_delta_latency: None,
            ordering_diagnostics: SseOrderingDiagnostics::default(),
        }
    }

    fn ingest_line(
        &mut self,
        line: &str,
        partial: &mut dyn FnMut(TranscriptResult),
    ) -> Result<(), StableErrorCode> {
        if line.is_empty() {
            return self.flush_event(partial);
        }

        if let Some(event) = line.strip_prefix("event:") {
            self.current_event = Some(event.trim().to_owned());
        } else if let Some(data) = line.strip_prefix("data:") {
            self.data_lines.push(data.trim_start().to_owned());
        }

        Ok(())
    }

    fn flush_event(
        &mut self,
        partial: &mut dyn FnMut(TranscriptResult),
    ) -> Result<(), StableErrorCode> {
        let event = self.current_event.take().unwrap_or_default();
        let data = std::mem::take(&mut self.data_lines).join("\n");
        if data.is_empty() {
            return Ok(());
        }

        if data.trim() == "[DONE]" {
            self.completed = true;
            return Ok(());
        }

        // OpenAI's /v1/audio/transcriptions SSE sends only `data:` lines and puts
        // the event type inside the JSON ("type"), not in `event:` lines. Fall back
        // to the JSON type when no `event:` line was present so deltas/done are
        // actually parsed (otherwise every stream completed with empty text).
        let event = if event.is_empty() {
            sse_event_type(&data).unwrap_or_default()
        } else {
            event
        };

        if event == "transcript.text.delta" {
            if self.completed {
                self.ordering_diagnostics.events_after_completed_ignored += 1;
                return Ok(());
            }

            let sse_event = extract_sse_text_event(&data)?;
            if let Some(upstream_sequence) = sse_event.upstream_sequence {
                if self
                    .last_upstream_sequence
                    .is_some_and(|last_sequence| upstream_sequence <= last_sequence)
                {
                    self.ordering_diagnostics.partial_deltas_dropped += 1;
                    return Ok(());
                }
                self.last_upstream_sequence = Some(upstream_sequence);
            }

            if !sse_event.text.is_empty() {
                if self.first_delta_latency.is_none() {
                    self.first_delta_latency = Some(self.started.elapsed());
                }
                let sequence = self.next_sequence;
                self.next_sequence += 1;
                self.delivered_partial_count += 1;
                self.accumulated_text.push_str(&sse_event.text);
                partial(TranscriptResult {
                    request_id: RecognitionRequestId(0),
                    text: sse_event.text,
                    language: Some(RecognizedLanguage {
                        primary: self.language_preference,
                        confidence_millis: None,
                    }),
                    finality: TranscriptFinality::Partial { sequence },
                    timing: TimingMetrics {
                        first_delta_latency: self.first_delta_latency,
                        ..TimingMetrics::default()
                    },
                    model: Some(self.model.clone()),
                });
            }
        } else if event == "transcript.text.done" {
            if self.completed {
                self.ordering_diagnostics.events_after_completed_ignored += 1;
                return Ok(());
            }

            let sse_event = extract_sse_text_event(&data)?;
            self.final_text = Some(if sse_event.text.is_empty() {
                self.accumulated_text.clone()
            } else {
                sse_event.text
            });
            self.completed = true;
        }

        Ok(())
    }

    fn ordering_diagnostics(&self) -> &SseOrderingDiagnostics {
        &self.ordering_diagnostics
    }

    fn delivered_partial_count(&self) -> u64 {
        self.delivered_partial_count
    }

    fn into_final_result(
        self,
        upload_encoding: Duration,
        network_round_trip: Duration,
    ) -> Result<TranscriptResult, StableErrorCode> {
        if !self.completed {
            rec_log!(
                "incomplete stream: no completion event (final_text={}, accumulated={} chars, deltas={})",
                self.final_text.is_some(),
                self.accumulated_text.len(),
                self.delivered_partial_count
            );
            return Err(StableErrorCode::StreamingFailed);
        }

        let text = self.final_text.unwrap_or(self.accumulated_text);
        if text.is_empty() {
            rec_log!("empty final transcript after completion event");
            return Err(StableErrorCode::StreamingFailed);
        }

        Ok(TranscriptResult {
            request_id: RecognitionRequestId(0),
            text,
            language: Some(RecognizedLanguage {
                primary: self.language_preference,
                confidence_millis: None,
            }),
            finality: TranscriptFinality::Final,
            timing: TimingMetrics {
                upload_encoding: Some(upload_encoding),
                network_round_trip: Some(network_round_trip),
                first_delta_latency: self.first_delta_latency,
                total: Some(self.started.elapsed()),
                ..TimingMetrics::default()
            },
            model: Some(self.model),
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct SseTextEvent {
    text: String,
    upstream_sequence: Option<u64>,
}

/// The event type carried inside an OpenAI transcription SSE `data:` JSON
/// payload (e.g. `transcript.text.delta` / `transcript.text.done`), used when the
/// stream omits `event:` lines (which OpenAI's transcription endpoint does).
fn sse_event_type(data: &str) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(data.trim())
        .ok()?
        .get("type")?
        .as_str()
        .map(str::to_owned)
}

fn extract_sse_text_event(data: &str) -> Result<SseTextEvent, StableErrorCode> {
    let trimmed = data.trim();
    if trimmed.is_empty() {
        return Ok(SseTextEvent::default());
    }

    if let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) {
        let text = ["text", "delta", "transcript"]
            .into_iter()
            .find_map(|key| value.get(key).and_then(serde_json::Value::as_str))
            .unwrap_or_default()
            .to_owned();
        let upstream_sequence = ["sequence", "seq", "index"]
            .into_iter()
            .find_map(|key| value.get(key).and_then(serde_json::Value::as_u64));
        return Ok(SseTextEvent {
            text,
            upstream_sequence,
        });
    }

    Ok(SseTextEvent {
        text: trimmed.to_owned(),
        upstream_sequence: None,
    })
}

fn is_streaming_rejected(status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::BAD_REQUEST
            | StatusCode::NOT_FOUND
            | StatusCode::METHOD_NOT_ALLOWED
            | StatusCode::UNSUPPORTED_MEDIA_TYPE
            | StatusCode::UNPROCESSABLE_ENTITY
    )
}

fn validate_canonical_audio(audio: &AudioSegment) -> Result<(), StableErrorCode> {
    if audio.sample_rate_hz != AudioSegment::CANONICAL_SAMPLE_RATE_HZ
        || audio.channels != AudioSegment::CANONICAL_CHANNELS
        || audio.duration != samples_to_duration(audio.pcm_i16.len() as u64)
    {
        return Err(StableErrorCode::UnsupportedAudioFormat);
    }
    Ok(())
}

fn parse_retry_after(value: &str) -> Option<Duration> {
    value.trim().parse::<u64>().ok().map(Duration::from_secs)
}

fn sleep_for_retry(wait: Duration) {
    if !wait.is_zero() {
        thread::sleep(wait);
    }
}

fn should_retry(code: StableErrorCode) -> bool {
    matches!(
        code,
        StableErrorCode::NetworkUnreachable
            | StableErrorCode::RecognitionTimeout
            | StableErrorCode::ProviderRateLimited
    )
}

fn map_reqwest_error(error: reqwest::Error) -> StableErrorCode {
    if error.is_timeout() {
        StableErrorCode::RecognitionTimeout
    } else if error.is_connect() || error.is_request() {
        StableErrorCode::NetworkUnreachable
    } else {
        StableErrorCode::ProviderIncompatible
    }
}

fn map_provider_status(status: StatusCode, body: &str) -> StableErrorCode {
    match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
            if body.to_ascii_lowercase().contains("quota") {
                StableErrorCode::ProviderQuotaExhausted
            } else {
                StableErrorCode::ProviderAuthFailed
            }
        }
        StatusCode::TOO_MANY_REQUESTS => StableErrorCode::ProviderRateLimited,
        StatusCode::REQUEST_TIMEOUT | StatusCode::GATEWAY_TIMEOUT => {
            StableErrorCode::RecognitionTimeout
        }
        status if status.is_server_error() => StableErrorCode::NetworkUnreachable,
        _ => StableErrorCode::ProviderIncompatible,
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::{Arc, Mutex};
    use std::thread;

    use super::*;
    use nyvox_core::types::SegmentId;

    struct MockHttpResponse {
        status: u16,
        content_type: &'static str,
        body: &'static str,
        retry_after: Option<&'static str>,
    }

    struct MockHttpServer {
        base_url: String,
        requests: Arc<Mutex<Vec<String>>>,
        handle: thread::JoinHandle<()>,
    }

    impl MockHttpServer {
        fn spawn(responses: Vec<MockHttpResponse>) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let base_url = format!("http://{}", listener.local_addr().unwrap());
            let requests = Arc::new(Mutex::new(Vec::new()));
            let requests_for_thread = Arc::clone(&requests);
            let handle = thread::spawn(move || {
                for response in responses {
                    let (mut stream, _) = listener.accept().unwrap();
                    let request = read_http_request(&mut stream);
                    requests_for_thread.lock().unwrap().push(request);
                    write_http_response(&mut stream, response);
                }
            });

            Self {
                base_url,
                requests,
                handle,
            }
        }

        fn engine(&self) -> OpenAiCompatibleEngine {
            OpenAiCompatibleEngine::new(OpenAiCompatibleConfig {
                base_url: self.base_url.clone(),
                api_key: Some("test-key".to_owned()),
                ..OpenAiCompatibleConfig::default()
            })
            .unwrap()
        }

        fn requests(&self) -> Vec<String> {
            self.requests.lock().unwrap().clone()
        }

        fn join(self) {
            self.handle.join().unwrap();
        }
    }

    fn read_http_request(stream: &mut TcpStream) -> String {
        let mut bytes = Vec::new();
        let mut buffer = [0_u8; 4096];
        let header_end = loop {
            let read = stream.read(&mut buffer).unwrap();
            assert_ne!(read, 0, "mock server connection closed before headers");
            bytes.extend_from_slice(&buffer[..read]);
            if let Some(index) = bytes.windows(4).position(|window| window == b"\r\n\r\n") {
                break index + 4;
            }
        };

        let header_text = String::from_utf8_lossy(&bytes[..header_end]).to_string();
        let content_length = header_text
            .lines()
            .find_map(|line| {
                line.split_once(':').and_then(|(name, value)| {
                    name.eq_ignore_ascii_case("content-length").then_some(value)
                })
            })
            .and_then(|value| value.trim().parse::<usize>().ok())
            .unwrap_or(0);
        while bytes.len() < header_end + content_length {
            let read = stream.read(&mut buffer).unwrap();
            assert_ne!(read, 0, "mock server connection closed before body");
            bytes.extend_from_slice(&buffer[..read]);
        }

        String::from_utf8_lossy(&bytes).to_string()
    }

    fn write_http_response(stream: &mut TcpStream, response: MockHttpResponse) {
        let reason = if response.status >= 400 {
            "Error"
        } else {
            "OK"
        };
        let retry_after = response
            .retry_after
            .map(|value| format!("Retry-After: {value}\r\n"))
            .unwrap_or_default();
        let wire = format!(
            "HTTP/1.1 {} {}\r\nContent-Type: {}\r\n{}Content-Length: {}\r\nConnection: close\r\n\r\n{}",
            response.status,
            reason,
            response.content_type,
            retry_after,
            response.body.len(),
            response.body
        );
        stream.write_all(wire.as_bytes()).unwrap();
        stream.flush().unwrap();
    }

    fn json_response(body: &'static str) -> MockHttpResponse {
        MockHttpResponse {
            status: 200,
            content_type: "application/json",
            body,
            retry_after: None,
        }
    }

    fn one_second_segment() -> AudioSegment {
        AudioSegment::new(SegmentId(42), vec![0; 16_000], Duration::from_secs(1))
    }

    fn options() -> RecognitionOptions {
        RecognitionOptions {
            language_preference: LanguagePreference::MixedTraditionalChineseEnglish,
            model: None,
            prompt: None,
            context_title_prompt: None,
            partial_transcripts: false,
        }
    }

    fn streaming_options() -> RecognitionOptions {
        RecognitionOptions {
            partial_transcripts: true,
            ..options()
        }
    }

    fn zero_wait_retry_config() -> RecognitionRetryConfig {
        RecognitionRetryConfig {
            batch_max_retries: 2,
            sse_max_retries: 1,
            initial_backoff: Duration::ZERO,
            max_backoff: Duration::ZERO,
            default_rate_limit_backoff: Duration::ZERO,
            max_rate_limit_wait: Duration::ZERO,
        }
    }

    fn engine_with_retry(
        server: &MockHttpServer,
        retry: RecognitionRetryConfig,
    ) -> OpenAiCompatibleEngine {
        OpenAiCompatibleEngine::new(OpenAiCompatibleConfig {
            base_url: server.base_url.clone(),
            api_key: Some("test-key".to_owned()),
            retry,
            ..OpenAiCompatibleConfig::default()
        })
        .unwrap()
    }

    #[test]
    fn config_builds_transcription_endpoint_from_base_url_shapes() {
        for (base_url, expected) in [
            (
                "https://api.openai.com",
                "https://api.openai.com/v1/audio/transcriptions",
            ),
            (
                "https://example.test/v1",
                "https://example.test/v1/audio/transcriptions",
            ),
            (
                "https://example.test/v1/audio/transcriptions",
                "https://example.test/v1/audio/transcriptions",
            ),
        ] {
            let config = OpenAiCompatibleConfig {
                base_url: base_url.to_owned(),
                ..OpenAiCompatibleConfig::default()
            };

            assert_eq!(config.transcription_url().unwrap(), expected);
        }
    }

    #[test]
    fn config_builds_realtime_endpoint_separately_from_transcription_url() {
        for (base, expected) in [
            (
                "https://api.openai.com",
                "wss://api.openai.com/v1/realtime?intent=transcription",
            ),
            (
                "https://api.openai.com/v1",
                "wss://api.openai.com/v1/realtime?intent=transcription",
            ),
            (
                "https://api.openai.com/v1/audio/transcriptions",
                "wss://api.openai.com/v1/realtime?intent=transcription",
            ),
            (
                "http://localhost:8080/v1",
                "ws://localhost:8080/v1/realtime?intent=transcription",
            ),
        ] {
            let config = OpenAiCompatibleConfig {
                base_url: base.to_owned(),
                ..OpenAiCompatibleConfig::default()
            };
            assert_eq!(config.realtime_url().unwrap(), expected);
        }
    }

    #[test]
    fn config_builds_realtime_probe_candidates_without_model_heuristics() {
        let config = OpenAiCompatibleConfig {
            base_url: "https://api.openai.com/v1".to_owned(),
            ..OpenAiCompatibleConfig::default()
        };

        assert_eq!(
            config
                .realtime_url_candidates("provider-specific-model")
                .unwrap(),
            vec![
                "wss://api.openai.com/v1/realtime?intent=transcription",
                "wss://api.openai.com/v1/realtime?model=provider-specific-model",
            ]
        );
    }

    #[test]
    fn query_component_encoding_keeps_realtime_model_candidate_url_valid() {
        let config = OpenAiCompatibleConfig {
            base_url: "http://localhost:8080/v1".to_owned(),
            ..OpenAiCompatibleConfig::default()
        };

        assert_eq!(
            config.realtime_model_url("alias/with space").unwrap(),
            "ws://localhost:8080/v1/realtime?model=alias%2Fwith%20space"
        );
    }

    #[test]
    fn realtime_model_uses_single_configured_model() {
        let config = OpenAiCompatibleConfig {
            model: "gpt-4o-mini-transcribe".to_owned(),
            ..OpenAiCompatibleConfig::default()
        };

        assert_eq!(
            config.realtime_model(&options()).unwrap(),
            "gpt-4o-mini-transcribe"
        );
    }

    #[test]
    fn recognition_options_can_override_model_for_one_request() {
        let config = OpenAiCompatibleConfig {
            model: "gpt-4o-mini-transcribe".to_owned(),
            ..OpenAiCompatibleConfig::default()
        };
        let mut options = options();
        options.model = Some("gpt-4o-transcribe".to_owned());

        assert_eq!(
            config.realtime_model(&options).unwrap(),
            "gpt-4o-transcribe"
        );
    }

    #[test]
    fn realtime_session_update_uses_server_vad_shape_without_model_name_heuristics() {
        let recognition_options = streaming_options();
        let transcribe_options = RealtimeRecognitionOptions::from_recognition_options(
            &recognition_options,
            "gpt-4o-mini-transcribe",
            "provider-specific-model",
        );
        let transcribe: serde_json::Value = serde_json::from_str(&realtime_session_update_json(
            &transcribe_options,
            RealtimeSessionShape::ServerVad,
        ))
        .unwrap();
        let turn_detection = &transcribe["session"]["audio"]["input"]["turn_detection"];
        assert_eq!(
            transcribe["session"]["audio"]["input"]["transcription"]["model"],
            "provider-specific-model"
        );
        assert_eq!(turn_detection["type"], "server_vad");
        assert_eq!(turn_detection["silence_duration_ms"], 500);
        assert_eq!(turn_detection["prefix_padding_ms"], 300);
        assert_eq!(turn_detection["threshold"], 0.5);
    }

    #[test]
    fn realtime_session_update_can_try_manual_low_delay_shape() {
        let recognition_options = streaming_options();
        let transcribe_options = RealtimeRecognitionOptions::from_recognition_options(
            &recognition_options,
            "gpt-4o-mini-transcribe",
            "provider-specific-model",
        );
        let transcribe: serde_json::Value = serde_json::from_str(&realtime_session_update_json(
            &transcribe_options,
            RealtimeSessionShape::ManualCommitLowDelay,
        ))
        .unwrap();

        assert!(transcribe["session"]["audio"]["input"]["turn_detection"].is_null());
        assert_eq!(
            transcribe["session"]["audio"]["input"]["transcription"]["delay"],
            "low"
        );
        assert!(
            transcribe["session"]["audio"]["input"]["transcription"]["prompt"].is_null(),
            "manual low-delay shape should avoid prompt fields that some realtime models reject"
        );
    }

    #[test]
    fn config_prompt_combines_saved_prompt_and_title_context() {
        // Batch and SSE both send `config.prompt(options)` in the multipart
        // `prompt` field. It combines the saved prompt with the active-title
        // context fragment, keeping them on separate lines.
        let config = OpenAiCompatibleConfig {
            prompt: Some("請以繁體中文輸出。".to_owned()),
            ..OpenAiCompatibleConfig::default()
        };
        let mut with_title = options();
        with_title.context_title_prompt =
            Some("App: GitHub\nTitle: PR #42".to_owned());
        assert_eq!(
            config.prompt(&with_title).as_deref(),
            // Context block leads, blank line, then the saved prompt.
            Some("App: GitHub\nTitle: PR #42\n\n請以繁體中文輸出。")
        );
        // No title fragment → only the saved prompt is sent.
        assert_eq!(
            config.prompt(&options()).as_deref(),
            Some("請以繁體中文輸出。")
        );
        // Context fragment with no saved prompt → only the context fragment.
        let config_no_prompt = OpenAiCompatibleConfig::default();
        let mut only_title = options();
        only_title.context_title_prompt = Some("App: Notes\nTitle: Docs".to_owned());
        assert_eq!(
            config_no_prompt.prompt(&only_title).as_deref(),
            Some("App: Notes\nTitle: Docs")
        );
    }

    #[test]
    fn realtime_server_vad_includes_title_context_prompt() {
        let mut recognition_options = streaming_options();
        recognition_options.prompt = Some("請以繁體中文輸出。".to_owned());
        recognition_options.context_title_prompt = Some("App: Notes\nTitle: Docs".to_owned());
        let transcribe_options = RealtimeRecognitionOptions::from_recognition_options(
            &recognition_options,
            "gpt-4o-mini-transcribe",
            "provider-specific-model",
        );
        let transcribe: serde_json::Value = serde_json::from_str(&realtime_session_update_json(
            &transcribe_options,
            RealtimeSessionShape::ServerVad,
        ))
        .unwrap();
        assert_eq!(
            transcribe["session"]["audio"]["input"]["transcription"]["prompt"],
            "App: Notes\nTitle: Docs\n\n請以繁體中文輸出。"
        );
    }

    #[test]
    fn realtime_manual_shapes_never_carry_title_context_prompt() {
        // continuous / manual-low-delay reject prompt fields → the active-title
        // context must never leak there even when a title was captured.
        let mut recognition_options = streaming_options();
        recognition_options.prompt = Some("saved".to_owned());
        recognition_options.context_title_prompt =
            Some("Current title: Sensitive Document".to_owned());
        let transcribe_options = RealtimeRecognitionOptions::from_recognition_options(
            &recognition_options,
            "gpt-4o-mini-transcribe",
            "provider-specific-model",
        );
        for shape in [
            RealtimeSessionShape::ManualCommit,
            RealtimeSessionShape::ManualCommitLowDelay,
        ] {
            let transcribe: serde_json::Value =
                serde_json::from_str(&realtime_session_update_json(&transcribe_options, shape))
                    .unwrap();
            assert!(
                transcribe["session"]["audio"]["input"]["transcription"]["prompt"].is_null(),
                "shape {shape:?} must not carry the active-title context prompt"
            );
        }
    }

    #[test]
    fn realtime_request_uses_ga_shape_without_beta_header() {
        let config = OpenAiCompatibleConfig {
            api_key: Some("test-key".to_owned()),
            headers: vec![
                ("openai-beta".to_owned(), "realtime=v1".to_owned()),
                ("x-provider".to_owned(), "nyvox".to_owned()),
            ],
            ..OpenAiCompatibleConfig::default()
        };

        let request = realtime_request(&config).expect("request");

        assert!(request.headers().contains_key("authorization"));
        assert!(!request.headers().contains_key("openai-beta"));
        assert_eq!(
            request
                .headers()
                .get("x-provider")
                .and_then(|v| v.to_str().ok()),
            Some("nyvox")
        );
    }

    #[test]
    fn realtime_parser_accepts_final_only_matching_committed_item() {
        let opened_at = Instant::now();
        let committed_at = Some(Instant::now());
        let mut committed_item = None;
        let mut diagnostics = RealtimeSessionDiagnostics::default();
        let mut sequence = 1;

        let committed = parse_realtime_event_value(
            &json!({
                "type": "input_audio_buffer.committed",
                "item_id": "item_1"
            }),
            &mut committed_item,
            &mut diagnostics,
            opened_at,
            committed_at,
            &mut sequence,
        )
        .expect("committed event");
        assert_eq!(
            committed,
            Some(RealtimeTranscriptEvent::Committed {
                item_id: "item_1".to_owned()
            })
        );

        let completed = parse_realtime_event_value(
            &json!({
                "type": "conversation.item.input_audio_transcription.completed",
                "item_id": "item_1",
                "transcript": "hello"
            }),
            &mut committed_item,
            &mut diagnostics,
            opened_at,
            committed_at,
            &mut sequence,
        )
        .expect("completed event");

        assert_eq!(
            completed,
            Some(RealtimeTranscriptEvent::Completed {
                item_id: Some("item_1".to_owned()),
                transcript: "hello".to_owned()
            })
        );
        assert!(diagnostics.item_id_matched);
        assert!(diagnostics.commit_to_committed.is_some());
        assert!(diagnostics.committed_to_final.is_some());
    }

    #[test]
    fn realtime_parser_tracks_delta_sequence_and_mismatch() {
        let opened_at = Instant::now();
        let mut committed_item = Some("item_1".to_owned());
        let mut diagnostics = RealtimeSessionDiagnostics::default();
        let mut sequence = 7;

        let delta = parse_realtime_event_value(
            &json!({
                "type": "conversation.item.input_audio_transcription.delta",
                "item_id": "other_item",
                "delta": "wrong"
            }),
            &mut committed_item,
            &mut diagnostics,
            opened_at,
            None,
            &mut sequence,
        )
        .expect("delta event");

        assert_eq!(
            delta,
            Some(RealtimeTranscriptEvent::Delta {
                item_id: Some("other_item".to_owned()),
                text: "wrong".to_owned(),
                sequence: 7
            })
        );
        assert_eq!(sequence, 8);
        assert!(diagnostics.first_delta.is_some());

        let completed = parse_realtime_event_value(
            &json!({
                "type": "conversation.item.input_audio_transcription.completed",
                "item_id": "other_item",
                "transcript": "wrong"
            }),
            &mut committed_item,
            &mut diagnostics,
            opened_at,
            None,
            &mut sequence,
        )
        .expect("completed event");

        assert!(matches!(
            completed,
            Some(RealtimeTranscriptEvent::Completed {
                item_id: Some(_),
                transcript
            }) if transcript == "wrong"
        ));
        assert!(!diagnostics.item_id_matched);
    }

    #[test]
    fn realtime_parser_tracks_multiple_committed_completed_segments() {
        let opened_at = Instant::now();
        let committed_at = Some(Instant::now());
        let mut committed_item = None;
        let mut diagnostics = RealtimeSessionDiagnostics::default();
        let mut sequence = 1;

        for item_id in ["item_1", "item_2"] {
            let committed = parse_realtime_event_value(
                &json!({
                    "type": "input_audio_buffer.committed",
                    "item_id": item_id
                }),
                &mut committed_item,
                &mut diagnostics,
                opened_at,
                committed_at,
                &mut sequence,
            )
            .expect("committed event");
            assert!(matches!(
                committed,
                Some(RealtimeTranscriptEvent::Committed { item_id: parsed }) if parsed == item_id
            ));

            let completed = parse_realtime_event_value(
                &json!({
                    "type": "conversation.item.input_audio_transcription.completed",
                    "item_id": item_id,
                    "transcript": item_id
                }),
                &mut committed_item,
                &mut diagnostics,
                opened_at,
                committed_at,
                &mut sequence,
            )
            .expect("completed event");
            assert!(matches!(
                completed,
                Some(RealtimeTranscriptEvent::Completed { item_id: Some(parsed), .. }) if parsed == item_id
            ));
        }

        assert_eq!(diagnostics.committed_segments, 2);
        assert_eq!(diagnostics.completed_segments, 2);
        assert!(diagnostics.item_id_matched);
    }

    #[test]
    fn realtime_error_event_maps_stable_categories() {
        for (value, expected) in [
            (
                json!({
                    "type": "error",
                    "error": {
                        "code": "rate_limit_exceeded",
                        "message": "rate limit"
                    }
                }),
                StableErrorCode::ProviderRateLimited,
            ),
            (
                json!({
                    "type": "error",
                    "error": {
                        "code": "invalid_request_error",
                        "message": "unsupported model"
                    }
                }),
                StableErrorCode::RealtimeUnavailable,
            ),
            (
                json!({
                    "type": "conversation.item.input_audio_transcription.failed",
                    "item_id": "item_1"
                }),
                StableErrorCode::RealtimeProtocolError,
            ),
        ] {
            let mut committed_item = None;
            let mut diagnostics = RealtimeSessionDiagnostics::default();
            let mut sequence = 1;
            assert_eq!(
                parse_realtime_event_value(
                    &value,
                    &mut committed_item,
                    &mut diagnostics,
                    Instant::now(),
                    None,
                    &mut sequence,
                ),
                Err(expected)
            );
        }
    }

    #[test]
    fn sse_parses_openai_data_only_stream_without_event_lines() {
        // OpenAI's transcription SSE has no `event:` lines; the type is in the
        // JSON. The parser must route on the JSON type, otherwise every stream
        // "completes" with empty text and surfaces as StreamingFailed.
        let mut state = SseTranscriptState::new(
            "gpt-4o-mini-transcribe".to_owned(),
            LanguagePreference::MixedTraditionalChineseEnglish,
            std::time::Instant::now(),
        );
        let mut partials = 0u32;
        let mut on_partial = |_t: TranscriptResult| partials += 1;
        for line in [
            "data: {\"type\":\"transcript.text.delta\",\"delta\":\"今\"}",
            "",
            "data: {\"type\":\"transcript.text.delta\",\"delta\":\"天\"}",
            "",
            "data: {\"type\":\"transcript.text.done\",\"text\":\"今天\"}",
            "",
            "data: [DONE]",
            "",
        ] {
            state.ingest_line(line, &mut on_partial).unwrap();
        }
        state.flush_event(&mut on_partial).unwrap();

        let result = state
            .into_final_result(Duration::ZERO, Duration::ZERO)
            .expect("data-only SSE should complete");
        assert_eq!(result.text, "今天");
        assert_eq!(partials, 2);
    }

    #[test]
    fn wav_encoder_outputs_pcm16_wav_metadata() {
        let encoded = WavPcm16UploadEncoder
            .encode(&one_second_segment())
            .expect("canonical audio should encode");

        assert_eq!(&encoded.bytes[0..4], b"RIFF");
        assert_eq!(&encoded.bytes[8..12], b"WAVE");
        assert_eq!(&encoded.bytes[12..16], b"fmt ");
        assert_eq!(&encoded.bytes[36..40], b"data");
        assert_eq!(encoded.metadata.encoder, UploadEncoderKind::WavPcm16);
        assert_eq!(encoded.metadata.content_type, "audio/wav");
        assert_eq!(encoded.metadata.extension, "wav");
        assert_eq!(encoded.metadata.encoded_size_bytes, 32_044);
        assert_eq!(encoded.metadata.duration, Duration::from_secs(1));
    }

    #[test]
    fn peak_normalize_lifts_quiet_caps_gain_and_leaves_loud_or_silent() {
        // Quiet but real speech is lifted to ~target without clipping (gain ~4.6x).
        let quiet = peak_normalized(&[5000, -5000, 2500]).expect("quiet should be lifted");
        assert_eq!(quiet.len(), 3);
        let lifted_peak = quiet.iter().map(|s| s.unsigned_abs()).max().unwrap();
        assert!(lifted_peak <= i16::MAX as u16);
        assert!((lifted_peak as f32 - UPLOAD_TARGET_PEAK).abs() <= 2.0);
        // Very quiet input is gain-capped (not lifted all the way to target).
        let very_quiet = peak_normalized(&[100, -100]).expect("should still lift, capped");
        assert_eq!(very_quiet[0], (100.0 * UPLOAD_MAX_GAIN) as i16);
        // Already-loud and near-silent buffers are left untouched.
        assert!(peak_normalized(&[i16::MAX, i16::MIN]).is_none());
        assert!(peak_normalized(&[0, 10, -20]).is_none());
    }

    #[test]
    fn wav_encoder_rejects_non_canonical_audio() {
        let mut audio = one_second_segment();
        audio.sample_rate_hz = 48_000;

        assert_eq!(
            WavPcm16UploadEncoder.encode(&audio),
            Err(StableErrorCode::UnsupportedAudioFormat)
        );
    }

    /// A 440 Hz tone at 16 kHz mono, for round-trip Opus tests with real signal
    /// (not silence, which Opus can encode in ~0 bytes).
    fn tone_segment(samples: usize) -> AudioSegment {
        let pcm: Vec<i16> = (0..samples)
            .map(|index| {
                let t = index as f32 / AudioSegment::CANONICAL_SAMPLE_RATE_HZ as f32;
                ((t * 440.0 * std::f32::consts::TAU).sin() * 8_000.0) as i16
            })
            .collect();
        AudioSegment::new(SegmentId(7), pcm, samples_to_duration(samples as u64))
    }

    /// Decode an Ogg/Opus byte stream back to 16 kHz mono i16 using a real Opus
    /// decoder (the vendored libopus, via `libopus_sys`). Returns the pre-skip
    /// (48 kHz samples), the raw decoded samples (before any trim), and the final
    /// granule position. This exercises the codec headers and timing we own.
    fn decode_ogg_opus(bytes: &[u8]) -> (u16, Vec<i16>, u64) {
        use ogg::reading::PacketReader;
        use std::io::Cursor;

        let mut reader = PacketReader::new(Cursor::new(bytes.to_vec()));

        let head = reader
            .read_packet_expected()
            .expect("OpusHead packet present");
        assert_eq!(&head.data[0..8], b"OpusHead", "first packet is OpusHead");
        assert_eq!(head.data[9], 1, "channel count == 1");
        let pre_skip = u16::from_le_bytes([head.data[10], head.data[11]]);
        let input_rate =
            u32::from_le_bytes([head.data[12], head.data[13], head.data[14], head.data[15]]);
        assert_eq!(
            input_rate,
            AudioSegment::CANONICAL_SAMPLE_RATE_HZ,
            "OpusHead carries the 16 kHz input rate"
        );

        let tags = reader
            .read_packet_expected()
            .expect("OpusTags packet present");
        assert_eq!(&tags.data[0..8], b"OpusTags", "second packet is OpusTags");

        // SAFETY: standard libopus decoder lifecycle; created at 16 kHz mono and
        // destroyed at the end of the function.
        let mut error = 0_i32;
        let decoder = unsafe {
            libopus_sys::opus_decoder_create(
                AudioSegment::CANONICAL_SAMPLE_RATE_HZ as i32,
                1,
                &mut error as *mut i32,
            )
        };
        assert!(!decoder.is_null() && error == libopus_sys::OPUS_OK as i32);

        let mut decoded = Vec::new();
        let mut final_granule = 0_u64;
        // 120 ms max packet duration at 16 kHz = 1920 samples of output space.
        let mut frame = [0_i16; 1_920];
        while let Some(packet) = reader.read_packet().expect("ogg read") {
            final_granule = packet.absgp_page();
            if packet.data.is_empty() {
                continue;
            }
            // SAFETY: `packet.data` is a valid slice; `frame` has space for a full
            // 120 ms packet at 16 kHz.
            let decoded_samples = unsafe {
                libopus_sys::opus_decode(
                    decoder,
                    packet.data.as_ptr(),
                    packet.data.len() as i32,
                    frame.as_mut_ptr(),
                    frame.len() as i32,
                    0,
                )
            };
            assert!(
                decoded_samples > 0,
                "opus_decode returned {decoded_samples}"
            );
            decoded.extend_from_slice(&frame[..decoded_samples as usize]);
        }

        // SAFETY: `decoder` came from `opus_decoder_create` and is freed once.
        unsafe { libopus_sys::opus_decoder_destroy(decoder) };

        (pre_skip, decoded, final_granule)
    }

    #[test]
    fn opus_encoder_outputs_ogg_opus_metadata_and_is_smaller_than_wav() {
        let audio = tone_segment(16_000); // 1 second
        let encoded = OggOpusUploadEncoder
            .encode(&audio)
            .expect("canonical audio should encode to Ogg/Opus");

        assert_eq!(&encoded.bytes[0..4], b"OggS", "Ogg capture pattern");
        assert_eq!(encoded.metadata.encoder, UploadEncoderKind::OggOpus);
        assert_eq!(encoded.metadata.content_type, "audio/ogg");
        assert_eq!(encoded.metadata.extension, "ogg");
        assert_eq!(encoded.metadata.codec, "opus");
        assert_eq!(encoded.metadata.container, "ogg");
        assert_eq!(encoded.metadata.duration, Duration::from_secs(1));
        assert_eq!(
            encoded.metadata.encoded_size_bytes as usize,
            encoded.bytes.len()
        );

        // 1 s of 16 kHz mono PCM16 WAV is ~32 KB; Opus must be far smaller.
        let wav = WavPcm16UploadEncoder.encode(&audio).unwrap();
        assert!(
            encoded.bytes.len() * 4 < wav.bytes.len(),
            "Opus ({}) should be much smaller than WAV ({})",
            encoded.bytes.len(),
            wav.bytes.len()
        );
    }

    #[test]
    fn opus_output_round_trips_through_a_real_decoder_at_the_right_rate_and_length() {
        // Non-multiple-of-frame length to exercise the zero-padded final frame and
        // the end-trim from the final granule position.
        let input_samples = 16_000 + 137; // ~1.0086 s, not a 320-sample multiple
        let audio = tone_segment(input_samples);
        let encoded = OggOpusUploadEncoder.encode(&audio).unwrap();

        let (pre_skip, decoded, final_granule) = decode_ogg_opus(&encoded.bytes);

        // Pre-skip is the libopus lookahead on the 48 kHz timeline, non-zero.
        assert!(pre_skip > 0, "pre-skip should be the encoder lookahead");

        // The final granule position encodes the exact decoded length on the
        // 48 kHz timeline: input_samples * 3 + pre_skip. Subtracting the pre-skip
        // and converting back to 16 kHz must recover the original sample count.
        let expected_final_granule =
            input_samples as u64 * OPUS_GRANULE_PER_INPUT_SAMPLE + pre_skip as u64;
        assert_eq!(
            final_granule, expected_final_granule,
            "final granule encodes input length + pre-skip on the 48 kHz timeline"
        );

        let kept_samples_48k = final_granule - pre_skip as u64;
        let kept_samples_16k = kept_samples_48k / OPUS_GRANULE_PER_INPUT_SAMPLE;
        assert_eq!(
            kept_samples_16k as usize, input_samples,
            "end-trimmed decoded length matches the input at 16 kHz"
        );

        // The decoder produces at least the kept samples plus the pre-skip + the
        // padding tail before trimming; the trimmed kept portion equals the input.
        let pre_skip_16k = pre_skip as usize / OPUS_GRANULE_PER_INPUT_SAMPLE as usize;
        assert!(
            decoded.len() >= pre_skip_16k + input_samples,
            "decoder yields the pre-skip, the audio, and the padding tail"
        );
        let kept: &[i16] = &decoded[pre_skip_16k..pre_skip_16k + input_samples];
        assert_eq!(kept.len(), input_samples);
        // The decoded tone has real energy (round-trip is not silence).
        let peak = kept.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
        assert!(
            peak > 1_000,
            "round-tripped tone retains energy (peak {peak})"
        );
    }

    #[test]
    fn opus_encoder_rejects_non_canonical_audio() {
        let mut audio = tone_segment(16_000);
        audio.channels = 2;

        assert_eq!(
            OggOpusUploadEncoder.encode(&audio),
            Err(StableErrorCode::UnsupportedAudioFormat)
        );
    }

    #[test]
    fn engine_falls_back_to_wav_when_opus_selected_but_audio_is_non_canonical() {
        // The Opus path must never hard-fail a session on codec choice; a
        // per-upload WAV fallback covers any Opus init/encode error. (Here the
        // canonical-audio guard inside the encoder triggers the fallback.)
        let config = OpenAiCompatibleConfig {
            api_key: Some("test-key".to_owned()),
            upload_encoder: UploadEncoderKind::OggOpus,
            ..OpenAiCompatibleConfig::default()
        };
        let engine = OpenAiCompatibleEngine::new(config).unwrap();
        let encoded = engine.encode_upload(&tone_segment(16_000)).unwrap();
        assert_eq!(encoded.metadata.encoder, UploadEncoderKind::OggOpus);
    }

    #[test]
    fn opus_upload_is_true_for_the_openai_default_endpoint_without_probe() {
        // Catalog records per-model Opus support, and the OpenAI default endpoint
        // is the known-good host, so no upload probe is needed.
        let default = OpenAiCompatibleConfig {
            api_key: Some("test-key".to_owned()),
            model: "gpt-4o-mini-transcribe".to_owned(),
            ..OpenAiCompatibleConfig::default()
        };
        assert!(default.is_openai_default_endpoint());
        let report = OpenAiCompatibleEngine::new(default)
            .unwrap()
            .resolve_capabilities(&options());
        assert!(report.from_catalog);
        assert!(report.opus_upload_supported);
    }

    #[test]
    fn custom_catalog_endpoint_probes_opus_upload_support() {
        let server = MockHttpServer::spawn(vec![json_response(
            r#"{"text":"hi","model":"gpt-4o-mini-transcribe"}"#,
        )]);
        let engine = OpenAiCompatibleEngine::new(OpenAiCompatibleConfig {
            base_url: server.base_url.clone(),
            api_key: Some("test-key".to_owned()),
            model: "gpt-4o-mini-transcribe".to_owned(),
            ..OpenAiCompatibleConfig::default()
        })
        .unwrap();

        let report = engine.resolve_capabilities(&options());

        assert!(report.from_catalog);
        assert!(report.opus_upload_supported);
        let requests = server.requests();
        assert_eq!(
            requests.len(),
            1,
            "custom catalog endpoint should run one codec probe"
        );
        assert!(requests[0].contains("nyvox-segment-0.ogg"));
        assert!(requests[0].contains("Content-Type: audio/ogg"));
        server.join();
    }

    #[test]
    fn custom_catalog_endpoint_falls_back_to_wav_when_opus_probe_is_rejected() {
        let server = MockHttpServer::spawn(vec![MockHttpResponse {
            status: 415,
            content_type: "application/json",
            body: r#"{"error":"unsupported media type"}"#,
            retry_after: None,
        }]);
        let proxy = OpenAiCompatibleConfig {
            api_key: Some("test-key".to_owned()),
            base_url: server.base_url.clone(),
            model: "gpt-4o-mini-transcribe".to_owned(),
            ..OpenAiCompatibleConfig::default()
        };
        assert!(!proxy.is_openai_default_endpoint());
        let report = OpenAiCompatibleEngine::new(proxy)
            .unwrap()
            .resolve_capabilities(&options());
        assert!(report.from_catalog);
        assert!(
            !report.opus_upload_supported,
            "a custom proxy rejecting Ogg/Opus stays on WAV"
        );
        assert!(report
            .warnings
            .iter()
            .any(|warning| warning.contains("using wav-pcm16")));
        server.join();
    }

    #[test]
    fn custom_catalog_endpoint_fails_connection_when_opus_probe_hits_auth_error() {
        let server = MockHttpServer::spawn(vec![MockHttpResponse {
            status: 401,
            content_type: "application/json",
            body: r#"{"error":"unauthorized"}"#,
            retry_after: None,
        }]);
        let engine = OpenAiCompatibleEngine::new(OpenAiCompatibleConfig {
            base_url: server.base_url.clone(),
            api_key: Some("bad-key".to_owned()),
            model: "gpt-4o-mini-transcribe".to_owned(),
            ..OpenAiCompatibleConfig::default()
        })
        .unwrap();

        let report = engine.resolve_capabilities(&options());

        assert!(!report.resolved);
        assert_eq!(report.error, Some(StableErrorCode::ProviderAuthFailed));
        assert!(!report.opus_upload_supported);
        server.join();
    }

    #[test]
    fn realtime_only_catalog_model_never_advertises_opus_upload() {
        let config = OpenAiCompatibleConfig {
            api_key: Some("test-key".to_owned()),
            model: "gpt-realtime-whisper".to_owned(),
            ..OpenAiCompatibleConfig::default()
        };
        let report = OpenAiCompatibleEngine::new(config)
            .unwrap()
            .resolve_capabilities(&options());
        assert!(!report.batch_supported);
        assert!(!report.opus_upload_supported);
    }

    #[test]
    fn engine_rejects_missing_credential_before_network_send() {
        let engine = OpenAiCompatibleEngine::default();

        assert_eq!(
            engine.transcribe_batch(&one_second_segment(), &options()),
            Err(StableErrorCode::CredentialMissing)
        );
    }

    #[test]
    fn capability_probe_reports_sanitized_configuration_failure_without_audio_storage() {
        let engine = OpenAiCompatibleEngine::default();
        // An unknown model id forces the behavioral probe path, which fails on the
        // missing credential before any audio is stored.
        let mut options = options();
        options.model = Some("unknown-provider-model".to_owned());

        let report = engine.probe_capabilities(&options);

        assert!(!report.resolved);
        assert_eq!(report.error, Some(StableErrorCode::CredentialMissing));
        assert_eq!(report.upload_metadata, None);
        assert!(!report.batch_supported);
        assert!(!report.sse_supported);
        assert!(!report.realtime_supported);
    }

    #[test]
    fn known_model_resolves_from_catalog_without_probe() {
        // The default engine has no credential, so any network probe would fail.
        // A catalog id must resolve with zero probe instead.
        let engine = OpenAiCompatibleEngine::default();
        let report = engine.resolve_capabilities(&options());

        assert!(report.resolved);
        assert!(report.from_catalog);
        assert!(report.batch_supported);
        assert!(report.sse_supported);
        assert!(report.realtime_supported);
        assert_eq!(report.realtime_shape, RealtimeShape::ServerVad);
        assert!(report.has_batch_fallback);
        assert!(report.error.is_none());
    }

    #[test]
    fn realtime_only_catalog_model_records_no_batch_fallback() {
        let entry = catalog_lookup("gpt-realtime-whisper").expect("catalog entry");
        let report = entry.to_report();

        assert!(!report.batch_supported);
        assert!(!report.sse_supported);
        assert!(report.realtime_supported);
        assert_eq!(report.realtime_shape, RealtimeShape::Continuous);
        assert!(!report.has_batch_fallback);
        assert_eq!(report.capability_label(), "realtime-only");
    }

    #[test]
    fn whisper_catalog_model_is_no_sse_with_server_vad() {
        let entry = catalog_lookup("whisper-1").expect("catalog entry");
        let report = entry.to_report();

        assert!(report.batch_supported);
        assert!(!report.sse_supported);
        assert!(report.realtime_supported);
        assert_eq!(report.realtime_shape, RealtimeShape::ServerVad);
        assert_eq!(report.capability_label(), "realtime");
    }

    #[test]
    fn recommended_default_catalog_model_is_mini_transcribe() {
        let recommended: Vec<&str> = BUILTIN_CATALOG
            .iter()
            .filter(|entry| entry.recommended_default)
            .map(|entry| entry.id)
            .collect();
        assert_eq!(recommended, vec!["gpt-4o-mini-transcribe"]);
    }

    #[test]
    fn probe_report_accepts_realtime_when_batch_model_404s() {
        let report = EndpointCapabilityReport::from_probe_results(
            Err(StableErrorCode::ProviderIncompatible),
            false,
            Some(RealtimeShape::Continuous),
            vec!["batch endpoint returned 404 (realtime-only model)".to_owned()],
        );

        assert!(report.resolved);
        assert!(!report.batch_supported);
        assert!(!report.sse_supported);
        assert!(report.realtime_supported);
        assert_eq!(report.realtime_shape, RealtimeShape::Continuous);
        // Realtime-only with no in-model batch path → no batch fallback.
        assert!(!report.has_batch_fallback);
        assert_eq!(report.error, None);
        assert_eq!(report.warnings.len(), 1);
    }

    #[test]
    fn probe_report_returns_batch_error_only_when_no_path_passes() {
        let report = EndpointCapabilityReport::from_probe_results(
            Err(StableErrorCode::ProviderIncompatible),
            false,
            None,
            Vec::new(),
        );

        assert!(!report.resolved);
        assert_eq!(report.error, Some(StableErrorCode::ProviderIncompatible));
        assert!(!report.batch_supported);
        assert!(!report.realtime_supported);
        assert_eq!(report.capability_label(), "unknown");
    }

    #[test]
    fn probe_classifies_silently_ignored_stream_as_no_sse() {
        // whisper-1 behaviour: stream=true returns HTTP 200 with a plain JSON
        // body (not text/event-stream). The /v1/models call (first) returns the
        // model, the batch call (second) succeeds, and the stream call (third)
        // returns plain json → no SSE; realtime probe is left to fail (no WS).
        let server = MockHttpServer::spawn(vec![
            json_response(r#"{"text":"hi","model":"whisper-1"}"#),
            json_response(r#"{"text":"hi","model":"whisper-1"}"#),
        ]);
        let engine = OpenAiCompatibleEngine::new(OpenAiCompatibleConfig {
            base_url: server.base_url.clone(),
            api_key: Some("test-key".to_owned()),
            model: "unknown-whisper-clone".to_owned(),
            ..OpenAiCompatibleConfig::default()
        })
        .unwrap();

        let report = engine.probe_capabilities(&options());

        assert!(report.batch_supported);
        assert!(!report.sse_supported, "silently-ignored stream is not SSE");
        // No realtime WS server in this mock → realtime unsupported, but the
        // batch path keeps the report resolved.
        assert!(report.resolved);
        server.join();
    }

    #[test]
    fn discover_models_intersects_with_catalog() {
        let server = MockHttpServer::spawn(vec![json_response(
            r#"{"object":"list","data":[{"id":"gpt-4o-mini-transcribe"},{"id":"some-other-model"},{"id":""}]}"#,
        )]);
        let engine = OpenAiCompatibleEngine::new(OpenAiCompatibleConfig {
            base_url: server.base_url.clone(),
            api_key: Some("test-key".to_owned()),
            ..OpenAiCompatibleConfig::default()
        })
        .unwrap();

        let ids = engine.discover_models().unwrap();
        assert_eq!(ids, vec!["gpt-4o-mini-transcribe", "some-other-model"]);
        assert!(catalog_lookup("gpt-4o-mini-transcribe").is_some());
        assert!(catalog_lookup("some-other-model").is_none());
        let request = &server.requests()[0];
        assert!(request.starts_with("GET /v1/models HTTP/1.1"));
        server.join();
    }

    #[test]
    fn sse_parser_emits_ordered_deltas_and_final_text() {
        let mut state = SseTranscriptState::new(
            "gpt-4o-mini-transcribe".to_owned(),
            LanguagePreference::MixedTraditionalChineseEnglish,
            Instant::now(),
        );
        let mut partials = Vec::new();

        for line in [
            "event: transcript.text.delta",
            "data: {\"delta\":\"你\"}",
            "",
            "event: transcript.text.delta",
            "data: {\"delta\":\"好\"}",
            "",
            "event: transcript.text.done",
            "data: {\"text\":\"你好\"}",
            "",
            "event: transcript.text.delta",
            "data: {\"delta\":\"ignored\"}",
            "",
        ] {
            state
                .ingest_line(line, &mut |partial| partials.push(partial))
                .unwrap();
        }

        let result = state
            .into_final_result(Duration::ZERO, Duration::ZERO)
            .unwrap();

        assert_eq!(result.text, "你好");
        assert_eq!(partials.len(), 2);
        assert_eq!(partials[0].text, "你");
        assert_eq!(partials[1].text, "好");
        assert_eq!(
            partials[0].finality,
            TranscriptFinality::Partial { sequence: 1 }
        );
        assert_eq!(
            partials[1].finality,
            TranscriptFinality::Partial { sequence: 2 }
        );
    }

    #[test]
    fn sse_parser_drops_out_of_order_deltas_and_ignores_after_completed() {
        let mut state = SseTranscriptState::new(
            "gpt-4o-mini-transcribe".to_owned(),
            LanguagePreference::MixedTraditionalChineseEnglish,
            Instant::now(),
        );
        let mut partials = Vec::new();

        for line in [
            "event: transcript.text.delta",
            "data: {\"sequence\":2,\"delta\":\"new\"}",
            "",
            "event: transcript.text.delta",
            "data: {\"sequence\":1,\"delta\":\"old\"}",
            "",
            "event: transcript.text.done",
            "data: {\"text\":\"new\"}",
            "",
            "event: transcript.text.delta",
            "data: {\"sequence\":3,\"delta\":\"late\"}",
            "",
            "event: transcript.text.done",
            "data: {\"text\":\"late final\"}",
            "",
        ] {
            state
                .ingest_line(line, &mut |partial| partials.push(partial))
                .unwrap();
        }

        let diagnostics = state.ordering_diagnostics().clone();
        let result = state
            .into_final_result(Duration::ZERO, Duration::ZERO)
            .unwrap();

        assert_eq!(result.text, "new");
        assert_eq!(partials.len(), 1);
        assert_eq!(partials[0].text, "new");
        assert_eq!(diagnostics.partial_deltas_dropped, 1);
        assert_eq!(diagnostics.events_after_completed_ignored, 2);
    }

    #[test]
    fn mocked_http_batch_success_maps_transcript_and_wav_upload() {
        let server = MockHttpServer::spawn(vec![json_response(
            r#"{"text":"hello nyvox","model":"gpt-4o-mini-transcribe"}"#,
        )]);
        let engine = server.engine();

        let result = engine
            .transcribe_batch(&one_second_segment(), &options())
            .unwrap();

        assert_eq!(result.text, "hello nyvox");
        assert_eq!(result.finality, TranscriptFinality::Final);
        assert_eq!(result.model.as_deref(), Some("gpt-4o-mini-transcribe"));
        let requests = server.requests();
        assert!(requests[0].starts_with("POST /v1/audio/transcriptions HTTP/1.1"));
        assert!(requests[0]
            .to_ascii_lowercase()
            .contains("authorization: bearer test-key"));
        assert!(requests[0].contains("nyvox-segment-42.wav"));
        assert!(requests[0].contains("audio/wav"));
        server.join();
    }

    #[test]
    fn mocked_http_batch_failure_maps_stable_error() {
        let server = MockHttpServer::spawn(vec![MockHttpResponse {
            status: 401,
            content_type: "application/json",
            body: r#"{"error":{"message":"bad key"}}"#,
            retry_after: None,
        }]);
        let engine = server.engine();

        assert_eq!(
            engine.transcribe_batch(&one_second_segment(), &options()),
            Err(StableErrorCode::ProviderAuthFailed)
        );
        server.join();
    }

    #[test]
    fn mocked_http_sse_success_emits_partial_transcripts() {
        let server = MockHttpServer::spawn(vec![MockHttpResponse {
            status: 200,
            content_type: "text/event-stream",
            body: "event: transcript.text.delta\ndata: {\"delta\":\"hello\"}\n\nevent: transcript.text.delta\ndata: {\"delta\":\" nyvox\"}\n\nevent: transcript.text.done\ndata: {\"text\":\"hello nyvox\"}\n\n",
            retry_after: None,
        }]);
        let engine = server.engine();
        let mut partials = Vec::new();

        let result = engine
            .transcribe_stream(
                &one_second_segment(),
                &streaming_options(),
                &mut |partial| {
                    partials.push(partial);
                },
            )
            .unwrap();

        assert_eq!(result.text, "hello nyvox");
        assert_eq!(
            partials
                .iter()
                .map(|partial| partial.text.as_str())
                .collect::<Vec<_>>(),
            ["hello", " nyvox"]
        );
        assert!(server.requests()[0].contains("name=\"stream\""));
        server.join();
    }

    #[test]
    fn mocked_http_sse_mid_stream_error_preserves_partials_and_recovers_via_batch() {
        let server = MockHttpServer::spawn(vec![
            MockHttpResponse {
                status: 200,
                content_type: "text/event-stream",
                body: "event: transcript.text.delta\ndata: {\"delta\":\"partial\"}\n\n",
                retry_after: None,
            },
            json_response(r#"{"text":"batch recovered"}"#),
        ]);
        let engine = server.engine();
        let mut partials = Vec::new();

        let result = engine
            .transcribe_stream(
                &one_second_segment(),
                &streaming_options(),
                &mut |partial| partials.push(partial),
            )
            .unwrap();

        assert_eq!(result.text, "batch recovered");
        assert_eq!(partials.len(), 1);
        assert_eq!(partials[0].text, "partial");
        assert!(engine.diagnostics().recovered_via_batch);
        server.join();
    }

    #[test]
    fn mocked_http_streaming_rejection_downgrades_to_batch() {
        let server = MockHttpServer::spawn(vec![
            MockHttpResponse {
                status: 400,
                content_type: "application/json",
                body: r#"{"error":{"message":"stream unsupported"}}"#,
                retry_after: None,
            },
            json_response(r#"{"text":"batch fallback"}"#),
        ]);
        let engine = server.engine();
        let mut partials = Vec::new();

        let result = engine
            .transcribe_stream(
                &one_second_segment(),
                &streaming_options(),
                &mut |partial| {
                    partials.push(partial);
                },
            )
            .unwrap();

        assert_eq!(result.text, "batch fallback");
        assert!(partials.is_empty());
        assert_eq!(server.requests().len(), 2);
        assert!(server.requests()[0].contains("name=\"stream\""));
        assert!(!server.requests()[1].contains("name=\"stream\""));
        server.join();
    }

    #[test]
    fn required_streaming_rejection_does_not_claim_batch_success() {
        let server = MockHttpServer::spawn(vec![MockHttpResponse {
            status: 400,
            content_type: "application/json",
            body: r#"{"error":{"message":"stream unsupported"}}"#,
            retry_after: None,
        }]);
        let engine = server.engine();
        let mut partials = Vec::new();

        assert_eq!(
            engine.transcribe_stream_required(
                &one_second_segment(),
                &streaming_options(),
                &mut |partial| partials.push(partial),
            ),
            Err(StableErrorCode::StreamingFailed)
        );
        assert!(partials.is_empty());
        assert_eq!(server.requests().len(), 1);
        assert!(server.requests()[0].contains("name=\"stream\""));
        server.join();
    }

    #[test]
    fn batch_5xx_retries_with_bounded_backoff() {
        let server = MockHttpServer::spawn(vec![
            MockHttpResponse {
                status: 500,
                content_type: "application/json",
                body: r#"{"error":{"message":"temporary"}}"#,
                retry_after: None,
            },
            json_response(r#"{"text":"after retry"}"#),
        ]);
        let engine = engine_with_retry(&server, zero_wait_retry_config());

        let result = engine
            .transcribe_batch(&one_second_segment(), &options())
            .unwrap();

        assert_eq!(result.text, "after retry");
        assert_eq!(server.requests().len(), 2);
        assert_eq!(engine.diagnostics().retry_attempts.len(), 1);
        assert_eq!(
            engine.diagnostics().retry_attempts[0].code,
            StableErrorCode::NetworkUnreachable
        );
        server.join();
    }

    #[test]
    fn batch_429_with_retry_hint_surfaces_rate_limit_wait() {
        let server = MockHttpServer::spawn(vec![
            MockHttpResponse {
                status: 429,
                content_type: "application/json",
                body: r#"{"error":{"message":"rate limited"}}"#,
                retry_after: Some("5"),
            },
            json_response(r#"{"text":"after hinted wait"}"#),
        ]);
        let engine = engine_with_retry(&server, zero_wait_retry_config());

        let result = engine
            .transcribe_batch(&one_second_segment(), &options())
            .unwrap();

        assert_eq!(result.text, "after hinted wait");
        assert_eq!(engine.diagnostics().rate_limit_waits.len(), 1);
        assert!(engine.diagnostics().rate_limit_waits[0].hinted);
        assert_eq!(
            engine.diagnostics().rate_limit_waits[0].wait,
            Duration::ZERO
        );
        server.join();
    }

    #[test]
    fn batch_429_without_retry_hint_uses_default_rate_limit_backoff() {
        let server = MockHttpServer::spawn(vec![
            MockHttpResponse {
                status: 429,
                content_type: "application/json",
                body: r#"{"error":{"message":"rate limited"}}"#,
                retry_after: None,
            },
            json_response(r#"{"text":"after default wait"}"#),
        ]);
        let engine = engine_with_retry(&server, zero_wait_retry_config());

        let result = engine
            .transcribe_batch(&one_second_segment(), &options())
            .unwrap();

        assert_eq!(result.text, "after default wait");
        assert_eq!(engine.diagnostics().rate_limit_waits.len(), 1);
        assert!(!engine.diagnostics().rate_limit_waits[0].hinted);
        server.join();
    }

    #[test]
    fn auth_and_quota_failures_are_not_retried() {
        let server = MockHttpServer::spawn(vec![MockHttpResponse {
            status: 403,
            content_type: "application/json",
            body: r#"{"error":{"message":"quota exhausted"}}"#,
            retry_after: None,
        }]);
        let engine = engine_with_retry(&server, zero_wait_retry_config());

        assert_eq!(
            engine.transcribe_batch(&one_second_segment(), &options()),
            Err(StableErrorCode::ProviderQuotaExhausted)
        );
        assert_eq!(server.requests().len(), 1);
        assert!(engine.diagnostics().retry_attempts.is_empty());
        server.join();
    }

    #[test]
    fn future_compressed_encoder_slots_are_reserved_but_not_implemented() {
        for encoder in [
            UploadEncoderKind::WebmOpus,
            UploadEncoderKind::M4aAac,
            UploadEncoderKind::Mp3,
            UploadEncoderKind::ProviderSpecific,
        ] {
            let config = OpenAiCompatibleConfig {
                api_key: Some("test-key".to_owned()),
                upload_encoder: encoder,
                ..OpenAiCompatibleConfig::default()
            };
            let engine = OpenAiCompatibleEngine::new(config).unwrap();

            assert_eq!(
                engine.transcribe_batch(&one_second_segment(), &options()),
                Err(StableErrorCode::UnsupportedAudioFormat)
            );
        }
    }
}
