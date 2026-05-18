//! Microphone recording using [`cpal`].
//!
//! [`AudioRecorder`] captures PCM audio from the system's default input device
//! for a configurable duration.  Samples are internally converted to `f32`,
//! accumulated in a shared buffer, then quantised to `i16` and returned as an
//! [`AudioBuffer`].
//!
//! The recorder also writes a `.wav` file alongside the capture for
//! debugging purposes (path: `last_recording.wav` in the current directory).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, SampleRate, StreamConfig};

use crate::audio::types::{AudioBuffer, AudioConfig};
use crate::error::AudioError;

// ─────────────────────────────────────────────────────────────────────────────
// AudioRecorder
// ─────────────────────────────────────────────────────────────────────────────

/// Records audio from the default system input device.
pub struct AudioRecorder {
    config: AudioConfig,
}

impl AudioRecorder {
    /// Create a new recorder with the given configuration.
    pub fn new(config: AudioConfig) -> Self {
        Self { config }
    }

    /// Perform a blocking recording of the duration specified in [`AudioConfig`].
    ///
    /// This function blocks the calling thread for `config.record_seconds`.
    /// Call it from a dedicated thread or a `tokio::task::spawn_blocking` block.
    ///
    /// The `stop_flag` allows the caller to abort recording early; set it to
    /// `true` and the recorder will finish its current internal sleep interval
    /// (at most 500 ms) before returning.
    pub fn record(&self, stop_flag: Arc<AtomicBool>) -> Result<AudioBuffer, AudioError> {
        let host = cpal::default_host();

        let device = host
            .default_input_device()
            .ok_or(AudioError::NoInputDevice)?;

        log::info!(
            "Audio device: {}",
            device.name().map_err(|e| AudioError::DeviceName(e.to_string()))?
        );

        // Obtain the default stream config and extract format information.
        let supported = device
            .default_input_config()
            .map_err(|e| AudioError::DefaultConfig(e.to_string()))?;

        let sample_format = supported.sample_format();
        let actual_rate   = supported.sample_rate().0;
        let actual_chans  = supported.channels();

        let stream_config = StreamConfig {
            channels:    actual_chans,
            sample_rate: SampleRate(actual_rate),
            buffer_size: cpal::BufferSize::Default,
        };

        log::info!(
            "Recording: {}Hz, {} channel(s), format {:?}, duration {}s",
            actual_rate,
            actual_chans,
            sample_format,
            self.config.record_seconds
        );

        // Shared sample accumulator (f32 for uniform handling across formats).
        let samples: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(Vec::new()));
        let err_occurred: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));

        let stream = Self::build_stream(
            &device,
            &stream_config,
            sample_format,
            Arc::clone(&samples),
            Arc::clone(&err_occurred),
        )?;

        stream
            .play()
            .map_err(|e| AudioError::StreamStart(e.to_string()))?;

        // Sleep in 500 ms increments so we can honour the stop_flag.
        let total_ms    = self.config.record_seconds * 1_000;
        let interval_ms = 500u64;
        let mut elapsed = 0u64;

        while elapsed < total_ms {
            if stop_flag.load(Ordering::Relaxed) {
                log::info!("Recording stopped early via stop flag.");
                break;
            }
            let sleep_ms = interval_ms.min(total_ms - elapsed);
            std::thread::sleep(Duration::from_millis(sleep_ms));
            elapsed += sleep_ms;
        }

        // Explicitly drop the stream to flush callbacks.
        drop(stream);

        // Check if any callback error was recorded.
        if let Some(err) = err_occurred.lock().unwrap().take() {
            return Err(AudioError::Cpal(err));
        }

        let float_samples = Arc::try_unwrap(samples)
            .expect("no other owner")
            .into_inner()
            .unwrap();

        // Quantise f32 → i16.
        let i16_samples: Vec<i16> = float_samples
            .iter()
            .map(|&s| (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16)
            .collect();

        let buffer = AudioBuffer::new(i16_samples, actual_rate, actual_chans);

        // Optionally write a debug WAV file.
        if let Err(e) = Self::write_debug_wav(&buffer) {
            log::warn!("Could not write debug WAV: {}", e);
        }

        Ok(buffer)
    }

    // ── Private helpers ───────────────────────────────────────────────────────

    /// Build a `cpal` input stream dispatched on the runtime sample format.
    fn build_stream(
        device: &cpal::Device,
        config: &StreamConfig,
        format: SampleFormat,
        samples: Arc<Mutex<Vec<f32>>>,
        err_store: Arc<Mutex<Option<String>>>,
    ) -> Result<cpal::Stream, AudioError> {
        let err_cb = {
            let err_store = Arc::clone(&err_store);
            move |e: cpal::StreamError| {
                log::error!("cpal stream error: {}", e);
                *err_store.lock().unwrap() = Some(e.to_string());
            }
        };

        let stream = match format {
            SampleFormat::F32 => {
                let s = Arc::clone(&samples);
                device.build_input_stream(
                    config,
                    move |data: &[f32], _| {
                        s.lock().unwrap().extend_from_slice(data);
                    },
                    err_cb,
                    None,
                )
            }
            SampleFormat::I16 => {
                let s = Arc::clone(&samples);
                device.build_input_stream(
                    config,
                    move |data: &[i16], _| {
                        let converted: Vec<f32> = data
                            .iter()
                            .map(|&v| v as f32 / i16::MAX as f32)
                            .collect();
                        s.lock().unwrap().extend(converted);
                    },
                    err_cb,
                    None,
                )
            }
            SampleFormat::U16 => {
                let s = Arc::clone(&samples);
                device.build_input_stream(
                    config,
                    move |data: &[u16], _| {
                        let converted: Vec<f32> = data
                            .iter()
                            .map(|&v| (v as f32 / u16::MAX as f32) * 2.0 - 1.0)
                            .collect();
                        s.lock().unwrap().extend(converted);
                    },
                    err_cb,
                    None,
                )
            }
            other => {
                return Err(AudioError::UnsupportedFormat(format!("{:?}", other)))
            }
        }
        .map_err(|e| AudioError::StreamBuild(e.to_string()))?;

        Ok(stream)
    }

    /// Write a debug WAV to `last_recording.wav` for offline inspection.
    fn write_debug_wav(buffer: &AudioBuffer) -> Result<(), AudioError> {
        use hound::{SampleFormat as HoundFmt, WavSpec, WavWriter};

        let spec = WavSpec {
            channels:        buffer.channels,
            sample_rate:     buffer.sample_rate,
            bits_per_sample: 16,
            sample_format:   HoundFmt::Int,
        };

        let mut writer = WavWriter::create("last_recording.wav", spec)
            .map_err(|e| AudioError::WavWrite(e.to_string()))?;

        for &s in &buffer.samples {
            writer
                .write_sample(s)
                .map_err(|e| AudioError::WavWrite(e.to_string()))?;
        }

        writer
            .finalize()
            .map_err(|e| AudioError::WavWrite(e.to_string()))?;

        log::debug!("Debug WAV written to last_recording.wav");
        Ok(())
    }
}
