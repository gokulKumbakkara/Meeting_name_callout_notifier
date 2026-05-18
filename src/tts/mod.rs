//! Text-to-speech sub-system.
//!
//! Exposes:
//! - [`TtsService`]        — async trait for synthesis.
//! - [`PcmAudio`]          — raw PCM output of a synthesis call.
//! - [`ElevenLabsService`] — voice-cloning TTS via ElevenLabs.
//! - [`OpenAiTtsService`]  — preset-voice TTS via OpenAI.
//! - [`TtsProvider`]       — user-facing enum + factory.

pub mod elevenlabs;
pub mod openai_tts;
pub mod provider;
mod service;

pub use elevenlabs::ElevenLabsService;
pub use openai_tts::OpenAiTtsService;
pub use provider::TtsProvider;
pub use service::{PcmAudio, TtsService};
