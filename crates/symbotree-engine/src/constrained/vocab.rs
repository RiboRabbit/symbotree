//! Structural token vocabulary for SurgeryIntent constrained decoding.
//!
//! Tokens are the atomic units of the Protocol Buffer / abstract command
//! contract the Local AST Surgery Decoder consumes. Hallucination tokens
//! (Markdown, raw C/C++ syntax, prose fences) live in the same vocab so logit
//! masking can drive their probability to absolute zero.

use serde::{Deserialize, Serialize};

use super::schema::{TOKEN_CONTINUE, TOKEN_END, TOKEN_EXCISE, TOKEN_INJECT, TOKEN_REPLACE};

/// Tokens a high-temperature unconstrained LLM tends to emit — kept in the
/// vocab so the mask can zero them explicitly during stress tests.
pub const HALLUCINATION_TOKENS: &[&str] = &[
    "```",
    "```cpp",
    "```json",
    "```c",
    "markdown",
    "strcpy(dst, src);",
    "int main() {",
    "return 0;",
    "#include <stdio.h>",
    "malloc(n)",
    "char* ",
    "Here is the fixed code:",
    "**Answer**",
    "<think>",
    "```rust",
    "fn main() {",
    "println!",
    "def ",
    "class ",
];

/// One vocab entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VocabToken {
    pub id: u32,
    pub text: String,
    /// True for Markdown / raw-syntax / prose tokens that must never survive
    /// logit masking.
    pub is_hallucination: bool,
}

/// Closed vocabulary the constrained decoder samples over.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructuralVocab {
    tokens: Vec<VocabToken>,
}

impl StructuralVocab {
    /// Build the SurgeryIntent contract vocabulary from candidate hashes and
    /// replacement kinds present in the current attention context.
    pub fn for_context(
        hashes: &[String],
        replacement_kinds: &[&str],
        rationales: &[String],
    ) -> Self {
        let mut texts: Vec<(String, bool)> = Vec::new();

        // Schema control / operation tokens.
        for t in [
            TOKEN_CONTINUE,
            TOKEN_END,
            TOKEN_EXCISE,
            TOKEN_INJECT,
            TOKEN_REPLACE,
            "target_hash",
            "operation",
            "rationale",
            "replacement_kind",
        ] {
            texts.push((t.into(), false));
        }

        for h in hashes {
            texts.push((h.clone(), false));
        }

        for kind in replacement_kinds {
            texts.push(((*kind).into(), false));
        }
        for kind in crate::constrained::schema::ALLOWED_REPLACEMENT_KINDS {
            texts.push(((*kind).into(), false));
        }

        for rationale in rationales {
            texts.push((rationale.clone(), false));
        }

        // Explicit hallucination tokens — present so masking can zero them.
        for t in HALLUCINATION_TOKENS {
            texts.push(((*t).into(), true));
        }

        // Dedup preserving first (non-hallucination wins if both).
        let mut seen = std::collections::HashMap::<String, usize>::new();
        let mut tokens: Vec<VocabToken> = Vec::new();
        for (text, is_hallucination) in texts {
            if text.is_empty() {
                continue;
            }
            if let Some(&idx) = seen.get(&text) {
                if !is_hallucination {
                    tokens[idx].is_hallucination = false;
                }
                continue;
            }
            let id = tokens.len() as u32;
            seen.insert(text.clone(), tokens.len());
            tokens.push(VocabToken {
                id,
                text,
                is_hallucination,
            });
        }

        Self { tokens }
    }

    pub fn len(&self) -> usize {
        self.tokens.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tokens.is_empty()
    }

    pub fn tokens(&self) -> &[VocabToken] {
        &self.tokens
    }

    pub fn get(&self, id: u32) -> Option<&VocabToken> {
        self.tokens.get(id as usize)
    }

    pub fn text_of(&self, id: u32) -> Option<&str> {
        self.get(id).map(|t| t.text.as_str())
    }

    pub fn id_of(&self, text: &str) -> Option<u32> {
        self.tokens.iter().find(|t| t.text == text).map(|t| t.id)
    }

    pub fn hallucination_ids(&self) -> Vec<u32> {
        self.tokens
            .iter()
            .filter(|t| t.is_hallucination)
            .map(|t| t.id)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vocab_includes_hallucinations_and_schema() {
        let v = StructuralVocab::for_context(
            &["abcd".into()],
            &["secure_copy"],
            &["replace insecure node".into()],
        );
        assert!(v.id_of("target_hash").is_some());
        assert!(v.id_of("excise").is_some());
        assert!(v.id_of("secure_copy").is_some());
        assert!(v.id_of("```").is_some());
        assert!(v.id_of("strcpy(dst, src);").is_some());
        let tok = v.get(v.id_of("```").unwrap()).unwrap();
        assert!(tok.is_hallucination);
    }
}
