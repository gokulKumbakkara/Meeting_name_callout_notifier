//! Notification delivery sub-system.
//!
//! Exposes:
//! - [`NotificationService`] — the async trait all providers must implement.
//! - [`NotificationPayload`] — the data passed to a delivery call.
//! - [`TwilioService`] — Twilio SMS implementation.

mod service;
mod twilio;

pub use service::{NotificationPayload, NotificationService};
pub use twilio::TwilioService;
