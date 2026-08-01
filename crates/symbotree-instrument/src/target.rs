//! Discover high-risk AST probe targets from the SQLite cache / parse result.

use crate::risk::{classify_risk_name, HighRiskKind};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use symbotree_cache::AstCache;
use symbotree_core::{Language, NodeHash, ParseResult};
use symbotree_parser::parse_source;
use symbotree_stream::{serialize_parse, IntentOp, StreamOptions};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum TargetError {
    #[error(transparent)]
    Anyhow(#[from] anyhow::Error),
    #[error("{0}")]
    Message(String),
}

/// One designated AST site that may receive a userspace probe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProbeTarget {
    pub path: String,
    pub node_id: u64,
    pub node_hash: NodeHash,
    pub symbol: String,
    pub risk_kind: HighRiskKind,
    pub start_byte: usize,
    pub end_byte: usize,
    pub kind: String,
}

/// Result of scanning one or more translation units for high-risk sites.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TargetDiscovery {
    pub targets: Vec<ProbeTarget>,
    /// Total AST nodes inspected (for proving we did **not** select everything).
    pub nodes_inspected: usize,
    /// Distinct high-risk hashes selected for probing.
    pub designated_hashes: Vec<NodeHash>,
}

impl TargetDiscovery {
    pub fn is_selective(&self) -> bool {
        !self.targets.is_empty()
            && self.targets.len() < self.nodes_inspected
            && self.nodes_inspected > 0
    }
}

/// Discover high-risk probe targets from an already-parsed result + live cache.
///
/// `source` should be the (masked) file text so STREAM-301 can recover
/// callable names used by the high-risk heuristics.
pub fn discover_high_risk_targets(
    parsed: &ParseResult,
    cache: &AstCache,
    source: Option<&str>,
) -> Result<TargetDiscovery, TargetError> {
    let stream = serialize_parse(parsed, source, StreamOptions::default());

    let mut targets = Vec::new();
    let mut seen = HashSet::new();
    let mut designated = Vec::new();

    for symbol in &stream.symbols {
        let name = symbol.name.as_deref().unwrap_or("");
        if !matches!(symbol.op, IntentOp::Func | IntentOp::Call | IntentOp::Decl) {
            continue;
        }
        let Some(risk) = classify_risk_name(name) else {
            continue;
        };
        let Some(hash) = symbol.hash.clone() else {
            continue;
        };
        let key = (symbol.node_id, hash.0.clone());
        if !seen.insert(key) {
            continue;
        }

        // Prefer CACHE-201 row metadata (byte spans) when present.
        let (start_byte, end_byte, kind) = if let Some(row) =
            cache.node_by_hash(&parsed.path, &hash)?.or_else(|| {
                cache
                    .subtree(&parsed.path, symbol.node_id)
                    .ok()
                    .and_then(|rows| rows.into_iter().find(|n| n.node_id == symbol.node_id))
            }) {
            (row.start_byte, row.end_byte, row.kind)
        } else {
            (0, 0, symbol.kind.clone())
        };

        if !designated.iter().any(|h: &NodeHash| h == &hash) {
            designated.push(hash.clone());
        }

        targets.push(ProbeTarget {
            path: parsed.path.clone(),
            node_id: symbol.node_id,
            node_hash: hash,
            symbol: name.to_string(),
            risk_kind: risk,
            start_byte,
            end_byte,
            kind,
        });
    }

    Ok(TargetDiscovery {
        targets,
        nodes_inspected: parsed.node_count,
        designated_hashes: designated,
    })
}

/// Parse `source_path`, upsert into `cache`, and discover high-risk targets.
pub fn discover_high_risk_targets_from_cache(
    cache: &mut AstCache,
    source_path: &Path,
) -> Result<TargetDiscovery, TargetError> {
    let path_str = source_path
        .to_str()
        .ok_or_else(|| TargetError::Message("source path is not UTF-8".into()))?;
    let source = std::fs::read_to_string(source_path)
        .map_err(|err| TargetError::Message(format!("read {path_str}: {err}")))?;
    let language = Language::from_path(path_str);
    if matches!(language, Language::Unknown) {
        return Err(TargetError::Message(format!(
            "unsupported language for path: {path_str}"
        )));
    }
    let parsed = parse_source(path_str, &source, language)?;
    cache.upsert_parse(&parsed)?;
    discover_high_risk_targets(&parsed, cache, Some(&source))
}

/// Convenience: open an in-memory cache, parse, discover.
pub fn discover_from_source_file(source_path: &Path) -> Result<TargetDiscovery, TargetError> {
    let mut cache = AstCache::open_in_memory()?;
    discover_high_risk_targets_from_cache(&mut cache, source_path)
}

/// Map a [`ProbeTarget`] symbol onto the preferred ELF attach symbol.
///
/// Call sites (e.g. `malloc` inside `allocate_buffer`) attach to the callee
/// symbol; function definitions attach to their own symbol. `AllocateSharedMemory`
/// keeps its exported name.
pub fn attach_symbol_for(target: &ProbeTarget) -> String {
    // Prefer the leaf callee basename already stored on the target.
    target
        .symbol
        .rsplit("::")
        .next()
        .unwrap_or(&target.symbol)
        .to_string()
}

/// Collect unique attach symbols for a discovery result.
pub fn designated_attach_symbols(discovery: &TargetDiscovery) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for t in &discovery.targets {
        let sym = attach_symbol_for(t);
        if seen.insert(sym.clone()) {
            out.push(sym);
        }
    }
    out
}

/// Helper used by daemon JSON responses.
pub fn discovery_with_binary(
    source_path: &Path,
    binary: Option<&Path>,
) -> Result<(TargetDiscovery, Option<PathBuf>), TargetError> {
    let discovery = discover_from_source_file(source_path)?;
    Ok((discovery, binary.map(|p| p.to_path_buf())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../samples")
            .join(name)
    }

    #[test]
    fn discovers_malloc_in_vuln_fixture_selectively() {
        let path = fixture("intent/vuln.cpp");
        if !path.is_file() {
            return;
        }
        let discovery = discover_from_source_file(&path).expect("discover");
        assert!(
            discovery
                .targets
                .iter()
                .any(|t| t.risk_kind == HighRiskKind::MemoryAllocation),
            "expected memory allocation target, got {:?}",
            discovery.targets
        );
        assert!(discovery.is_selective());
        assert!(discovery.targets.len() < discovery.nodes_inspected / 2);
    }
}
