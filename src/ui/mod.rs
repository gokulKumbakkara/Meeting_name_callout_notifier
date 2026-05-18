//! User interface sub-system.
//!
//! Exposes:
//! - [`AppWindow`] — the main egui/eframe application window.
//! - [`theme`] — custom visual theme helpers.

mod app_window;
pub mod theme;

pub use app_window::AppWindow;
