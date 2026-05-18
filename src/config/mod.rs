//! Configuration module.
//!
//! All application settings are loaded once at startup from environment
//! variables (optionally sourced from a `.env` file via `dotenvy`).
//! The resulting [`Settings`] struct is immutable and cheaply `Clone`-able.

mod settings;

pub use settings::Settings;
