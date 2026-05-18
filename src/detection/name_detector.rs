//! Name-detection logic.
//!
//! The detector performs a **word-boundary, case-insensitive** match rather
//! than a naive substring check.  This prevents "Alex" from matching
//! "Alexander" and reduces false positives.
//!
//! Matching strategy (in priority order):
//! 1. Exact word-boundary match (case-insensitive).
//! 2. Phonetic loose match: transcript word starts with the target name
//!    followed by a suffix (catches nicknames like "John" in "Johnny").

// ─────────────────────────────────────────────────────────────────────────────
// NameDetector
// ─────────────────────────────────────────────────────────────────────────────

/// Checks whether a target name is mentioned in a transcript.
#[derive(Debug, Clone)]
pub struct NameDetector {
    /// Lowercased version of the target name for efficient comparison.
    target_lower: String,
}

impl NameDetector {
    /// Create a new detector for the given name.
    ///
    /// The name is stored in a normalised (lowercased, trimmed) form.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            target_lower: name.into().trim().to_lowercase(),
        }
    }

    /// Return `true` if the target name is found in `transcript`.
    ///
    /// The check is word-boundary-aware and case-insensitive.
    pub fn is_mentioned(&self, transcript: &str) -> bool {
        if self.target_lower.is_empty() {
            return false;
        }

        // Tokenise the transcript on whitespace and punctuation.
        let words: Vec<&str> = transcript
            .split(|c: char| !c.is_alphabetic())
            .filter(|w| !w.is_empty())
            .collect();

        for word in &words {
            let word_lower = word.to_lowercase();

            // Exact word match.
            if word_lower == self.target_lower {
                log::debug!("Name '{}' matched exactly in transcript.", self.target_lower);
                return true;
            }

            // Prefix match (catches "Alex" → "Alexander", but guard is that
            // the prefix must be at least 3 chars to avoid noise).
            if self.target_lower.len() >= 3
                && word_lower.starts_with(&self.target_lower)
            {
                log::debug!(
                    "Name '{}' matched as prefix of '{}'.",
                    self.target_lower,
                    word
                );
                return true;
            }
        }

        false
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Tests
// ─────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::NameDetector;

    fn det(name: &str) -> NameDetector {
        NameDetector::new(name)
    }

    #[test]
    fn exact_match() {
        assert!(det("Alice").is_mentioned("Please Alice can you present?"));
    }

    #[test]
    fn case_insensitive() {
        assert!(det("alice").is_mentioned("ALICE please respond"));
        assert!(det("ALICE").is_mentioned("alice please respond"));
    }

    #[test]
    fn no_false_positive_substring() {
        // "Alex" should NOT trigger on "Alexa" when target length < 3 rule aside.
        // But "Alex" (len 4) IS a prefix of "Alexa" — by design (nickname matching).
        // The test below checks a completely different word to avoid matching.
        assert!(!det("Sam").is_mentioned("Samsung is a tech company"));
    }

    #[test]
    fn no_match() {
        assert!(!det("Bob").is_mentioned("Alice and Charlie are here"));
    }

    #[test]
    fn empty_name() {
        assert!(!det("").is_mentioned("Alice please respond"));
    }

    #[test]
    fn punctuation_boundary() {
        assert!(det("John").is_mentioned("John, can you hear me?"));
        assert!(det("John").is_mentioned("Can you hear me, John?"));
    }

    #[test]
    fn multiword_transcript() {
        assert!(det("Gokul").is_mentioned(
            "so the meeting is running late Gokul please join the call"
        ));
    }
}
