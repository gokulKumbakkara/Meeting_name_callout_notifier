//! Speech-to-text transcription sub-system.
//!
//! Exposes:
//! - [`TranscriptionService`] — the async trait all providers must implement.
//! - [`WhisperService`] — OpenAI Whisper implementation (current best-in-class).

mod service;
mod whisper;

pub use service::TranscriptionService;
pub use whisper::WhisperService;
