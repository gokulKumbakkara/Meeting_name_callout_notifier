//! Virtual microphone audio output sub-system.
//!
//! Exposes:
//! - [`VirtualMicPlayer`]   — routes PCM audio to a named output device.
//! - [`list_output_devices`] — enumerate output devices for the UI dropdown.

mod player;

pub use player::{list_output_devices, VirtualMicPlayer};
