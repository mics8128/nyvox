use crate::types::{
    AudioSegment, RecognitionOptions, StableErrorCode, TranscriptResult, UploadPayloadMetadata,
};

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

pub trait UploadAudioEncoder {
    fn encode(&self, audio: &AudioSegment) -> Result<EncodedUploadPayload, StableErrorCode>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EncodedUploadPayload {
    pub bytes: Vec<u8>,
    pub metadata: UploadPayloadMetadata,
}
