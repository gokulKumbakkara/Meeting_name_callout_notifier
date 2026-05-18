//! LLM provider selection — the user-facing enum and factory.

use crate::llm::{openai_compat::OpenAiCompatLlm, service::LlmService};

// ─────────────────────────────────────────────────────────────────────────────
// LlmProvider enum
// ─────────────────────────────────────────────────────────────────────────────

/// Supported LLM providers.
///
/// Extend this enum (and [`LlmProvider::build`]) to add new backends —
/// no other code needs changing.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LlmProvider {
    /// Groq — free tier, ultra-low latency. Default.
    Groq,
    /// OpenAI — GPT-4o / GPT-4o-mini.
    OpenAi,
    /// Any server speaking the OpenAI Chat Completion protocol
    /// (Ollama, LM Studio, vLLM, etc.).
    Custom { base_url: String },
}

impl LlmProvider {
    /// Human-readable display name shown in the UI.
    pub fn display_name(&self) -> &str {
        match self {
            Self::Groq              => "Groq (free)",
            Self::OpenAi            => "OpenAI",
            Self::Custom { .. }    => "Custom (OAI-compat)",
        }
    }

    /// Default model for this provider.
    pub fn default_model(&self) -> &str {
        match self {
            Self::Groq           => "llama-3.3-70b-versatile",
            Self::OpenAi         => "gpt-4o-mini",
            Self::Custom { .. }  => "default",
        }
    }

    /// All well-known providers (for the UI picker).
    pub fn all() -> &'static [LlmProvider] {
        &[LlmProvider::Groq, LlmProvider::OpenAi]
    }

    /// Construct a boxed [`LlmService`] from this provider's credentials.
    pub fn build(
        &self,
        api_key: impl Into<String>,
        model:   impl Into<String>,
    ) -> Box<dyn LlmService> {
        let api_key = api_key.into();
        let model   = model.into();

        match self {
            Self::Groq => Box::new(OpenAiCompatLlm::groq(api_key, model)),
            Self::OpenAi => Box::new(OpenAiCompatLlm::openai(api_key, model)),
            Self::Custom { base_url } => {
                Box::new(OpenAiCompatLlm::custom(base_url, api_key, model, 512, 0.7))
            }
        }
    }
}

impl std::fmt::Display for LlmProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.display_name())
    }
}
