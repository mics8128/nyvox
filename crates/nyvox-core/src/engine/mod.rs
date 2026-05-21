use std::time::Duration;

use crate::audio::CapturedAudioFormat;
use crate::settings::RealtimeShape;
use crate::types::{
    AudioSegment, LanguagePreference, RecognitionOptions, StableErrorCode, TranscriptResult,
    UploadPayloadMetadata,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RecognitionBackendKind {
    OpenAiCompatible,
    Local,
    RealtimeWebSocket,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RealtimeInputEventKind {
    InputAudioBufferAppend,
    InputAudioBufferCommit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RealtimeTranscriptEventKind {
    Delta,
    Completed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RealtimeRecognitionContract {
    pub input_sample_rate_hz: u32,
    pub input_channels: u16,
    pub input_codec: &'static str,
    pub input_events: Vec<RealtimeInputEventKind>,
    pub transcript_events: Vec<RealtimeTranscriptEventKind>,
    pub manual_commit_required: bool,
}

impl RealtimeRecognitionContract {
    pub fn openai_transcription_v1() -> Self {
        Self {
            input_sample_rate_hz: 24_000,
            input_channels: 1,
            input_codec: "pcm16",
            input_events: vec![
                RealtimeInputEventKind::InputAudioBufferAppend,
                RealtimeInputEventKind::InputAudioBufferCommit,
            ],
            transcript_events: vec![
                RealtimeTranscriptEventKind::Delta,
                RealtimeTranscriptEventKind::Completed,
            ],
            manual_commit_required: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RealtimeRecognitionOptions {
    pub language_preference: LanguagePreference,
    /// Batch-fallback model used only for recovery (distinct role from the
    /// primary realtime model).
    pub transcription_model: String,
    /// Primary realtime model used to open the streaming session.
    pub realtime_model: String,
    pub prompt: Option<String>,
    /// Optional active-title context fragment, sent only on the `server-vad`
    /// realtime shape (continuous / manual-low-delay cannot carry a prompt).
    pub context_title_prompt: Option<String>,
    pub partial_transcripts: bool,
    /// The session shape recorded in the profile that actually streams deltas.
    /// `None` means the caller did not pin a shape (the engine may try-all).
    pub realtime_shape: RealtimeShape,
}

impl RealtimeRecognitionOptions {
    pub fn from_recognition_options(
        options: &RecognitionOptions,
        transcription_model: impl Into<String>,
        realtime_model: impl Into<String>,
    ) -> Self {
        Self {
            language_preference: options.language_preference,
            transcription_model: transcription_model.into(),
            realtime_model: realtime_model.into(),
            prompt: options.prompt.clone(),
            context_title_prompt: options.context_title_prompt.clone(),
            partial_transcripts: options.partial_transcripts,
            realtime_shape: RealtimeShape::None,
        }
    }

    /// Pin the realtime session shape from the persisted profile so the engine
    /// opens the session directly instead of trying all shapes.
    pub fn with_realtime_shape(mut self, shape: RealtimeShape) -> Self {
        self.realtime_shape = shape;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RealtimeAudioFrame {
    pub pcm_i16: Vec<i16>,
    pub format: CapturedAudioFormat,
    pub capture_time: Duration,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RealtimeTranscriptEvent {
    Ready {
        session_id: String,
    },
    Committed {
        item_id: String,
    },
    Delta {
        item_id: Option<String>,
        text: String,
        sequence: u64,
    },
    Completed {
        item_id: Option<String>,
        transcript: String,
    },
    Closed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RealtimeSessionDiagnostics {
    pub connection_ready: Option<Duration>,
    pub first_audio_append: Option<Duration>,
    pub first_delta: Option<Duration>,
    pub commit_to_committed: Option<Duration>,
    pub committed_to_final: Option<Duration>,
    pub appended_frames: u64,
    pub committed_segments: u64,
    pub completed_segments: u64,
    pub dropped_or_late_frames: u64,
    pub append_queue_depth_max: usize,
    pub item_id_matched: bool,
    pub manual_commit_used: bool,
}

pub trait RealtimeTranscriptionSession {
    fn append_audio(&mut self, frame: RealtimeAudioFrame) -> Result<(), StableErrorCode>;
    fn commit(&mut self) -> Result<(), StableErrorCode>;
    fn poll_event(
        &mut self,
        _timeout: Duration,
    ) -> Result<Option<RealtimeTranscriptEvent>, StableErrorCode> {
        Ok(None)
    }
    fn next_event(&mut self) -> Result<Option<RealtimeTranscriptEvent>, StableErrorCode>;
    fn close(&mut self) -> Result<(), StableErrorCode>;
    fn diagnostics(&self) -> RealtimeSessionDiagnostics;
}

pub trait SpeechRecognitionEngine {
    fn transcribe_batch(
        &self,
        audio: &AudioSegment,
        options: &RecognitionOptions,
    ) -> Result<TranscriptResult, StableErrorCode>;

    fn transcribe_stream(
        &self,
        audio: &AudioSegment,
        options: &RecognitionOptions,
        partial: &mut dyn FnMut(TranscriptResult),
    ) -> Result<TranscriptResult, StableErrorCode>;
}

pub trait LocalRecognitionEngine: SpeechRecognitionEngine {}

pub trait RealtimeRecognitionEngine {
    fn realtime_contract(&self) -> RealtimeRecognitionContract;
    fn open_realtime_session(
        &self,
        options: &RealtimeRecognitionOptions,
    ) -> Result<Box<dyn RealtimeTranscriptionSession + Send>, StableErrorCode>;
}

pub trait UploadAudioEncoder {
    fn encode(&self, audio: &AudioSegment) -> Result<EncodedUploadPayload, StableErrorCode>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EncodedUploadPayload {
    pub bytes: Vec<u8>,
    pub metadata: UploadPayloadMetadata,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn realtime_contract_reserves_openai_pcm16_transcription_slot() {
        let contract = RealtimeRecognitionContract::openai_transcription_v1();

        assert_eq!(contract.input_sample_rate_hz, 24_000);
        assert_eq!(contract.input_channels, 1);
        assert_eq!(contract.input_codec, "pcm16");
        assert!(contract.manual_commit_required);
        assert_eq!(
            contract.input_events,
            vec![
                RealtimeInputEventKind::InputAudioBufferAppend,
                RealtimeInputEventKind::InputAudioBufferCommit,
            ]
        );
        assert_eq!(
            contract.transcript_events,
            vec![
                RealtimeTranscriptEventKind::Delta,
                RealtimeTranscriptEventKind::Completed,
            ]
        );
    }

    #[test]
    fn backend_kind_keeps_local_extension_separate_from_openai_backend() {
        assert_ne!(
            RecognitionBackendKind::Local,
            RecognitionBackendKind::OpenAiCompatible
        );
    }
}
