//! Twilio SMS notification service.
//!
//! Sends an SMS via the Twilio Messaging REST API using HTTP Basic Auth
//! (Account SID + Auth Token).
//!
//! # Reference
//! <https://www.twilio.com/docs/messaging/api/message-resource#create-a-message-resource>

use async_trait::async_trait;
use reqwest::{Client, StatusCode};
use serde::Deserialize;

use crate::error::NotificationError;
use crate::notification::service::{NotificationPayload, NotificationService};

// ─────────────────────────────────────────────────────────────────────────────
// Response shapes
// ─────────────────────────────────────────────────────────────────────────────

/// Subset of the Twilio message response we care about.
#[derive(Debug, Deserialize)]
struct TwilioMessageResponse {
    sid:          String,
    status:       String,
    error_code:   Option<u32>,
    error_message: Option<String>,
}

// ─────────────────────────────────────────────────────────────────────────────
// TwilioService
// ─────────────────────────────────────────────────────────────────────────────

/// Delivers SMS notifications via Twilio.
pub struct TwilioService {
    account_sid: String,
    auth_token:  String,
    from_number: String,
    client:      Client,
}

impl TwilioService {
    /// Construct a new Twilio service.
    ///
    /// - `account_sid`  — Twilio Account SID (starts with `AC`)
    /// - `auth_token`   — Twilio Auth Token
    /// - `from_number`  — E.164 Twilio number that sends the SMS
    pub fn new(
        account_sid: impl Into<String>,
        auth_token:  impl Into<String>,
        from_number: impl Into<String>,
    ) -> Self {
        Self {
            account_sid: account_sid.into(),
            auth_token:  auth_token.into(),
            from_number: from_number.into(),
            client:      Client::new(),
        }
    }

    fn endpoint(&self) -> String {
        format!(
            "https://api.twilio.com/2010-04-01/Accounts/{}/Messages.json",
            self.account_sid
        )
    }
}

#[async_trait]
impl NotificationService for TwilioService {
    async fn send(
        &self,
        payload: &NotificationPayload,
    ) -> Result<(), NotificationError> {
        log::info!(
            "Sending SMS to {} via Twilio (from {})",
            payload.to,
            self.from_number
        );

        let params = [
            ("To",   payload.to.as_str()),
            ("From", self.from_number.as_str()),
            ("Body", payload.body.as_str()),
        ];

        let response = self
            .client
            .post(self.endpoint())
            .basic_auth(&self.account_sid, Some(&self.auth_token))
            .form(&params)
            .send()
            .await?;

        let status = response.status();

        if status == StatusCode::CREATED || status == StatusCode::OK {
            let body: TwilioMessageResponse = response
                .json()
                .await
                .map_err(|e| NotificationError::ParseError(e.to_string()))?;

            // Twilio can return HTTP 201 but still include an error code in body.
            if let Some(code) = body.error_code {
                return Err(NotificationError::ApiError {
                    status: status.as_u16(),
                    message: format!(
                        "Twilio error {}: {}",
                        code,
                        body.error_message.unwrap_or_default()
                    ),
                });
            }

            log::info!(
                "SMS sent successfully — SID: {}, status: {}",
                body.sid,
                body.status
            );
            Ok(())
        } else {
            let raw = response.text().await.unwrap_or_default();
            Err(NotificationError::ApiError {
                status: status.as_u16(),
                message: raw,
            })
        }
    }
}
