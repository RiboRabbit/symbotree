//! Semantic Anchor exemption (STREAM-303).
//!
//! Aggressive STREAM-302 percentile thresholding can delete vital context.
//! Nodes tagged as **Semantic Anchors** receive a non-droppable (infinite-
//! equivalent) weight and always survive truncation, regardless of their
//! raw PageRank score.
//!
//! Automatic tagging covers:
//! - Cross-language ASG boundary endpoints (PARSER-104)
//! - Memory-allocation call / function sites
//! - Risk-check call / function sites
//! - Explicit STREAM-301 `IntentOp::Anchor` markers attached from ASG edges
//! - TypeScript/TSX type contracts (CTXPACK-1901): `interface` / `type` /
//!   `enum` declarations, which carry the shape every caller must honour

use crate::classify::IntentOp;
use crate::serialize::StreamSymbol;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use symbotree_cache::CachedAsgEdge;
use symbotree_core::Language;

/// Effective weight assigned to Semantic Anchors so they dominate any
/// normalized PageRank score (which sums to 1.0 across the graph) and remain
/// JSON-serializable (unlike `f64::INFINITY`).
pub const SEMANTIC_ANCHOR_SCORE: f64 = 1.0e300;

/// Why a node was tagged as a Semantic Anchor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SemanticAnchorKind {
    /// Endpoint of a cross-language ASG edge (e.g. Go `@Handler` → C++ `@MemoryPointer`).
    CrossLanguage,
    /// Memory allocation / shared-memory hand-off site.
    MemoryAllocation,
    /// Explicit risk-check / safety gate.
    RiskCheck,
    /// Synthetic STREAM-301 ASG `Anchor` marker already present in the stream.
    AsgMarker,
    /// TypeScript/TSX declared type contract (`interface`, `type`, `enum`).
    TypeContract,
}

impl SemanticAnchorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CrossLanguage => "cross_language",
            Self::MemoryAllocation => "memory_allocation",
            Self::RiskCheck => "risk_check",
            Self::AsgMarker => "asg_marker",
            Self::TypeContract => "type_contract",
        }
    }
}

/// CTXPACK-1901: TypeScript/TSX kinds that declare a type contract rather than
/// executable code.
///
/// These nodes are structurally isolated — nothing calls an `interface`, so
/// PageRank gives them no inbound call mass and aggressive STREAM-302
/// thresholding can delete them even though every consumer of the file depends
/// on their shape. That is the same failure mode STREAM-303 already exempts
/// cross-language pointers from, so they get the same treatment.
pub fn is_type_contract_kind(kind: &str) -> bool {
    matches!(
        kind,
        "interface_declaration"
            | "type_alias_declaration"
            | "enum_declaration"
            | "abstract_class_declaration"
            | "ambient_declaration"
    )
}

/// True for the languages whose declared type contracts are anchored.
///
/// Deliberately scoped to TypeScript/TSX: `interface_declaration` and
/// `enum_declaration` also exist in Java, and anchoring them there would
/// change already-measured STREAM-304 numbers for a language this ticket does
/// not cover.
fn anchors_type_contracts(language: Language) -> bool {
    matches!(language, Language::Typescript | Language::Tsx)
}

/// Set of node ids that must bypass STREAM-302 truncation for `path`.
#[derive(Debug, Clone, Default)]
pub struct SemanticAnchorSet {
    /// `node_id → most-specific reason` (first write wins; later reasons are
    /// recorded only when the existing kind is the weaker `AsgMarker`).
    kinds: HashMap<u64, SemanticAnchorKind>,
}

impl SemanticAnchorSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.kinds.is_empty()
    }

    pub fn len(&self) -> usize {
        self.kinds.len()
    }

    pub fn contains(&self, node_id: u64) -> bool {
        self.kinds.contains_key(&node_id)
    }

    pub fn kind_of(&self, node_id: u64) -> Option<SemanticAnchorKind> {
        self.kinds.get(&node_id).copied()
    }

    pub fn node_ids(&self) -> HashSet<u64> {
        self.kinds.keys().copied().collect()
    }

    fn insert(&mut self, node_id: u64, kind: SemanticAnchorKind) {
        match self.kinds.get(&node_id) {
            None => {
                self.kinds.insert(node_id, kind);
            }
            Some(SemanticAnchorKind::AsgMarker) if kind != SemanticAnchorKind::AsgMarker => {
                self.kinds.insert(node_id, kind);
            }
            Some(_) => {}
        }
    }

    /// Discover Semantic Anchors for one file from its STREAM-301 symbols and
    /// the (optional) PARSER-104 ASG edge table.
    ///
    /// Language-agnostic entry point: equivalent to
    /// [`Self::discover_in_language`] with [`Language::Unknown`], so no
    /// language-scoped anchor rule applies.
    pub fn discover(path: &str, symbols: &[StreamSymbol], asg_edges: &[CachedAsgEdge]) -> Self {
        Self::discover_in_language(Language::Unknown, path, symbols, asg_edges)
    }

    /// [`Self::discover`] plus the anchor rules that only hold for a specific
    /// language — currently the CTXPACK-1901 TypeScript/TSX type contracts.
    pub fn discover_in_language(
        language: Language,
        path: &str,
        symbols: &[StreamSymbol],
        asg_edges: &[CachedAsgEdge],
    ) -> Self {
        let mut set = Self::new();

        // 1. Cross-language ASG endpoints scoped to this file.
        for edge in asg_edges {
            let cross = edge.from_language != edge.to_language
                && edge.from_language != Language::Unknown
                && edge.to_language != Language::Unknown;
            if !cross {
                continue;
            }
            if edge.from_path == path {
                set.insert(edge.from_node_id, SemanticAnchorKind::CrossLanguage);
            }
            if edge.to_path == path {
                set.insert(edge.to_node_id, SemanticAnchorKind::CrossLanguage);
            }
        }

        // 2. Heuristics over stream symbols (memory / risk / explicit markers).
        for symbol in symbols {
            if symbol.op == IntentOp::Anchor || symbol.kind.starts_with("asg:") {
                set.insert(symbol.node_id, SemanticAnchorKind::AsgMarker);
            }

            let name = symbol.name.as_deref().unwrap_or("");
            if matches!(symbol.op, IntentOp::Func | IntentOp::Call | IntentOp::Decl)
                && is_memory_allocation_name(name)
            {
                set.insert(symbol.node_id, SemanticAnchorKind::MemoryAllocation);
            }
            if matches!(symbol.op, IntentOp::Func | IntentOp::Call | IntentOp::Decl)
                && is_risk_check_name(name)
            {
                set.insert(symbol.node_id, SemanticAnchorKind::RiskCheck);
            }

            // ASG marker names encode `lang:id->lang:id`; also catch calloc-style
            // callees that ride on Call markers without a clean identifier leaf.
            if symbol.op == IntentOp::Call && is_memory_allocation_name(name) {
                set.insert(symbol.node_id, SemanticAnchorKind::MemoryAllocation);
            }

            // 3. Declared type contracts (CTXPACK-1901).
            if anchors_type_contracts(language) && is_type_contract_kind(&symbol.kind) {
                set.insert(symbol.node_id, SemanticAnchorKind::TypeContract);
            }
        }

        set
    }
}

/// Strip C++ / Go / dotted qualifiers down to the callable basename.
fn callee_basename(name: &str) -> &str {
    let after_colon = name.rsplit("::").next().unwrap_or(name);
    after_colon.rsplit('.').next().unwrap_or(after_colon)
}

/// True when `name` denotes a memory-allocation / shared-memory API.
pub fn is_memory_allocation_name(name: &str) -> bool {
    let base = callee_basename(name);
    matches!(
        base,
        "malloc"
            | "calloc"
            | "realloc"
            | "free"
            | "aligned_alloc"
            | "posix_memalign"
            | "new"
            | "delete"
            | "AllocateSharedMemory"
            | "allocate_shared_memory"
            | "alloc_shared"
            | "mmap"
            | "munmap"
            | "VirtualAlloc"
            | "HeapAlloc"
            | "LocalAlloc"
            | "GlobalAlloc"
            | "CoTaskMemAlloc"
            | "PyMem_Malloc"
            | "ffi_allocate"
    ) || base.starts_with("operator new")
        || base.eq_ignore_ascii_case("AllocateSharedMemory")
}

/// True when `name` denotes a risk-check / safety-gate API.
pub fn is_risk_check_name(name: &str) -> bool {
    let base = callee_basename(name);
    let lower = base.to_ascii_lowercase();
    matches!(
        base,
        "risk_check"
            | "RiskCheck"
            | "check_risk"
            | "CheckRisk"
            | "security_check"
            | "SecurityCheck"
            | "safety_check"
            | "SafetyCheck"
            | "validate_risk"
            | "assert_safe"
            | "AssertSafe"
    ) || lower.contains("risk_check")
        || lower.starts_with("riskcheck")
        || lower.ends_with("_risk")
        || lower == "risk"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_memory_and_risk_names() {
        assert!(is_memory_allocation_name("malloc"));
        assert!(is_memory_allocation_name("std::malloc"));
        assert!(is_memory_allocation_name("AllocateSharedMemory"));
        assert!(is_memory_allocation_name("C.AllocateSharedMemory"));
        assert!(!is_memory_allocation_name("core_util"));

        assert!(is_risk_check_name("risk_check"));
        assert!(is_risk_check_name("RiskCheck"));
        assert!(is_risk_check_name("validate_risk"));
        assert!(!is_risk_check_name("main"));
    }

    #[test]
    fn discovers_cross_language_endpoints() {
        let edges = [CachedAsgEdge {
            edge_type: "shared_memory".into(),
            from_path: "handler.go".into(),
            from_node_id: 10,
            from_language: Language::Go,
            from_hash: String::new(),
            to_path: "memory.cpp".into(),
            to_node_id: 20,
            to_language: Language::Cpp,
            to_hash: String::new(),
            ordinal: 0,
            confidence: "EXTRACTED".into(),
        }];
        let go = SemanticAnchorSet::discover("handler.go", &[], &edges);
        let cpp = SemanticAnchorSet::discover("memory.cpp", &[], &edges);
        assert_eq!(go.kind_of(10), Some(SemanticAnchorKind::CrossLanguage));
        assert_eq!(cpp.kind_of(20), Some(SemanticAnchorKind::CrossLanguage));
        assert!(SemanticAnchorSet::discover("other.rs", &[], &edges).is_empty());
    }

    fn type_symbol(node_id: u64, kind: &str, name: &str) -> StreamSymbol {
        StreamSymbol {
            op: crate::classify::classify_kind(kind).expect("classified kind"),
            kind: kind.to_string(),
            node_id,
            depth: 1,
            named: true,
            name: Some(name.to_string()),
            hash: None,
        }
    }

    /// CTXPACK-1901: TypeScript type contracts are anchored, and only for the
    /// TypeScript grammars — Java also spells `interface_declaration` /
    /// `enum_declaration`, and anchoring those would move already-measured
    /// STREAM-304 numbers for a language this ticket does not cover.
    #[test]
    fn typescript_type_contracts_are_anchored_and_scoped_to_typescript() {
        let symbols = [
            type_symbol(1, "interface_declaration", "LedgerEntry"),
            type_symbol(2, "type_alias_declaration", "Result"),
            type_symbol(3, "enum_declaration", "SettlementState"),
            type_symbol(4, "abstract_class_declaration", "BaseDesk"),
            type_symbol(5, "class_declaration", "PrimaryDesk"),
        ];

        for language in [Language::Typescript, Language::Tsx] {
            let set = SemanticAnchorSet::discover_in_language(language, "svc.ts", &symbols, &[]);
            for node_id in 1..=4 {
                assert_eq!(
                    set.kind_of(node_id),
                    Some(SemanticAnchorKind::TypeContract),
                    "node {node_id} must anchor for {}",
                    language.as_str()
                );
            }
            // A plain class is ordinary code and stays droppable.
            assert!(!set.contains(5));
        }

        for language in [Language::Java, Language::Javascript, Language::Unknown] {
            assert!(
                SemanticAnchorSet::discover_in_language(language, "Svc.java", &symbols, &[])
                    .is_empty(),
                "type-contract anchoring must not leak into {}",
                language.as_str()
            );
        }
        assert!(SemanticAnchorSet::discover("Svc.java", &symbols, &[]).is_empty());
    }

    #[test]
    fn type_contract_kinds_cover_the_typescript_declaration_forms() {
        for kind in [
            "interface_declaration",
            "type_alias_declaration",
            "enum_declaration",
            "abstract_class_declaration",
            "ambient_declaration",
        ] {
            assert!(is_type_contract_kind(kind), "{kind} must be a contract");
        }
        assert!(!is_type_contract_kind("class_declaration"));
        assert!(!is_type_contract_kind("function_declaration"));
    }
}
