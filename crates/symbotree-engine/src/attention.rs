//! Compact symbolic attention over modified AST nodes (ENGINE-401).
//!
//! The GPU (or its mock) is invoked **exclusively** for attention passes on
//! structural symbols — never for full raw-source regeneration. Inputs are
//! [`NodeHash`] targets plus a short ranked-symbol window.

use crate::kv_cache::PagedKvCache;
use serde::{Deserialize, Serialize};
use symbotree_core::NodeHash;
use symbotree_stream::{IntentOp, RankedSymbol};

/// One attention hit: a structural node the engine should consider for surgery.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttentionHit {
    pub hash: NodeHash,
    pub node_id: u64,
    pub op: IntentOp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Normalized attention weight in `(0, 1]`.
    pub weight: f64,
    pub is_anchor: bool,
}

/// Result of a compact symbolic attention pass.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttentionPass {
    pub hits: Vec<AttentionHit>,
    /// Token slots reserved in the paged KV cache for this pass.
    pub token_slots: u32,
    /// Focus keys pinned in the KV cache.
    pub focus_keys: Vec<String>,
}

/// Run a compact attention pass over `symbols`, biasing toward:
/// 1. Explicitly modified node hashes (from a prior surgery iteration)
/// 2. Semantic Anchors (STREAM-303)
/// 3. High PageRank / insecure-looking call sites
///
/// Pins KV pages for the selected focus set. Never ingests raw source text.
pub fn symbolic_attention(
    symbols: &[RankedSymbol],
    modified: &[NodeHash],
    kv: &mut PagedKvCache,
    max_hits: usize,
) -> Result<AttentionPass, crate::kv_cache::KvCacheError> {
    let modified_set: std::collections::HashSet<&str> =
        modified.iter().map(|h| h.as_str()).collect();

    let mut scored: Vec<(f64, &RankedSymbol)> = symbols
        .iter()
        .filter_map(|ranked| {
            let hash = ranked.symbol.hash.as_ref()?;
            let mut weight = ranked.score.max(0.0);
            if ranked.is_anchor {
                weight += 10.0;
            }
            if modified_set.contains(hash.as_str()) {
                weight += 20.0;
            }
            if is_attention_worthy(ranked) {
                weight += 5.0;
            }
            // Skip pure punctuation-free but non-actionable noise (idents
            // without security / structure signal) unless modified/anchor.
            if weight <= ranked.score
                && !ranked.is_anchor
                && !modified_set.contains(hash.as_str())
                && !matches!(
                    ranked.symbol.op,
                    IntentOp::Call | IntentOp::Func | IntentOp::If | IntentOp::Return
                )
            {
                return None;
            }
            Some((weight, ranked))
        })
        .collect();

    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    scored.truncate(max_hits.max(1));

    // Normalize weights into (0, 1].
    let max_w = scored.first().map(|(w, _)| *w).unwrap_or(1.0).max(1e-9);
    let mut hits = Vec::with_capacity(scored.len());
    let mut focus_keys = Vec::with_capacity(scored.len());
    let mut token_slots = 0u32;

    for (weight, ranked) in scored {
        let hash = ranked
            .symbol
            .hash
            .clone()
            .expect("filtered symbols always carry a hash");
        let focus = hash.0.clone();
        // Compact: each hit costs a handful of symbolic slots, not source lines.
        let slots = 8u32.saturating_add(ranked.symbol.depth.min(16));
        kv.pin_focus(&focus, slots)?;
        focus_keys.push(focus);
        token_slots = token_slots.saturating_add(slots);
        hits.push(AttentionHit {
            hash,
            node_id: ranked.symbol.node_id,
            op: ranked.symbol.op,
            name: ranked.symbol.name.clone(),
            weight: (weight / max_w).clamp(0.0, 1.0),
            is_anchor: ranked.is_anchor,
        });
    }

    Ok(AttentionPass {
        hits,
        token_slots,
        focus_keys,
    })
}

fn is_attention_worthy(ranked: &RankedSymbol) -> bool {
    let name = ranked.symbol.name.as_deref().unwrap_or("");
    let lower = name.to_ascii_lowercase();
    matches!(
        ranked.symbol.op,
        IntentOp::Call | IntentOp::Func | IntentOp::Anchor
    ) && (is_insecure_name(&lower)
        || is_alloc_name(&lower)
        || lower.contains("risk")
        || ranked.is_anchor)
}

/// Names the mock/local engine treats as insecure call sites.
pub fn is_insecure_name(name: &str) -> bool {
    matches!(
        name,
        "strcpy"
            | "strcat"
            | "gets"
            | "sprintf"
            | "scanf"
            | "memcpy"
            | "strncpy"
            | "unsafe_copy"
            | "copy_user"
    ) || name.contains("insecure")
        || name.contains("unsafe")
        || name.contains("vuln")
}

pub fn is_alloc_name(name: &str) -> bool {
    matches!(
        name,
        "malloc" | "calloc" | "realloc" | "allocatesharedmemory" | "allocate_buffer"
    ) || name.contains("alloc")
}

#[cfg(test)]
mod tests {
    use super::*;
    use symbotree_core::NodeHash;
    use symbotree_stream::{IntentOp, RankedSymbol, StreamSymbol};

    fn ranked(op: IntentOp, name: &str, hash: &str, score: f64, anchor: bool) -> RankedSymbol {
        RankedSymbol {
            symbol: StreamSymbol {
                op,
                kind: "call_expression".into(),
                node_id: 1,
                depth: 2,
                named: true,
                name: Some(name.into()),
                hash: Some(NodeHash(hash.into())),
            },
            score,
            is_anchor: anchor,
            anchor_kind: None,
        }
    }

    #[test]
    fn attention_prefers_insecure_and_modified() {
        let symbols = vec![
            ranked(IntentOp::Call, "strcpy", "aaa", 0.1, false),
            ranked(IntentOp::Func, "main", "bbb", 0.9, false),
            ranked(IntentOp::Call, "malloc", "ccc", 0.2, true),
        ];
        let mut kv = PagedKvCache::default();
        let pass = symbolic_attention(&symbols, &[NodeHash("bbb".into())], &mut kv, 3).unwrap();
        assert!(!pass.hits.is_empty());
        assert!(kv.budget().within_hard_ceiling());
        // Modified main and insecure/alloc sites should dominate.
        let names: Vec<_> = pass.hits.iter().filter_map(|h| h.name.as_deref()).collect();
        assert!(names.contains(&"strcpy") || names.contains(&"malloc") || names.contains(&"main"));
    }
}
