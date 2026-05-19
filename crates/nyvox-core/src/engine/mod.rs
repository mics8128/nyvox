use crate::types::{
    AudioSegment, RecognitionOptions, StableErrorCode, TranscriptResult, UploadPayloadMetadata,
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
        }
    }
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
