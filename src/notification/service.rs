//! Abstract interface for notification delivery services.

use async_trait::async_trait;
use crate::error::NotificationError;

// ─────────────────────────────────────────────────────────────────────────────
// NotificationPayload
// ─────────────────────────────────────────────────────────────────────────────

/// Everything a notification service needs to deliver a message.
#[derive(Debug, Clone)]
pub struct NotificationPayload {
    /// E.164-formatted destination phone number (e.g. `+12025551234`).
    pub to: String,
    /// Human-readable notification body.
    pub body: String,
}

// ─────────────────────────────────────────────────────────────────────────────
// NotificationService trait
// ─────────────────────────────────────────────────────────────────────────────

/// A service that delivers a notification to the user.
///
/// Currently the only transport is SMS, but the trait can be extended to
/// support push notifications, email, etc.
#[async_trait]
pub trait NotificationService: Send + Sync {
    /// Send a notification described by `payload`.
    async fn send(
        &self,
        payload: &NotificationPayload,
    ) -> Result<(), NotificationError>;
}
