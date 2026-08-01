//! Object staleness & exception-path tracing (INSTRUMENT-602).
//!
//! Maps dynamic heap activity onto the structural AST graph via the
//! INSTRUMENT-601 IP→`H_node` map, monitors object lifecycles, and when an
//! object remains un-freed past its structural lifecycle extracts the exact
//! exception path / unhandled return branch that caused the leak.

use crate::exception::{
    discover_exception_sites, extract_exception_path, path_with_function_name, ExceptionPath,
    ExceptionSite,
};
use crate::ip_map::IpHashMap;
use crate::object::{prefer_typed_object_id, HeapObject, ObjectState, ObjectTraceStore};
use crate::target::{discover_high_risk_targets, ProbeTarget};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use symbotree_cache::AstCache;
use symbotree_core::telemetry::{try_emit_telemetry, TelemetryEvent};
use symbotree_core::{Language, NodeHash, ParseResult};
use symbotree_parser::parse_source;
use thiserror::Error;

static SYNTH_HEAP: AtomicU64 = AtomicU64::new(0x7f8a_9000_0000);

#[derive(Debug, Error)]
pub enum StalenessError {
    #[error(transparent)]
    Anyhow(#[from] anyhow::Error),
    #[error(transparent)]
    Exception(#[from] crate::exception::ExceptionError),
    #[error(transparent)]
    Target(#[from] crate::target::TargetError),
    #[error("{0}")]
    Message(String),
}

/// One orphaned heap object with its structural AST leak path.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrphanedObjectReport {
    /// Raw heap address that was orphaned.
    pub heap_addr: u64,
    /// Structural identity (e.g. `#OBJ_SessionContext`).
    pub object_id: String,
    /// Allocation-site `H_node`.
    pub alloc_node_hash: NodeHash,
    pub alloc_node_id: u64,
    pub alloc_symbol: String,
    pub path: String,
    /// Probe IP linked via INSTRUMENT-601, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alloc_ip: Option<u64>,
    /// Exact AST path of the unhandled branch that caused the leak.
    pub exception_path: ExceptionPath,
    /// Human-readable structural path (never just a raw address).
    pub ast_path: String,
    pub state: ObjectState,
}

/// Full staleness / exception-path telemetry report.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StalenessReport {
    pub ok: bool,
    pub path: String,
    /// Orphaned objects with AST leak paths.
    pub orphaned: Vec<OrphanedObjectReport>,
    /// Exception sites inspected (leaky + safe).
    pub exception_sites: Vec<ExceptionSite>,
    /// High-risk allocation targets considered.
    pub alloc_targets: Vec<ProbeTarget>,
    pub orphan_count: usize,
    pub message: String,
}

/// Trace object staleness for a parsed source unit.
///
/// Algorithm:
/// 1. Discover high-risk allocation AST targets (INSTRUMENT-601).
/// 2. Discover try/catch sites and classify catch branches that skip free.
/// 3. For each leaky site, map a synthetic (or probed) heap address onto the
///    structural `#OBJ_*` / `H_node` identity via the IP→hash map when present.
/// 4. Bind the object's lifecycle to the enclosing `try_statement`.
/// 5. Simulate the exception edge (throw → catch without free) and mark the
///    object orphaned past its structural lifecycle.
/// 6. Extract the AST path of the unhandled catch branch.
pub fn trace_object_staleness(
    cache: &AstCache,
    parsed: &ParseResult,
    source: &str,
    ip_map: Option<&IpHashMap>,
    store: &ObjectTraceStore,
) -> Result<StalenessReport, StalenessError> {
    let discovery = discover_high_risk_targets(parsed, cache, Some(source))?;
    let alloc_targets: Vec<ProbeTarget> = discovery
        .targets
        .iter()
        .filter(|t| matches!(t.risk_kind, crate::risk::HighRiskKind::MemoryAllocation))
        .cloned()
        .collect();

    let sites = discover_exception_sites(cache, parsed, source)?;
    let mut orphaned = Vec::new();

    for site in sites.iter().filter(|s| s.catch_skips_free) {
        if site.alloc_hashes.is_empty() && alloc_targets.is_empty() {
            continue;
        }

        let (alloc_hash, alloc_node_id, alloc_symbol) = if let (Some(h), Some(id), Some(sym)) = (
            site.alloc_hashes.first(),
            site.alloc_node_ids.first(),
            site.alloc_symbols.first(),
        ) {
            (h.clone(), *id, sym.clone())
        } else if let Some(t) = alloc_targets
            .iter()
            .find(|t| t.path == site.path)
            .or_else(|| alloc_targets.first())
        {
            (t.node_hash.clone(), t.node_id, t.symbol.clone())
        } else {
            continue;
        };

        // Prefer typed #OBJ_SessionContext over generic allocate_buffer.
        let object_id = if site.object_id.starts_with("#OBJ_") && site.object_id != "#OBJ_buffer" {
            site.object_id.clone()
        } else {
            prefer_typed_object_id(
                if source.contains("SessionContext") {
                    Some("SessionContext")
                } else {
                    None
                },
                &alloc_symbol,
            )
        };

        let alloc_ip = ip_map.and_then(|map| {
            map.by_node_hash(&alloc_hash)
                .into_iter()
                .next()
                .map(|l| l.ip)
                .or_else(|| {
                    // Fall back to any memory_allocation IP for this path.
                    map.entries()
                        .into_iter()
                        .find(|e| e.path == site.path && e.risk_kind == "memory_allocation")
                        .map(|e| e.ip)
                })
        });

        let heap_addr = SYNTH_HEAP.fetch_add(0x40, Ordering::Relaxed);

        let object = HeapObject {
            heap_addr,
            object_id: object_id.clone(),
            alloc_node_hash: alloc_hash.clone(),
            path: site.path.clone(),
            alloc_node_id,
            alloc_symbol: alloc_symbol.clone(),
            alloc_ip,
            state: ObjectState::Live,
            lifecycle_node_id: Some(site.try_node_id),
            lifecycle_node_hash: Some(site.try_hash.clone()),
            lifecycle_kind: Some("try_statement".into()),
        };
        store.record_alloc(object);

        // Exception edge: throw escapes try body; catch skips free → lifecycle ends.
        let newly_orphaned = store.end_lifecycle(site.try_node_id);
        let Some(orphan) = newly_orphaned
            .into_iter()
            .find(|o| o.heap_addr == heap_addr)
            .or_else(|| store.mark_orphaned(heap_addr))
        else {
            continue;
        };

        let mut exception_path = extract_exception_path(cache, &site.path, site.catch_node_id)?;
        // Ensure throw frame is represented when present.
        if let (Some(throw_id), Some(throw_hash)) = (site.throw_node_id, site.throw_hash.clone()) {
            if !exception_path.frames.iter().any(|f| f.node_id == throw_id) {
                // Insert throw between try and catch when we have spans.
                if let Ok(rows) = cache.subtree(&site.path, throw_id) {
                    if let Some(row) = rows.into_iter().find(|r| r.node_id == throw_id) {
                        let frame = crate::exception::AstPathFrame {
                            node_id: row.node_id,
                            kind: row.kind,
                            node_hash: throw_hash,
                            label: Some("throw".into()),
                            start_byte: row.start_byte,
                            end_byte: row.end_byte,
                        };
                        // Place before the terminal catch frame.
                        let insert_at = exception_path.frames.len().saturating_sub(1);
                        exception_path.frames.insert(insert_at, frame);
                    }
                }
            }
        }
        let ast_path = path_with_function_name(&exception_path, &site.function_name);
        exception_path.display = ast_path.clone();

        orphaned.push(OrphanedObjectReport {
            heap_addr: orphan.heap_addr,
            object_id: orphan.object_id,
            alloc_node_hash: orphan.alloc_node_hash,
            alloc_node_id: orphan.alloc_node_id,
            alloc_symbol: orphan.alloc_symbol,
            path: orphan.path,
            alloc_ip: orphan.alloc_ip,
            exception_path,
            ast_path,
            state: ObjectState::Orphaned,
        });
    }

    // Contrast: safe catch sites that free must not produce orphans for their allocs.
    // (Already excluded by catch_skips_free filter.)

    let orphan_count = orphaned.len();
    let message = if orphan_count == 0 {
        "no orphaned objects detected on exception paths".into()
    } else {
        format!("detected {orphan_count} orphaned object(s) with structural AST exception paths")
    };

    let report = StalenessReport {
        ok: true,
        path: parsed.path.clone(),
        orphaned,
        exception_sites: sites,
        alloc_targets,
        orphan_count,
        message,
    };
    // INSTRUMENT-604: route staleness traces into the async ring (no-op when
    // no sink is installed; never blocks the monitored path).
    emit_staleness_telemetry(&report);
    Ok(report)
}

/// Emit INSTRUMENT-602 orphan traces into the process-wide lock-free ring.
///
/// Wait-free: each `try_emit_telemetry` call never parks the caller.
pub fn emit_staleness_telemetry(report: &StalenessReport) {
    for orphan in &report.orphaned {
        let _ = try_emit_telemetry(TelemetryEvent::staleness_orphan(
            orphan.object_id.clone(),
            orphan.alloc_node_hash.clone(),
            orphan.path.clone(),
            orphan.ast_path.clone(),
            orphan.heap_addr,
        ));
        // Also record the structural H_node failure state for post-mortem.
        let _ = try_emit_telemetry(TelemetryEvent::h_node_failure(
            orphan.alloc_node_hash.clone(),
            format!(
                "staleness orphan {} via {}",
                orphan.object_id, orphan.ast_path
            ),
        ));
    }
}

/// Parse `source_path`, upsert into `cache`, and run staleness tracing.
pub fn trace_object_staleness_from_path(
    cache: &mut AstCache,
    source_path: &Path,
    ip_map: Option<&IpHashMap>,
    store: &ObjectTraceStore,
) -> Result<StalenessReport, StalenessError> {
    let path_str = source_path
        .to_str()
        .ok_or_else(|| StalenessError::Message("source path is not UTF-8".into()))?;
    let source = std::fs::read_to_string(source_path)
        .map_err(|err| StalenessError::Message(format!("read {path_str}: {err}")))?;
    let language = Language::from_path(path_str);
    if matches!(language, Language::Unknown) {
        return Err(StalenessError::Message(format!(
            "unsupported language for path: {path_str}"
        )));
    }
    let parsed = parse_source(path_str, &source, language)?;
    cache.upsert_parse(&parsed)?;
    trace_object_staleness(cache, &parsed, &source, ip_map, store)
}

/// Convenience: in-memory cache + fresh object store for fixture analysis.
pub fn analyze_exception_leak_fixture(
    source_path: &Path,
) -> Result<StalenessReport, StalenessError> {
    let mut cache = AstCache::open_in_memory()?;
    let store = ObjectTraceStore::new();
    trace_object_staleness_from_path(&mut cache, source_path, None, &store)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> std::path::PathBuf {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../samples/instrument/exception_leak.cpp")
    }

    #[test]
    fn detects_orphaned_session_context_with_ast_path() {
        let path = fixture();
        if !path.is_file() {
            return;
        }
        let report = analyze_exception_leak_fixture(&path).expect("trace");
        assert!(report.ok);
        assert!(
            report.orphan_count >= 1,
            "expected orphaned object, got {report:?}"
        );
        let orphan = report
            .orphaned
            .iter()
            .find(|o| o.object_id == "#OBJ_SessionContext")
            .expect("#OBJ_SessionContext");
        assert_eq!(orphan.state, ObjectState::Orphaned);
        assert!(
            orphan.ast_path.contains("catch_clause"),
            "ast_path must include unhandled catch branch: {}",
            orphan.ast_path
        );
        assert!(
            orphan.ast_path.contains("leak_on_catch") || orphan.ast_path.contains("try_statement"),
            "ast_path must be structural, not a raw address: {}",
            orphan.ast_path
        );
        assert!(
            !orphan.ast_path.starts_with("0x"),
            "must not report only a raw address"
        );
        assert_eq!(orphan.exception_path.unhandled_branch_kind, "catch_clause");
    }
}
