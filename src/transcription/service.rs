//! Abstract interface for speech-to-text transcription services.
//!
//! Defining behaviour through a trait enables easy substitution of providers
//! (e.g. swap Whisper for Deepgram) and makes unit-testing possible via mocks.

use async_trait::async_trait;

use crate::audio::AudioBuffer;
use crate::error::TranscriptionError;

// ─────────────────────────────────────────────────────────────────────────────
// TranscriptionService trait
// ─────────────────────────────────────────────────────────────────────────────

/// A service that converts raw audio into a text transcript.
#[async_trait]
pub trait TranscriptionService: Send + Sync {
    /// Transcribe the given audio buffer and return the full transcript string.
    ///
    /// Returns [`TranscriptionError::EmptyTranscript`] when the audio
    /// contains no recognisable speech.
    async fn transcribe(
        &self,
        audio: &AudioBuffer,
    ) -> Result<String, TranscriptionError>;
}
