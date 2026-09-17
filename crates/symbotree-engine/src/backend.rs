//! LLM backends for structural-intent interpretation (ENGINE-401).
//!
//! Backends consume a thresholded [`RankedSymbolStream`] (plus optional
//! attention hits) and emit **only** [`SurgeryIntent`] values. They are
//! explicitly stripped of direct syntax generation responsibility: no
//! source text, no patches, no token logits for raw code.

use crate::attention::{is_alloc_name, is_insecure_name, AttentionHit};
use serde::{Deserialize, Serialize};
use symbotree_core::{NodeHash, SurgeryIntent, SurgeryOp};
use symbotree_stream::{IntentOp, RankedSymbol, RankedSymbolStream};
use thiserror::Error;

/// Which physical/runtime backend the router selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackendKind {
    /// Deterministic offline mock (CI / dress-rehearsal).
    Mock,
    /// Local GPU LLM (Llama-3 / Mistral class). Falls back to mock when
    /// unavailable so CI stays deterministic.
    Local,
    /// Cloud LLM (GPT-4o / Claude class). Falls back to mock without credentials.
    Cloud,
}

#[derive(Debug, Error)]
pub enum BackendError {
    #[error("backend `{kind:?}` refused to emit syntax; structural intents only")]
    SyntaxForbidden { kind: BackendKind },
    #[error("backend `{kind:?}` produced no structural intents from the stream")]
    EmptyIntents { kind: BackendKind },
    #[error("backend `{kind:?}` unavailable: {reason}")]
    Unavailable { kind: BackendKind, reason: String },
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

/// Capability envelope used by the router to pick Local vs Cloud.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapabilityRequirements {
    /// Estimated symbolic context tokens (not raw source tokens).
    pub context_tokens: u32,
    /// Prefer keeping code-derived structure on-box (privacy / air-gap).
    pub require_local: bool,
    /// Needs a larger reasoning window than typical local VRAM allows.
    pub needs_large_context: bool,
    /// Needs tool / function-calling style structured output.
    pub needs_structured_tools: bool,
    /// Soft VRAM estimate available on the local device (bytes). `None` = unknown.
    pub local_vram_bytes: Option<u64>,
}

impl Default for CapabilityRequirements {
    fn default() -> Self {
        Self {
            context_tokens: 2048,
            require_local: false,
            needs_large_context: false,
            needs_structured_tools: true,
            local_vram_bytes: None,
        }
    }
}

impl CapabilityRequirements {
    pub fn from_stream(stream: &RankedSymbolStream) -> Self {
        let context_tokens = (stream.symbols.len() as u32).saturating_mul(8).max(64);
        Self {
            context_tokens,
            require_local: false,
            needs_large_context: context_tokens > 8192,
            needs_structured_tools: true,
            local_vram_bytes: None,
        }
    }
}

/// Contract every ENGINE-401 backend must satisfy.
pub trait IntentBackend: Send + Sync {
    fn kind(&self) -> BackendKind;

    /// Backend that actually produced intents. Defaults to [`Self::kind`].
    /// Cloud/Local override this to [`BackendKind::Mock`] while interpret
    /// still delegates (ENGINE-405: no authority laundering).
    fn actual_kind(&self) -> BackendKind {
        self.kind()
    }

    /// Interpret a ranked/thresholded symbol stream into abstract surgery intents.
    fn interpret(
        &self,
        stream: &RankedSymbolStream,
        attention: &[AttentionHit],
    ) -> Result<Vec<SurgeryIntent>, BackendError>;
}

/// Deterministic mock backend suitable for CI. Maps insecure / alloc /
/// risk-bearing symbols onto [`SurgeryOp`] intents against their [`NodeHash`].
#[derive(Debug, Default, Clone)]
pub struct MockBackend;

impl IntentBackend for MockBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::Mock
    }

    fn interpret(
        &self,
        stream: &RankedSymbolStream,
        attention: &[AttentionHit],
    ) -> Result<Vec<SurgeryIntent>, BackendError> {
        let mut intents = Vec::new();
        let mut seen = std::collections::HashSet::new();

        // Prefer attention hits (already compact / GPU-focused), then full stream.
        for hit in attention {
            if let Some(ranked) = stream
                .symbols
                .iter()
                .find(|s| s.symbol.node_id == hit.node_id)
            {
                push_symbol_intent(ranked, &mut seen, &mut intents);
            } else if let Some(intent) = intent_for_hit(hit) {
                if seen.insert(hit.hash.0.clone()) {
                    intents.push(intent);
                }
            }
        }
        for ranked in &stream.symbols {
            push_symbol_intent(ranked, &mut seen, &mut intents);
        }

        // ENGINE-405: a completed search with no supported pattern is success,
        // not a backend crash and not a proof of safety. Callers read
        // `no_supported_match` on the routing report.
        Ok(intents)
    }
}

fn push_symbol_intent(
    ranked: &RankedSymbol,
    seen: &mut std::collections::HashSet<String>,
    intents: &mut Vec<SurgeryIntent>,
) {
    let Some(hash) = ranked.symbol.hash.clone() else {
        return;
    };
    if !seen.insert(hash.0.clone()) {
        return;
    }
    if let Some(intent) = intent_for_symbol(ranked, &hash) {
        intents.push(intent);
    }
}

fn intent_for_hit(hit: &AttentionHit) -> Option<SurgeryIntent> {
    let name = hit.name.as_deref().unwrap_or("");
    let lower = name.to_ascii_lowercase();
    if is_insecure_name(&lower) {
        return Some(SurgeryIntent {
            target_hash: hit.hash.clone(),
            operation: SurgeryOp::Replace {
                replacement_kind: "secure_copy".into(),
            },
            rationale: format!("replace insecure node `{name}` with secure node secure_copy"),
        });
    }
    // ENGINE-402: risk-check Semantic Anchors must not be rewritten to
    // secure_alloc — that would excise the Boolean RiskCheckPassed boundary.
    if lower.contains("risk") {
        return Some(SurgeryIntent {
            target_hash: hit.hash.clone(),
            operation: SurgeryOp::Inject {
                replacement_kind: "risk_guard".into(),
            },
            rationale: format!("inject risk_guard beside risk-bearing node `{name}`"),
        });
    }
    if is_alloc_name(&lower) || hit.is_anchor {
        return Some(SurgeryIntent {
            target_hash: hit.hash.clone(),
            operation: SurgeryOp::Replace {
                replacement_kind: "secure_alloc".into(),
            },
            rationale: format!("replace allocation/anchor `{name}` with secure_alloc"),
        });
    }
    None
}

fn intent_for_symbol(ranked: &RankedSymbol, hash: &NodeHash) -> Option<SurgeryIntent> {
    let name = ranked.symbol.name.as_deref().unwrap_or("");
    let lower = name.to_ascii_lowercase();

    if matches!(ranked.symbol.op, IntentOp::Call | IntentOp::Func) && is_insecure_name(&lower) {
        return Some(SurgeryIntent {
            target_hash: hash.clone(),
            operation: SurgeryOp::Replace {
                replacement_kind: "secure_copy".into(),
            },
            rationale: format!(
                "replace node {} (`{name}`) with secure node secure_copy",
                hash.as_str()
            ),
        });
    }

    // Prefer risk_guard injection over generic anchor→secure_alloc so the
    // ENGINE-402 RiskCheckPassed boundary stays intact for sound proposals.
    if lower.contains("risk") && matches!(ranked.symbol.op, IntentOp::Func | IntentOp::Call) {
        return Some(SurgeryIntent {
            target_hash: hash.clone(),
            operation: SurgeryOp::Inject {
                replacement_kind: "risk_guard".into(),
            },
            rationale: format!("inject risk_guard beside risk-bearing node `{name}`"),
        });
    }

    if (matches!(ranked.symbol.op, IntentOp::Call | IntentOp::Func) && is_alloc_name(&lower))
        || ranked.is_anchor
            && matches!(
                ranked.symbol.op,
                IntentOp::Call | IntentOp::Func | IntentOp::Anchor
            )
            && !lower.contains("risk")
    {
        return Some(SurgeryIntent {
            target_hash: hash.clone(),
            operation: SurgeryOp::Replace {
                replacement_kind: "secure_alloc".into(),
            },
            rationale: format!(
                "replace node {} (`{name}`) with secure node secure_alloc",
                hash.as_str()
            ),
        });
    }

    None
}

/// Local LLM backend. Without a real model/GPU it delegates to [`MockBackend`]
/// so CI remains offline-deterministic. Real weights would only run compact
/// symbolic attention — never full-source generation.
#[derive(Debug, Clone)]
pub struct LocalLlmBackend {
    pub model_id: String,
    pub available: bool,
    mock: MockBackend,
}

impl Default for LocalLlmBackend {
    fn default() -> Self {
        Self {
            model_id: std::env::var("SYMBOTREE_LOCAL_LLM")
                .unwrap_or_else(|_| "llama-3-mock".into()),
            available: std::env::var_os("SYMBOTREE_LOCAL_LLM_AVAILABLE").is_some(),
            mock: MockBackend,
        }
    }
}

impl IntentBackend for LocalLlmBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::Local
    }

    fn actual_kind(&self) -> BackendKind {
        BackendKind::Mock
    }

    fn interpret(
        &self,
        stream: &RankedSymbolStream,
        attention: &[AttentionHit],
    ) -> Result<Vec<SurgeryIntent>, BackendError> {
        if !self.available {
            // Explicit fallback path — never invent syntax offline.
            return self.mock.interpret(stream, attention);
        }
        // A real local runtime would bind llama.cpp / candle here. Until that
        // wiring exists, refuse rather than emit raw code.
        Err(BackendError::Unavailable {
            kind: BackendKind::Local,
            reason: format!(
                "model `{}` selected but no local runtime is linked; use mock fallback",
                self.model_id
            ),
        })
    }
}

/// Cloud LLM backend. Without credentials it delegates to [`MockBackend`].
#[derive(Debug, Clone)]
pub struct CloudLlmBackend {
    pub model_id: String,
    pub available: bool,
    mock: MockBackend,
}

impl Default for CloudLlmBackend {
    fn default() -> Self {
        let key_present = std::env::var_os("OPENAI_API_KEY").is_some()
            || std::env::var_os("ANTHROPIC_API_KEY").is_some()
            || std::env::var_os("SYMBOTREE_CLOUD_LLM_AVAILABLE").is_some();
        Self {
            model_id: std::env::var("SYMBOTREE_CLOUD_LLM").unwrap_or_else(|_| "gpt-4o-mock".into()),
            available: key_present,
            mock: MockBackend,
        }
    }
}

impl IntentBackend for CloudLlmBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::Cloud
    }

    fn actual_kind(&self) -> BackendKind {
        BackendKind::Mock
    }

    fn interpret(
        &self,
        stream: &RankedSymbolStream,
        attention: &[AttentionHit],
    ) -> Result<Vec<SurgeryIntent>, BackendError> {
        if !self.available {
            return self.mock.interpret(stream, attention);
        }
        Err(BackendError::Unavailable {
            kind: BackendKind::Cloud,
            reason: format!(
                "model `{}` selected but no cloud client is linked; use mock fallback",
                self.model_id
            ),
        })
    }
}

/// Validate that intents stay abstract (no embedded source / syntax payloads).
pub fn assert_structural_only(intents: &[SurgeryIntent]) -> Result<(), BackendError> {
    for intent in intents {
        let kind = match &intent.operation {
            SurgeryOp::Excise => continue,
            SurgeryOp::Inject { replacement_kind } | SurgeryOp::Replace { replacement_kind } => {
                replacement_kind
            }
            SurgeryOp::AstSpliceV1 { ir } => {
                // IR plan/cst_kinds must stay marker-like (no freeform dumps).
                if ir.plan.contains('{') || ir.plan.contains(';') || ir.plan.contains('\n') {
                    return Err(BackendError::SyntaxForbidden {
                        kind: BackendKind::Mock,
                    });
                }
                continue;
            }
        };
        if kind.contains('{')
            || kind.contains(';')
            || kind.contains('\n')
            || kind.contains("int ")
            || kind.contains("return ")
        {
            return Err(BackendError::SyntaxForbidden {
                kind: BackendKind::Mock,
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use symbotree_core::{Language, NodeHash};
    use symbotree_stream::{IntentOp, RankedSymbol, StreamSymbol};

    fn stream_with(name: &str, op: IntentOp) -> RankedSymbolStream {
        RankedSymbolStream {
            path: "samples/intent/vuln.cpp".into(),
            language: Language::Cpp,
            symbols: vec![RankedSymbol {
                symbol: StreamSymbol {
                    op,
                    kind: "call_expression".into(),
                    node_id: 7,
                    depth: 3,
                    named: true,
                    name: Some(name.into()),
                    hash: Some(NodeHash::from_bytes(name.as_bytes())),
                },
                score: 0.5,
                is_anchor: false,
                anchor_kind: None,
            }],
            source_node_count: 10,
            threshold_percentile: Some(40.0),
            cutoff_score: Some(0.1),
            pre_threshold_count: 20,
            anchor_count: 0,
            threshold_floor_applied: false,
            pre_had_control_flow: false,
            pre_had_func: false,
        }
    }

    #[test]
    fn mock_emits_replace_for_strcpy() {
        let backend = MockBackend;
        let stream = stream_with("strcpy", IntentOp::Call);
        let intents = backend.interpret(&stream, &[]).unwrap();
        assert_structural_only(&intents).unwrap();
        assert!(matches!(
            intents[0].operation,
            SurgeryOp::Replace {
                ref replacement_kind
            } if replacement_kind == "secure_copy"
        ));
    }

    #[test]
    fn mock_emits_replace_for_malloc() {
        let backend = MockBackend;
        let stream = stream_with("malloc", IntentOp::Call);
        let intents = backend.interpret(&stream, &[]).unwrap();
        assert_structural_only(&intents).unwrap();
        assert!(matches!(
            intents[0].operation,
            SurgeryOp::Replace {
                ref replacement_kind
            } if replacement_kind == "secure_alloc"
        ));
    }

    #[test]
    fn mock_refuses_invented_intent_on_benign_hashed_symbol() {
        let backend = MockBackend;
        let stream = stream_with("printf", IntentOp::Call);
        let intents = backend.interpret(&stream, &[]).unwrap();
        assert!(
            intents.is_empty(),
            "expected no invented repair, got {intents:?}"
        );
        assert_eq!(backend.actual_kind(), BackendKind::Mock);
    }
}
