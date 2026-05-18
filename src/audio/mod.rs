//! Audio recording sub-system.
//!
//! Exposes:
//! - [`AudioConfig`] — recording parameters.
//! - [`AudioBuffer`] — the captured PCM data with device metadata.
//! - [`AudioRecorder`] — blocking recorder backed by `cpal`.

mod recorder;
mod types;

pub use recorder::AudioRecorder;
pub use types::{AudioBuffer, AudioConfig};
