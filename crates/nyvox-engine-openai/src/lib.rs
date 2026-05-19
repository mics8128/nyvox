//! OpenAI-compatible recognition backend.
//!
//! The MVP backend uses the OpenAI-compatible `POST /v1/audio/transcriptions`
//! batch endpoint and keeps SSE / Realtime behind the shared engine boundary for
//! later tasks.

use std::io::{BufRead, BufReader};
use std::time::{Duration, Instant};

use nyvox_core::audio::samples_to_duration;
use nyvox_core::engine::{EncodedUploadPayload, SpeechRecognitionEngine, UploadAudioEncoder};
use nyvox_core::types::{
    AudioSegment, LanguagePreference, RecognitionOptions, RecognitionRequestId, RecognizedLanguage,
    StableErrorCode, TimingMetrics, TranscriptFinality, TranscriptResult, UploadEncoderKind,
    UploadPayloadMetadata,
};
use reqwest::blocking::{multipart, Client};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, CONTENT_TYPE};
use reqwest::StatusCode;
use serde::Deserialize;

const DEFAULT_BASE_URL: &str = "https://api.openai.com";
const DEFAULT_MODEL: &str = "gpt-4o-mini-transcribe";
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(60);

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
        options
            .prompt
            .as_ref()
            .or(self.prompt.as_ref())
            .map(|prompt| prompt.trim().to_owned())
            .filter(|prompt| !prompt.is_empty())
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
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderCapabilityClassification {
    BatchOnly,
    BatchSse,
    Realtime,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderCapabilityReport {
    pub classification: Option<ProviderCapabilityClassification>,
    pub batch_supported: bool,
    pub sse_supported: bool,
    pub realtime_supported: bool,
    pub upload_metadata: Option<UploadPayloadMetadata>,
    pub warnings: Vec<String>,
    pub error: Option<StableErrorCode>,
}

impl ProviderCapabilityReport {
    fn incompatible(error: StableErrorCode) -> Self {
        Self {
            classification: None,
            batch_supported: false,
            sse_supported: false,
            realtime_supported: false,
            upload_metadata: None,
            warnings: Vec::new(),
            error: Some(error),
        }
    }
}

#[derive(Clone, Debug)]
pub struct OpenAiCompatibleEngine {
    config: OpenAiCompatibleConfig,
    client: Client,
    wav_encoder: WavPcm16UploadEncoder,
}

impl OpenAiCompatibleEngine {
    pub fn new(config: OpenAiCompatibleConfig) -> Result<Self, StableErrorCode> {
        let client = Client::builder()
            .timeout(config.timeout)
            .build()
            .map_err(|_| StableErrorCode::ConfigurationMissing)?;

        Ok(Self {
            config,
            client,
            wav_encoder: WavPcm16UploadEncoder,
        })
    }

    pub fn config(&self) -> &OpenAiCompatibleConfig {
        &self.config
    }

    pub fn probe_capabilities(&self, options: &RecognitionOptions) -> ProviderCapabilityReport {
        let probe_audio = AudioSegment::new(
            nyvox_core::types::SegmentId(0),
            vec![0; (AudioSegment::CANONICAL_SAMPLE_RATE_HZ / 10) as usize],
            Duration::from_millis(100),
        );

        let batch = match self.send_transcription_request(&probe_audio, options, false) {
            Ok(response) if response.status.is_success() => response,
            Ok(response) => {
                return ProviderCapabilityReport::incompatible(map_provider_status(
                    response.status,
                    &response.body,
                ))
            }
            Err(error) => return ProviderCapabilityReport::incompatible(error),
        };

        let mut warnings = Vec::new();
        let sse_supported = match self.send_transcription_request(&probe_audio, options, true) {
            Ok(response) if response.status.is_success() => {
                let content_type = response
                    .content_type
                    .as_deref()
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                let looks_like_sse = content_type.contains("text/event-stream")
                    || response.body.contains("transcript.text.delta")
                    || response.body.contains("transcript.text.done");
                if !looks_like_sse {
                    warnings.push("stream=true succeeded but response did not look like OpenAI transcription SSE".to_owned());
                }
                looks_like_sse
            }
            Ok(response) => {
                warnings.push(format!(
                    "stream=true probe downgraded provider to batch-only: HTTP {}",
                    response.status.as_u16()
                ));
                false
            }
            Err(error) => {
                warnings.push(format!("stream=true probe failed: {error:?}"));
                false
            }
        };

        ProviderCapabilityReport {
            classification: Some(if sse_supported {
                ProviderCapabilityClassification::BatchSse
            } else {
                ProviderCapabilityClassification::BatchOnly
            }),
            batch_supported: true,
            sse_supported,
            realtime_supported: false,
            upload_metadata: Some(batch.upload_metadata),
            warnings,
            error: None,
        }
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
        let encoded = self.encoder()?.encode(audio)?;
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

        Ok(RawTranscriptionHttpResponse {
            status,
            response,
            content_type,
            upload_metadata: metadata,
            upload_encoding,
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
        })
    }

    fn encoder(&self) -> Result<&dyn UploadAudioEncoder, StableErrorCode> {
        match self.config.upload_encoder {
            UploadEncoderKind::WavPcm16 => Ok(&self.wav_encoder),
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

#[derive(Debug)]
struct RawTranscriptionHttpResponse {
    status: StatusCode,
    response: reqwest::blocking::Response,
    content_type: Option<String>,
    upload_metadata: UploadPayloadMetadata,
    upload_encoding: Duration,
}

#[derive(Clone, Debug)]
struct TranscriptionHttpResponse {
    status: StatusCode,
    body: String,
    content_type: Option<String>,
    upload_metadata: UploadPayloadMetadata,
    upload_encoding: Duration,
}

impl SpeechRecognitionEngine for OpenAiCompatibleEngine {
    fn transcribe_batch(
        &self,
        audio: &AudioSegment,
        options: &RecognitionOptions,
    ) -> Result<TranscriptResult, StableErrorCode> {
        let started = Instant::now();
        let model = self.config.model(options)?;

        let network_started = Instant::now();
        let response = self.send_transcription_request(audio, options, false)?;
        let network_round_trip = network_started.elapsed();

        if !response.status.is_success() {
            return Err(map_provider_status(response.status, &response.body));
        }

        let payload: OpenAiTranscriptionResponse = serde_json::from_str(&response.body)
            .map_err(|_| StableErrorCode::ProviderIncompatible)?;
        let text = payload.text.ok_or(StableErrorCode::ProviderIncompatible)?;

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

    fn transcribe_stream(
        &self,
        audio: &AudioSegment,
        options: &RecognitionOptions,
        partial: &mut dyn FnMut(TranscriptResult),
    ) -> Result<TranscriptResult, StableErrorCode> {
        if !options.partial_transcripts {
            return self.transcribe_batch(audio, options);
        }

        let started = Instant::now();
        let model = self.config.model(options)?;
        let network_started = Instant::now();
        let raw = self.send_raw_transcription_request(audio, options, true)?;
        let network_round_trip = network_started.elapsed();

        if is_streaming_rejected(raw.status) {
            return self.transcribe_batch(audio, options);
        }

        if !raw.status.is_success() {
            let body = raw.response.text().map_err(map_reqwest_error)?;
            return Err(map_provider_status(raw.status, &body));
        }

        let content_type = raw.content_type.as_deref().unwrap_or_default();
        if !content_type
            .to_ascii_lowercase()
            .contains("text/event-stream")
        {
            return self.transcribe_batch(audio, options);
        }

        let mut state = SseTranscriptState::new(model, options.language_preference, started);
        let upload_encoding = raw.upload_encoding;
        let reader = BufReader::new(raw.response);
        for line in reader.lines() {
            let line = line.map_err(|_| StableErrorCode::StreamingFailed)?;
            state.ingest_line(&line, partial)?;
        }
        state.flush_event(partial)?;

        state.into_final_result(upload_encoding, network_round_trip)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WavPcm16UploadEncoder;

impl UploadAudioEncoder for WavPcm16UploadEncoder {
    fn encode(&self, audio: &AudioSegment) -> Result<EncodedUploadPayload, StableErrorCode> {
        validate_canonical_audio(audio)?;

        let data_bytes = audio.pcm_i16.len() * std::mem::size_of::<i16>();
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
        for sample in &audio.pcm_i16 {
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

#[derive(Debug, Deserialize)]
struct OpenAiTranscriptionResponse {
    text: Option<String>,
    model: Option<String>,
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
    first_delta_latency: Option<Duration>,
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
            first_delta_latency: None,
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

        if event == "transcript.text.delta" {
            if self.completed {
                return Ok(());
            }

            let text = extract_sse_text(&data)?;
            if !text.is_empty() {
                if self.first_delta_latency.is_none() {
                    self.first_delta_latency = Some(self.started.elapsed());
                }
                let sequence = self.next_sequence;
                self.next_sequence += 1;
                self.accumulated_text.push_str(&text);
                partial(TranscriptResult {
                    request_id: RecognitionRequestId(0),
                    text,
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
                return Ok(());
            }

            let text = extract_sse_text(&data)?;
            self.final_text = Some(if text.is_empty() {
                self.accumulated_text.clone()
            } else {
                text
            });
            self.completed = true;
        }

        Ok(())
    }

    fn into_final_result(
        self,
        upload_encoding: Duration,
        network_round_trip: Duration,
    ) -> Result<TranscriptResult, StableErrorCode> {
        if !self.completed {
            return Err(StableErrorCode::StreamingFailed);
        }

        let text = self.final_text.unwrap_or(self.accumulated_text);
        if text.is_empty() {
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

fn extract_sse_text(data: &str) -> Result<String, StableErrorCode> {
    let trimmed = data.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }

    if let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) {
        for key in ["text", "delta", "transcript"] {
            if let Some(text) = value.get(key).and_then(serde_json::Value::as_str) {
                return Ok(text.to_owned());
            }
        }
        return Ok(String::new());
    }

    Ok(trimmed.to_owned())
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
        let wire = format!(
            "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            response.status,
            reason,
            response.content_type,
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
            partial_transcripts: false,
        }
    }

    fn streaming_options() -> RecognitionOptions {
        RecognitionOptions {
            partial_transcripts: true,
            ..options()
        }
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
    fn wav_encoder_rejects_non_canonical_audio() {
        let mut audio = one_second_segment();
        audio.sample_rate_hz = 48_000;

        assert_eq!(
            WavPcm16UploadEncoder.encode(&audio),
            Err(StableErrorCode::UnsupportedAudioFormat)
        );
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

        let report = engine.probe_capabilities(&options());

        assert_eq!(report.classification, None);
        assert_eq!(report.error, Some(StableErrorCode::CredentialMissing));
        assert_eq!(report.upload_metadata, None);
        assert!(!report.batch_supported);
        assert!(!report.sse_supported);
        assert!(!report.realtime_supported);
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
    fn mocked_http_sse_mid_stream_error_preserves_partials_and_fails() {
        let server = MockHttpServer::spawn(vec![MockHttpResponse {
            status: 200,
            content_type: "text/event-stream",
            body: "event: transcript.text.delta\ndata: {\"delta\":\"partial\"}\n\n",
        }]);
        let engine = server.engine();
        let mut partials = Vec::new();

        let result = engine.transcribe_stream(
            &one_second_segment(),
            &streaming_options(),
            &mut |partial| partials.push(partial),
        );

        assert_eq!(result, Err(StableErrorCode::StreamingFailed));
        assert_eq!(partials.len(), 1);
        assert_eq!(partials[0].text, "partial");
        server.join();
    }

    #[test]
    fn mocked_http_streaming_rejection_downgrades_to_batch() {
        let server = MockHttpServer::spawn(vec![
            MockHttpResponse {
                status: 400,
                content_type: "application/json",
                body: r#"{"error":{"message":"stream unsupported"}}"#,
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
