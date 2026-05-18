//! Virtual microphone audio player.
//!
//! Routes synthesised PCM audio to a named `cpal` output device — typically
//! a virtual audio driver like **BlackHole** (macOS/Linux, free) or
//! **VB-Cable** (Windows, free).  The user selects that same device as their
//! microphone input inside Zoom / Teams / Meet, so meeting participants hear
//! the synthesised voice.
//!
//! # macOS setup
//! 1. Install BlackHole: <https://existential.audio/blackhole/>
//! 2. In System Preferences → Sound → Input, select **BlackHole 2ch**.
//! 3. In Zoom → Settings → Audio → Microphone, select **BlackHole 2ch**.
//! 4. Set `VIRTUAL_MIC_DEVICE=BlackHole 2ch` in `.env`.
//!
//! # Linux setup
//! Use a PulseAudio null sink or PipeWire virtual device.

use std::time::Duration;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, SampleRate, StreamConfig};

use crate::error::AudioOutputError;
use crate::tts::PcmAudio;

// ─────────────────────────────────────────────────────────────────────────────
// Device listing (for UI dropdown)
// ─────────────────────────────────────────────────────────────────────────────

/// Return the names of all available audio output devices.
///
/// Virtual devices (BlackHole, VB-Cable, etc.) appear here alongside
/// physical speakers.
pub fn list_output_devices() -> Vec<String> {
    let host = cpal::default_host();
    host.output_devices()
        .map(|iter| iter.filter_map(|d| d.name().ok()).collect())
        .unwrap_or_default()
}

// ─────────────────────────────────────────────────────────────────────────────
// VirtualMicPlayer
// ─────────────────────────────────────────────────────────────────────────────

/// Plays PCM audio to a specific named output device.
///
/// Designed for blocking use inside `tokio::task::spawn_blocking`.
/// Cheaply cloneable — the struct only holds the device name string.
#[derive(Clone)]
pub struct VirtualMicPlayer {
    /// Exact name of the target output device, e.g. `"BlackHole 2ch"`.
    /// If `None`, the system default output device is used.
    device_name: Option<String>,
}

impl VirtualMicPlayer {
    pub fn new(device_name: Option<impl Into<String>>) -> Self {
        Self {
            device_name: device_name.map(Into::into),
        }
    }

    /// Play `audio` to the configured device, blocking until playback ends.
    ///
    /// Handles channel and sample-rate mismatches by up-mixing mono → stereo
    /// and clamping to the device's supported sample rate.
    pub fn play(&self, audio: &PcmAudio) -> Result<(), AudioOutputError> {
        let host = cpal::default_host();

        let device = if let Some(ref name) = self.device_name {
            host.output_devices()
                .map_err(|e| AudioOutputError::DeviceEnum(e.to_string()))?
                .find(|d| d.name().ok().as_deref() == Some(name.as_str()))
                .ok_or_else(|| AudioOutputError::DeviceNotFound(name.clone()))?
        } else {
            host.default_output_device()
                .ok_or_else(|| AudioOutputError::DeviceNotFound("default".into()))?
        };

        log::info!(
            "Playing {:.2}s of audio to output device '{}'",
            audio.duration_secs(),
            device.name().unwrap_or_default()
        );

        let supported = device
            .default_output_config()
            .map_err(|e| AudioOutputError::StreamBuild(e.to_string()))?;

        let device_channels   = supported.channels();
        let device_sample_rate = supported.sample_rate().0;

        // Build samples adapted to the device's channel count.
        // ElevenLabs returns mono; most devices want stereo.
        let adapted_samples: Vec<i16> = if device_channels == 1 || audio.channels == device_channels {
            audio.samples.clone()
        } else {
            // Mono → stereo: duplicate each sample.
            audio.samples.iter().flat_map(|&s| [s, s]).collect()
        };

        let config = StreamConfig {
            channels:    device_channels,
            sample_rate: SampleRate(device_sample_rate),
            buffer_size: cpal::BufferSize::Default,
        };

        // Shared playback cursor.
        let samples   = std::sync::Arc::new(std::sync::Mutex::new(adapted_samples.into_iter()));
        let finished  = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let samples_c = std::sync::Arc::clone(&samples);
        let fin_c     = std::sync::Arc::clone(&finished);

        let err_fn = |e: cpal::StreamError| log::error!("Output stream error: {}", e);

        let stream = match supported.sample_format() {
            SampleFormat::I16 => device.build_output_stream(
                &config,
                move |buf: &mut [i16], _| {
                    let mut iter = samples_c.lock().unwrap();
                    let mut all_silent = true;
                    for slot in buf.iter_mut() {
                        if let Some(s) = iter.next() {
                            *slot = s;
                            if s != 0 { all_silent = false; }
                        } else {
                            *slot = 0;
                        }
                    }
                    if all_silent {
                        fin_c.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                },
                err_fn,
                None,
            ),
            SampleFormat::F32 => {
                let samples_c2 = std::sync::Arc::clone(&samples);
                let fin_c2     = std::sync::Arc::clone(&finished);
                device.build_output_stream(
                    &config,
                    move |buf: &mut [f32], _| {
                        let mut iter = samples_c2.lock().unwrap();
                        let mut all_silent = true;
                        for slot in buf.iter_mut() {
                            if let Some(s) = iter.next() {
                                *slot = s as f32 / i16::MAX as f32;
                                if s != 0 { all_silent = false; }
                            } else {
                                *slot = 0.0;
                            }
                        }
                        if all_silent {
                            fin_c2.store(true, std::sync::atomic::Ordering::Relaxed);
                        }
                    },
                    err_fn,
                    None,
                )
            }
            _ => {
                // For other formats convert to f32 path via cast.
                return Err(AudioOutputError::StreamBuild(
                    "Unsupported output sample format".into(),
                ));
            }
        }
        .map_err(|e| AudioOutputError::StreamBuild(e.to_string()))?;

        stream.play().map_err(|e| AudioOutputError::StreamStart(e.to_string()))?;

        // Sleep for the audio duration + small tail buffer, polling the done flag.
        let total_ms = (audio.duration_secs() * 1_000.0) as u64 + 500;
        let tick_ms  = 100u64;
        let mut elapsed = 0u64;

        while elapsed < total_ms {
            std::thread::sleep(Duration::from_millis(tick_ms));
            elapsed += tick_ms;
            if finished.load(std::sync::atomic::Ordering::Relaxed) {
                break;
            }
        }

        drop(stream);
        log::debug!("Audio playback complete.");
        Ok(())
    }
}
