//! Abstract interface for text-to-speech services.

use async_trait::async_trait;
use crate::error::TtsError;

// ─────────────────────────────────────────────────────────────────────────────
// PcmAudio
// ─────────────────────────────────────────────────────────────────────────────

/// Raw PCM audio returned by a TTS service, ready for playback.
#[derive(Debug, Clone)]
pub struct PcmAudio {
    /// Signed 16-bit PCM samples (little-endian, interleaved channels).
    pub samples:     Vec<i16>,
    /// Sample rate in Hz.
    pub sample_rate: u32,
    /// Number of channels (usually 1 = mono).
    pub channels:    u16,
}

impl PcmAudio {
    pub fn new(samples: Vec<i16>, sample_rate: u32, channels: u16) -> Self {
        Self { samples, sample_rate, channels }
    }

    /// Duration of the audio in seconds.
    pub fn duration_secs(&self) -> f64 {
        self.samples.len() as f64 / self.sample_rate as f64 / self.channels as f64
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// TtsService trait
// ─────────────────────────────────────────────────────────────────────────────

/// A service that converts text to synthesised speech PCM audio.
#[async_trait]
pub trait TtsService: Send + Sync {
    /// Synthesise `text` and return raw PCM samples.
    async fn synthesize(&self, text: &str) -> Result<PcmAudio, TtsError>;
}
