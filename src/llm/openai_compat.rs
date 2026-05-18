//! OpenAI-compatible chat-completion client.
//!
//! A single struct that works with **any** provider that speaks the OpenAI
//! Chat Completion REST API — including:
//!
//! | Provider | Base URL |
//! |---|---|
//! | Groq  | `https://api.groq.com/openai/v1` |
//! | OpenAI | `https://api.openai.com/v1` |
//! | Ollama (local) | `http://localhost:11434/v1` |
//! | Any other OAI-compat server | custom |
//!
//! # Reference
//! <https://platform.openai.com/docs/api-reference/chat>

use async_trait::async_trait;
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};

use crate::context::ChatMessage;
use crate::error::LlmError;
use crate::llm::service::LlmService;

// ─────────────────────────────────────────────────────────────────────────────
// Request / response shapes
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
struct ChatRequest<'a> {
    model:       &'a str,
    messages:    &'a [ChatMessage],
    /// Keep responses concise for meeting use-cases.
    max_tokens:  u32,
    temperature: f32,
}

#[derive(Debug, Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
}

#[derive(Debug, Deserialize)]
struct Choice {
    message: ChoiceMessage,
}

#[derive(Debug, Deserialize)]
struct ChoiceMessage {
    content: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ErrorEnvelope {
    error: ErrorBody,
}

#[derive(Debug, Deserialize)]
struct ErrorBody {
    message: String,
}

// ─────────────────────────────────────────────────────────────────────────────
// OpenAiCompatLlm
// ─────────────────────────────────────────────────────────────────────────────

/// Generic OpenAI-compatible chat completion client.
pub struct OpenAiCompatLlm {
    base_url:    String,
    api_key:     String,
    model:       String,
    max_tokens:  u32,
    temperature: f32,
    client:      Client,
}

impl OpenAiCompatLlm {
    // ── Named constructors ────────────────────────────────────────────────────

    /// Groq — free tier, extremely fast inference.
    ///
    /// Recommended models: `llama-3.3-70b-versatile`, `llama-3.1-8b-instant`
    pub fn groq(api_key: impl Into<String>, model: impl Into<String>) -> Self {
        Self::custom(
            "https://api.groq.com/openai/v1",
            api_key,
            model,
            512,
            0.7,
        )
    }

    /// OpenAI — GPT-4o / GPT-4o-mini.
    pub fn openai(api_key: impl Into<String>, model: impl Into<String>) -> Self {
        Self::custom(
            "https://api.openai.com/v1",
            api_key,
            model,
            512,
            0.7,
        )
    }

    /// Custom base URL — covers Ollama and any other OAI-compatible server.
    pub fn custom(
        base_url:    impl Into<String>,
        api_key:     impl Into<String>,
        model:       impl Into<String>,
        max_tokens:  u32,
        temperature: f32,
    ) -> Self {
        Self {
            base_url:    base_url.into().trim_end_matches('/').to_owned(),
            api_key:     api_key.into(),
            model:       model.into(),
            max_tokens,
            temperature,
            client:      Client::new(),
        }
    }
}

#[async_trait]
impl LlmService for OpenAiCompatLlm {
    async fn complete(&self, messages: &[ChatMessage]) -> Result<String, LlmError> {
        let url = format!("{}/chat/completions", self.base_url);

        log::debug!(
            "LLM request to {} | model={} | {} messages",
            self.base_url,
            self.model,
            messages.len()
        );

        let body = ChatRequest {
            model:       &self.model,
            messages,
            max_tokens:  self.max_tokens,
            temperature: self.temperature,
        };

        let response = self
            .client
            .post(&url)
            .bearer_auth(&self.api_key)
            .json(&body)
            .send()
            .await?;

        let status = response.status();

        if status == StatusCode::OK {
            let resp: ChatResponse = response
                .json()
                .await
                .map_err(|e| LlmError::ParseError(e.to_string()))?;

            let text = resp
                .choices
                .into_iter()
                .next()
                .and_then(|c| c.message.content)
                .unwrap_or_default();

            let text = text.trim().to_owned();
            if text.is_empty() {
                return Err(LlmError::EmptyResponse);
            }

            log::info!("LLM response: {}", text);
            Ok(text)
        } else {
            let raw = response.text().await.unwrap_or_default();
            let message = serde_json::from_str::<ErrorEnvelope>(&raw)
                .map(|e| e.error.message)
                .unwrap_or(raw);

            Err(LlmError::ApiError {
                status:  status.as_u16(),
                message,
            })
        }
    }
}
