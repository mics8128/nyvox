//! OpenAI-compatible recognition backend boundary.
//!
//! HTTP, SSE, Realtime WebSocket, and upload encoder implementations are added
//! by later OpenSpec tasks. No runtime dependencies live here yet.

use nyvox_core::engine::SpeechRecognitionEngine;
use nyvox_core::types::{AudioSegment, RecognitionOptions, StableErrorCode, TranscriptResult};

#[derive(Clone, Debug, Default)]
pub struct OpenAiCompatibleEngine;

impl SpeechRecognitionEngine for OpenAiCompatibleEngine {
    fn transcribe_batch(
        &self,
        _audio: &AudioSegment,
        _options: &RecognitionOptions,
    ) -> Result<TranscriptResult, StableErrorCode> {
        unimplemented!("OpenAI-compatible batch backend is task 4.2")
    }

    fn transcribe_stream(
        &self,
        _audio: &AudioSegment,
        _options: &RecognitionOptions,
        _partial: &mut dyn FnMut(TranscriptResult),
    ) -> Result<TranscriptResult, StableErrorCode> {
        unimplemented!("OpenAI-compatible streaming backend is task 4.9")
    }
}
