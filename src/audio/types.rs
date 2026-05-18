//! Value types shared by the audio sub-system.

// ─────────────────────────────────────────────────────────────────────────────
// AudioConfig
// ─────────────────────────────────────────────────────────────────────────────

/// Parameters that drive a single recording session.
#[derive(Debug, Clone, Copy)]
pub struct AudioConfig {
    /// How many seconds to record.
    pub record_seconds: u64,
    /// Desired sample rate in Hz.  The actual device may differ; see
    /// [`AudioBuffer::sample_rate`].
    pub sample_rate: u32,
    /// Desired channel count (1 = mono, 2 = stereo).
    pub channels: u16,
}

// ─────────────────────────────────────────────────────────────────────────────
// AudioBuffer
// ─────────────────────────────────────────────────────────────────────────────

/// The output of a recording session: raw PCM samples plus the actual
/// hardware parameters used so that downstream consumers (e.g. the
/// transcription service) know how to interpret the data.
#[derive(Debug, Clone)]
pub struct AudioBuffer {
    /// Raw 16-bit signed PCM samples in interleaved channel order.
    pub samples: Vec<i16>,
    /// Actual sample rate reported by the audio device.
    pub sample_rate: u32,
    /// Actual channel count reported by the audio device.
    pub channels: u16,
}

impl AudioBuffer {
    /// Create a new buffer from raw samples and device parameters.
    pub fn new(samples: Vec<i16>, sample_rate: u32, channels: u16) -> Self {
        Self { samples, sample_rate, channels }
    }

    /// Total number of frames (i.e. `samples.len() / channels`).
    pub fn frame_count(&self) -> usize {
        self.samples.len() / self.channels as usize
    }

    /// Serialise the samples to a little-endian byte vector suitable for
    /// the Google Speech API (LINEAR16 encoding).
    pub fn to_linear16_bytes(&self) -> Vec<u8> {
        self.samples
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect()
    }
}
