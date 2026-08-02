//! AUTONOMY-1503: Principal-Architect component analysis & capability inventory.
//!
//! Component-wise analysis of first-party crates via host-parse of a fixture
//! subset, plus a static capability / risk catalog. Findings always carry a
//! `path` and, when mapped, an \(H_{node}\) link. Analysis only — no source
//! mutation.

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use symbotree_cache::AstCache;
use tracing::info;

use crate::host_parse::{host_parse, HostParseOptions, MappedEntityKind};

/// Schema version for the machine-readable inventory JSON.
pub const INVENTORY_SCHEMA_VERSION: u32 = 1;

/// Ticket this inventory satisfies.
pub const INVENTORY_TICKET: &str = "AUTONOMY-1503";

/// First-party components required by the AUTONOMY-1503 DoD (short name → crate dir).
pub const REQUIRED_COMPONENTS: &[(&str, &str)] = &[
    ("parser", "symbotree-parser"),
    ("cache", "symbotree-cache"),
    ("stream", "symbotree-stream"),
    ("engine", "symbotree-engine"),
    ("decoder", "symbotree-decoder"),
    ("instrument", "symbotree-instrument"),
    ("bootstrap", "symbotree-bootstrap"),
    ("sast", "symbotree-sast"),
    ("quant", "symbotree-quant"),
    ("cli", "symbotree-cli"),
    ("daemon", "symbotree-daemon"),
];

/// Finding category for the capability + risk inventory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingCategory {
    Capability,
    HotPath,
    Footgun,
    ErrorProne,
    OptimizationCandidate,
}

/// One inventory finding linked to a path and optional \(H_{node}\).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InventoryFinding {
    pub category: FindingCategory,
    pub component: String,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub h_node: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node_id: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub detail: String,
    pub severity: String,
}

/// Per-component capability + risk slice.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ComponentInventory {
    pub component: String,
    pub crate_name: String,
    pub crate_path: String,
    pub present: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entrypoint: Option<String>,
    pub capabilities: Vec<String>,
    pub hot_paths: Vec<InventoryFinding>,
    pub footguns: Vec<InventoryFinding>,
    pub error_prone_surfaces: Vec<InventoryFinding>,
    pub optimization_candidates: Vec<InventoryFinding>,
    pub mapped_entities: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub root_h_node: Option<String>,
}

/// Aggregate AUTONOMY-1503 architect inventory.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArchitectInventory {
    pub ticket: String,
    pub schema_version: u32,
    pub root: String,
    pub components: Vec<ComponentInventory>,
    pub missing_crates: Vec<String>,
    pub findings: Vec<InventoryFinding>,
    pub fixture_subset: Vec<String>,
    pub host_parse_files: usize,
    pub host_parse_mapped: usize,
    pub ok: bool,
    pub detail: String,
}

/// Options for [`build_architect_inventory`].
#[derive(Debug, Clone)]
pub struct ArchitectInventoryOptions {
    /// PARSER-103 worker threads for the fixture-subset host-parse.
    pub threads: Option<usize>,
    /// Persist ASTs into the provided cache.
    pub cache_write: bool,
    /// Cap mapped-entity findings emitted per component (keeps JSON stable/small).
    pub max_entity_findings_per_component: usize,
}

impl Default for ArchitectInventoryOptions {
    fn default() -> Self {
        Self {
            threads: Some(2),
            cache_write: true,
            max_entity_findings_per_component: 8,
        }
    }
}

#[derive(Clone)]
struct ComponentCatalog {
    capabilities: &'static [&'static str],
    hot_paths: &'static [(&'static str, &'static str)],
    footguns: &'static [(&'static str, &'static str)],
    error_prone: &'static [(&'static str, &'static str)],
    optimization: &'static [(&'static str, &'static str)],
    /// Extra relative paths (beyond the crate entrypoint) included in the fixture subset.
    extra_fixtures: &'static [&'static str],
}

fn catalog_for(component: &str) -> ComponentCatalog {
    match component {
        "parser" => ComponentCatalog {
            capabilities: &[
                "multi-grammar tree-sitter ingestion (PARSER-100/101)",
                "PARSER-103 CPU worker pool",
                "PARSER-104 cross-language ASG boundary mapping",
            ],
            hot_paths: &[
                (
                    "crates/symbotree-parser/src/worker_pool.rs",
                    "concurrent parse dispatch",
                ),
                ("crates/symbotree-parser/src/asg.rs", "ASG edge discovery"),
            ],
            footguns: &[(
                "crates/symbotree-parser/src/lib.rs",
                "incomplete macros / ERROR nodes poison H_node fidelity",
            )],
            error_prone: &[(
                "crates/symbotree-parser/src/cpp_preprocessor.rs",
                "C++ preprocessor edge cases surface as ERROR/MISSING",
            )],
            optimization: &[(
                "crates/symbotree-parser/src/worker_pool.rs",
                "pool sizing / job batching candidates for BOOTSTRAP-702 signals",
            )],
            extra_fixtures: &["samples/hello/hello.rs", "samples/asg/handler.go"],
        },
        "cache" => ComponentCatalog {
            capabilities: &[
                "SQLite WAL AST hash cache (CACHE-201)",
                "differential subtree invalidation (CACHE-202)",
                "secret masking boundary (CACHE-203)",
                "MVCC concurrent readers (CACHE-204)",
            ],
            hot_paths: &[(
                "crates/symbotree-cache/src/lib.rs",
                "upsert_parse / root_hash",
            )],
            footguns: &[(
                "crates/symbotree-cache/src/lib.rs",
                "content vs structural HashMode mix-ups invalidate wrong subtrees",
            )],
            error_prone: &[(
                "crates/symbotree-cache/src/diff.rs",
                "differential scan false-negatives when baseline path drifts",
            )],
            optimization: &[(
                "crates/symbotree-cache/src/mvcc.rs",
                "WAL checkpoint / busy-timeout tuning under soak",
            )],
            extra_fixtures: &["samples/diff/file_A.cpp"],
        },
        "stream" => ComponentCatalog {
            capabilities: &[
                "AST→symbol stream (STREAM-301)",
                "PageRank salience (STREAM-302)",
                "semantic anchors (STREAM-303)",
                "token-reduction / TTFT benchmarks (STREAM-304)",
            ],
            hot_paths: &[
                (
                    "crates/symbotree-stream/src/serialize.rs",
                    "serialize_ranked_cached",
                ),
                ("crates/symbotree-stream/src/encode.rs", "encode_dense"),
            ],
            footguns: &[(
                "crates/symbotree-stream/src/benchmark.rs",
                "threshold percentile sensitivity can flip token-reduction DoD",
            )],
            error_prone: &[(
                "crates/symbotree-stream/src/filter.rs",
                "over-filtering drops Handler/MemoryPointer anchors",
            )],
            optimization: &[(
                "crates/symbotree-stream/src/benchmark.rs",
                "STREAM-304 suite hot fixtures for prompt-cache hit-rate",
            )],
            extra_fixtures: &["samples/benchmark/r06_market_data/main.rs"],
        },
        "engine" => ComponentCatalog {
            capabilities: &[
                "structural intent routing (ENGINE-401)",
                "Z3 SMT gatekeeping (ENGINE-402)",
                "BMC time budget (ENGINE-403)",
                "constrained decoding (ENGINE-404)",
            ],
            hot_paths: &[
                (
                    "crates/symbotree-engine/src/smt/mod.rs",
                    "Z3 / BMC gate path",
                ),
                ("crates/symbotree-engine/src/router.rs", "intent router"),
            ],
            footguns: &[(
                "crates/symbotree-engine/src/engine.rs",
                "BMC budget exhaustion looks like a soft deny — do not retry blindly",
            )],
            error_prone: &[(
                "crates/symbotree-engine/src/constrained/mod.rs",
                "constrained decode grammar drift rejects valid surgery intents",
            )],
            optimization: &[(
                "crates/symbotree-engine/src/prefill.rs",
                "prefill latency / KV-cache VRAM Pareto candidates",
            )],
            extra_fixtures: &["samples/intent/raw_sql.c"],
        },
        "decoder" => ComponentCatalog {
            capabilities: &[
                "local AST surgery (DECODER-501)",
                "strict fidelity (DECODER-502)",
                "topo DAG lock (DECODER-503)",
                "O(1) Stage-4 rollback (DECODER-504)",
            ],
            hot_paths: &[
                (
                    "crates/symbotree-decoder/src/surgery.rs",
                    "localize + splice",
                ),
                ("crates/symbotree-decoder/src/rollback.rs", "O(1) rollback"),
            ],
            footguns: &[(
                "crates/symbotree-decoder/src/admit.rs",
                "Stage-4 deny without rollback leaves Shadow Graph dirty",
            )],
            error_prone: &[(
                "crates/symbotree-decoder/src/localize.rs",
                "missing H_node target aborts surgery mid-batch",
            )],
            optimization: &[(
                "crates/symbotree-decoder/src/codegen.rs",
                "self-hosted encoder/patcher emit paths (BOOTSTRAP-703)",
            )],
            extra_fixtures: &["samples/bootstrap/inefficient_sort_parser.cpp"],
        },
        "instrument" => ComponentCatalog {
            capabilities: &[
                "bpftime userspace probes (INSTRUMENT-601)",
                "object staleness / #OBJ_* (INSTRUMENT-602)",
                "USDT JIT probes (INSTRUMENT-603)",
                "ring-buffer telemetry (INSTRUMENT-604)",
            ],
            hot_paths: &[
                (
                    "crates/symbotree-instrument/src/engine.rs",
                    "probe attach + IP→H_node",
                ),
                (
                    "crates/symbotree-instrument/src/ringbuf.rs",
                    "telemetry drain",
                ),
            ],
            footguns: &[(
                "crates/symbotree-instrument/src/engine.rs",
                "rootless attach failure must not silently drop IP→H_node links",
            )],
            error_prone: &[(
                "crates/symbotree-instrument/src/staleness.rs",
                "FROZEN_UNOPTIMIZABLE H_node failure events under GC pressure",
            )],
            optimization: &[(
                "crates/symbotree-instrument/src/risk.rs",
                "high-risk site correlation feeds QUANT-904 / PGO hooks",
            )],
            extra_fixtures: &["samples/instrument/risk_sites.cpp"],
        },
        "bootstrap" => ComponentCatalog {
            capabilities: &[
                "Stage 1 host-parse (BOOTSTRAP-701)",
                "Stage 2 PGO/Pareto self-optimize (BOOTSTRAP-702)",
                "Stage 3 full self-hosting (BOOTSTRAP-703)",
                "AUTONOMY-1503 architect inventory",
            ],
            hot_paths: &[
                (
                    "crates/symbotree-bootstrap/src/host_parse.rs",
                    "self-ingest + parity",
                ),
                (
                    "crates/symbotree-bootstrap/src/architect_inventory.rs",
                    "capability inventory emit",
                ),
            ],
            footguns: &[(
                "crates/symbotree-bootstrap/src/self_optimize.rs",
                "H_current = H_cached halt is success, not a failed rewrite",
            )],
            error_prone: &[(
                "crates/symbotree-bootstrap/src/self_host.rs",
                "hot-swap / exec-replace must stay gated off production soak",
            )],
            optimization: &[(
                "samples/bootstrap/inefficient_sort_parser.cpp",
                "injected sort hot-path remains the BOOTSTRAP-702 benchmark",
            )],
            extra_fixtures: &["samples/bootstrap/self_host_multipass.cpp"],
        },
        "sast" => ComponentCatalog {
            capabilities: &[
                "incremental differential SAST + SARIF (CI-1003)",
                "zero-trust supply-chain AST audit (SECURITY-801)",
                "vuln remediation planner (SECURITY-802)",
            ],
            hot_paths: &[("crates/symbotree-sast/src/scan.rs", "changed-subtree SAST")],
            footguns: &[(
                "crates/symbotree-sast/src/scan.rs",
                "baseline-dir mismatch yields false-negative SARIF",
            )],
            error_prone: &[(
                "crates/symbotree-sast/src/rules.rs",
                "unsafe string-execution rule must fire on samples/sast/unsafe_exec.c",
            )],
            optimization: &[(
                "crates/symbotree-sast/src/sarif.rs",
                "SARIF emit path for CI gate aggregation",
            )],
            extra_fixtures: &["samples/sast/unsafe_exec.c", "samples/sast/safe_baseline.c"],
        },
        "quant" => ComponentCatalog {
            capabilities: &[
                "Python→C++ translate (QUANT-901)",
                "low-latency execution modules (QUANT-902)",
                "Z3 structural risk gate (QUANT-903)",
                "eBPF latency profiling → H_node (QUANT-904)",
            ],
            hot_paths: &[
                (
                    "crates/symbotree-quant/src/module.rs",
                    "module compile/benchmark",
                ),
                (
                    "crates/symbotree-quant/src/latency_profile.rs",
                    "spike→H_node map",
                ),
            ],
            footguns: &[(
                "crates/symbotree-quant/src/risk_gate.rs",
                "inject_risk_bypass is test-only — never enable on soak",
            )],
            error_prone: &[(
                "crates/symbotree-quant/src/validate.rs",
                "translation fidelity failures block module admission",
            )],
            optimization: &[(
                "crates/symbotree-quant/src/latency_profile.rs",
                "latency spike nodes are AUTONOMY optimize candidates",
            )],
            extra_fixtures: &["samples/quant/black_scholes.py"],
        },
        "cli" => ComponentCatalog {
            capabilities: &[
                "unified symbotree CLI (CLI-1101)",
                "host-parse / self-optimize / self-host / architect-inventory",
                "scan / asg / stream --benchmark surfaces",
            ],
            hot_paths: &[("crates/symbotree-cli/src/main.rs", "subcommand dispatch")],
            footguns: &[(
                "crates/symbotree-cli/src/main.rs",
                "agents must use --format json; text mode breaks orchestrator parsers",
            )],
            error_prone: &[(
                "crates/symbotree-cli/src/main.rs",
                "global --cache / --vault defaults interact with soak artifact dirs",
            )],
            optimization: &[(
                "crates/symbotree-cli/src/main.rs",
                "release binary required for parse-latency / doctor CI budgets",
            )],
            extra_fixtures: &[],
        },
        "daemon" => ComponentCatalog {
            capabilities: &[
                "MCP/JSON-RPC over UNIX socket (CLI-1102)",
                "authenticated remote TCP gateway (AUTONOMY-1502)",
                "autonomy least-privilege tool allowlist",
            ],
            hot_paths: &[
                ("crates/symbotree-daemon/src/server.rs", "request fan-out"),
                (
                    "crates/symbotree-daemon/src/mcp.rs",
                    "tools/list + tools/call",
                ),
            ],
            footguns: &[(
                "crates/symbotree-daemon/src/allowlist.rs",
                "mutating tools must stay hidden under autonomy allowlist",
            )],
            error_prone: &[(
                "crates/symbotree-daemon/src/auth.rs",
                "unauthenticated /mcp and /rpc must hard-fail 401",
            )],
            optimization: &[(
                "crates/symbotree-daemon/src/platform.rs",
                "query_ast_node / run_sast_scan are the Cursor read-only hot path",
            )],
            extra_fixtures: &["samples/hello/hello.py"],
        },
        _ => ComponentCatalog {
            capabilities: &[],
            hot_paths: &[],
            footguns: &[],
            error_prone: &[],
            optimization: &[],
            extra_fixtures: &[],
        },
    }
}

/// Resolve the crate entrypoint relative to the repo root (`src/lib.rs` or `src/main.rs`).
pub fn crate_entrypoint(repo_root: &Path, crate_name: &str) -> Option<PathBuf> {
    let base = repo_root.join("crates").join(crate_name).join("src");
    for name in ["lib.rs", "main.rs"] {
        let candidate = base.join(name);
        if candidate.is_file() {
            return Some(
                candidate
                    .strip_prefix(repo_root)
                    .unwrap_or(&candidate)
                    .to_path_buf(),
            );
        }
    }
    None
}

/// Build the fixture-subset paths used for the host-parse pass.
pub fn fixture_subset_paths(repo_root: &Path) -> Vec<String> {
    let mut paths = BTreeSet::new();
    for (component, crate_name) in REQUIRED_COMPONENTS {
        if let Some(ep) = crate_entrypoint(repo_root, crate_name) {
            paths.insert(ep.to_string_lossy().into_owned());
        }
        let cat = catalog_for(component);
        for extra in cat.extra_fixtures {
            if repo_root.join(extra).is_file() {
                paths.insert((*extra).to_string());
            }
        }
        // Include catalog-linked Rust/C++ files so findings can resolve H_node.
        for (path, _) in cat
            .hot_paths
            .iter()
            .chain(cat.footguns.iter())
            .chain(cat.error_prone.iter())
            .chain(cat.optimization.iter())
        {
            let p = repo_root.join(path);
            if p.is_file() {
                paths.insert((*path).to_string());
            }
        }
    }
    paths.into_iter().collect()
}

fn rel_string(repo_root: &Path, path: &Path) -> String {
    path.strip_prefix(repo_root)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

struct FindingDraft<'a> {
    category: FindingCategory,
    component: &'a str,
    path: &'a str,
    detail: &'a str,
    severity: &'a str,
    h_node: Option<String>,
    node_id: Option<u64>,
    name: Option<String>,
}

fn finding(draft: FindingDraft<'_>) -> InventoryFinding {
    InventoryFinding {
        category: draft.category,
        component: draft.component.to_string(),
        path: draft.path.to_string(),
        h_node: draft.h_node,
        node_id: draft.node_id,
        name: draft.name,
        detail: draft.detail.to_string(),
        severity: draft.severity.to_string(),
    }
}

fn link_from_map(
    path_index: &BTreeMap<String, Vec<(String, u64, String)>>,
    path: &str,
) -> (Option<String>, Option<u64>, Option<String>) {
    if let Some(entries) = path_index.get(path) {
        if let Some((name, node_id, hash)) = entries.first() {
            return (Some(hash.clone()), Some(*node_id), Some(name.clone()));
        }
    }
    // Prefix match: catalog may point at a directory / module path.
    for (mapped_path, entries) in path_index {
        if mapped_path.starts_with(path) || path.starts_with(mapped_path) {
            if let Some((name, node_id, hash)) = entries.first() {
                return (Some(hash.clone()), Some(*node_id), Some(name.clone()));
            }
        }
    }
    (None, None, None)
}

fn scan_error_prone_patterns(source: &str) -> Vec<&'static str> {
    let mut hits = Vec::new();
    if source.contains("unwrap(") || source.contains(".unwrap()") {
        hits.push("unwrap()/expect()-heavy fallible surface");
    }
    if source.contains("panic!(") {
        hits.push("panic! on error path");
    }
    if source.contains("todo!(") || source.contains("unimplemented!(") {
        hits.push("todo!/unimplemented! placeholder");
    }
    if source.contains("unsafe ") || source.contains("unsafe{") || source.contains("unsafe {") {
        hits.push("unsafe block / FFI surface");
    }
    hits
}

/// Discover missing required crates under `repo_root/crates`.
pub fn detect_missing_crates(repo_root: &Path) -> Vec<String> {
    let mut missing = Vec::new();
    for (component, crate_name) in REQUIRED_COMPONENTS {
        let dir = repo_root.join("crates").join(crate_name);
        if !dir.is_dir() {
            missing.push(format!("{component} ({crate_name})"));
        }
    }
    missing
}

/// Build a machine-readable capability + risk inventory for all first-party crates.
pub fn build_architect_inventory(
    repo_root: &Path,
    cache: &mut AstCache,
    options: &ArchitectInventoryOptions,
) -> Result<ArchitectInventory> {
    if !repo_root.is_dir() {
        bail!(
            "architect inventory root not found: {}",
            repo_root.display()
        );
    }

    let missing = detect_missing_crates(repo_root);
    let fixture_subset = fixture_subset_paths(repo_root);

    // Host-parse only the fixture subset (crate entrypoints + catalog samples).
    let host_opts = HostParseOptions {
        threads: options.threads,
        cache_write: options.cache_write,
        require_error_free: false,
        require_parity: false,
        explicit_files: fixture_subset.iter().map(PathBuf::from).collect(),
        ..HostParseOptions::default()
    };

    let report = host_parse(repo_root, cache, &host_opts)
        .with_context(|| "host-parse fixture subset for architect inventory")?;

    // Index mapped entities by relative path for H_node linking.
    let mut path_index: BTreeMap<String, Vec<(String, u64, String)>> = BTreeMap::new();
    for entity in &report.mapped {
        path_index.entry(entity.path.clone()).or_default().push((
            entity.name.clone(),
            entity.node_id,
            entity.node_hash.as_str().to_string(),
        ));
    }
    for entries in path_index.values_mut() {
        entries.sort();
        entries.dedup();
    }

    let mut components = Vec::with_capacity(REQUIRED_COMPONENTS.len());
    let mut all_findings = Vec::new();

    for (component, crate_name) in REQUIRED_COMPONENTS {
        let crate_path = format!("crates/{crate_name}");
        let present = repo_root.join(&crate_path).is_dir();
        let entrypoint = crate_entrypoint(repo_root, crate_name).map(|p| rel_string(repo_root, &p));
        let cat = catalog_for(component);

        let root_h_node = entrypoint.as_ref().and_then(|ep| {
            cache
                .root_hash(ep)
                .ok()
                .flatten()
                .map(|h| h.as_str().to_string())
        });

        let mapped_entities = report
            .mapped
            .iter()
            .filter(|e| e.path.starts_with(&crate_path))
            .count();

        let mut hot_paths = Vec::new();
        for (path, detail) in cat.hot_paths {
            let (h_node, node_id, name) = link_from_map(&path_index, path);
            let f = finding(FindingDraft {
                category: FindingCategory::HotPath,
                component,
                path,
                detail,
                severity: "medium",
                h_node,
                node_id,
                name,
            });
            hot_paths.push(f.clone());
            all_findings.push(f);
        }

        let mut footguns = Vec::new();
        for (path, detail) in cat.footguns {
            let (h_node, node_id, name) = link_from_map(&path_index, path);
            let f = finding(FindingDraft {
                category: FindingCategory::Footgun,
                component,
                path,
                detail,
                severity: "high",
                h_node,
                node_id,
                name,
            });
            footguns.push(f.clone());
            all_findings.push(f);
        }

        let mut error_prone_surfaces = Vec::new();
        for (path, detail) in cat.error_prone {
            let (h_node, node_id, name) = link_from_map(&path_index, path);
            let f = finding(FindingDraft {
                category: FindingCategory::ErrorProne,
                component,
                path,
                detail,
                severity: "high",
                h_node,
                node_id,
                name,
            });
            error_prone_surfaces.push(f.clone());
            all_findings.push(f);
        }

        // Heuristic ERROR-prone scan of the entrypoint source.
        if let Some(ref ep) = entrypoint {
            if let Ok(source) = fs::read_to_string(repo_root.join(ep)) {
                for detail in scan_error_prone_patterns(&source) {
                    let (h_node, node_id, name) = link_from_map(&path_index, ep);
                    let f = finding(FindingDraft {
                        category: FindingCategory::ErrorProne,
                        component,
                        path: ep,
                        detail,
                        severity: "medium",
                        h_node,
                        node_id,
                        name,
                    });
                    error_prone_surfaces.push(f.clone());
                    all_findings.push(f);
                }
            }
        }

        let mut optimization_candidates = Vec::new();
        for (path, detail) in cat.optimization {
            let (h_node, node_id, name) = link_from_map(&path_index, path);
            let f = finding(FindingDraft {
                category: FindingCategory::OptimizationCandidate,
                component,
                path,
                detail,
                severity: "low",
                h_node,
                node_id,
                name,
            });
            optimization_candidates.push(f.clone());
            all_findings.push(f);
        }

        // Attach a sample of host-parse mapped entities as capability-linked findings.
        let mut entity_cap = 0usize;
        for entity in report
            .mapped
            .iter()
            .filter(|e| e.path.starts_with(&crate_path))
        {
            if entity_cap >= options.max_entity_findings_per_component {
                break;
            }
            if !matches!(entity.kind, MappedEntityKind::Function) {
                continue;
            }
            let f = finding(FindingDraft {
                category: FindingCategory::Capability,
                component,
                path: &entity.path,
                detail: "host-parse mapped function with durable H_node",
                severity: "info",
                h_node: Some(entity.node_hash.as_str().to_string()),
                node_id: Some(entity.node_id),
                name: Some(entity.name.clone()),
            });
            all_findings.push(f);
            entity_cap += 1;
        }

        let capabilities: Vec<String> = cat.capabilities.iter().map(|s| (*s).to_string()).collect();
        for cap in &capabilities {
            let path = entrypoint.clone().unwrap_or_else(|| crate_path.clone());
            let (h_node, node_id, name) = link_from_map(&path_index, &path);
            all_findings.push(finding(FindingDraft {
                category: FindingCategory::Capability,
                component,
                path: &path,
                detail: cap,
                severity: "info",
                h_node: h_node.or_else(|| root_h_node.clone()),
                node_id,
                name,
            }));
        }

        components.push(ComponentInventory {
            component: (*component).to_string(),
            crate_name: (*crate_name).to_string(),
            crate_path,
            present,
            entrypoint,
            capabilities,
            hot_paths,
            footguns,
            error_prone_surfaces,
            optimization_candidates,
            mapped_entities,
            root_h_node,
        });
    }

    // Stable ordering for deterministic JSON.
    all_findings.sort_by(|a, b| {
        (&a.component, &a.category, &a.path, &a.detail).cmp(&(
            &b.component,
            &b.category,
            &b.path,
            &b.detail,
        ))
    });

    let ok = missing.is_empty()
        && components.iter().all(|c| c.present)
        && components.len() == REQUIRED_COMPONENTS.len()
        && all_findings.iter().all(|f| !f.path.is_empty());

    let detail = if ok {
        format!(
            "inventory covers {} first-party crates; {} findings; host-parse mapped {}",
            components.len(),
            all_findings.len(),
            report.mapped.len()
        )
    } else if !missing.is_empty() {
        format!("missing required crates: {}", missing.join(", "))
    } else {
        "inventory incomplete".into()
    };

    info!(
        ticket = INVENTORY_TICKET,
        components = components.len(),
        findings = all_findings.len(),
        missing = missing.len(),
        ok,
        "architect inventory built"
    );

    Ok(ArchitectInventory {
        ticket: INVENTORY_TICKET.to_string(),
        schema_version: INVENTORY_SCHEMA_VERSION,
        root: repo_root.display().to_string(),
        components,
        missing_crates: missing,
        findings: all_findings,
        fixture_subset,
        host_parse_files: report.files_parsed,
        host_parse_mapped: report.mapped.len(),
        ok,
        detail,
    })
}

/// Convenience: open/create a cache at `cache_path` and build the inventory.
pub fn build_architect_inventory_at(
    repo_root: &Path,
    cache_path: &Path,
    options: &ArchitectInventoryOptions,
) -> Result<ArchitectInventory> {
    if let Some(parent) = cache_path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("creating cache dir {}", parent.display()))?;
    }
    let mut cache = AstCache::open(cache_path.to_str().context("cache path is not UTF-8")?)?;
    build_architect_inventory(repo_root, &mut cache, options)
}

/// Assert AUTONOMY-1503 DoD: every required crate present; findings link path (+ H_node when mapped).
pub fn assert_architect_inventory_dod(inventory: &ArchitectInventory) -> Result<()> {
    if !inventory.missing_crates.is_empty() {
        bail!(
            "AUTONOMY-1503 missing crates: {}",
            inventory.missing_crates.join(", ")
        );
    }
    if inventory.components.len() != REQUIRED_COMPONENTS.len() {
        bail!(
            "expected {} components, got {}",
            REQUIRED_COMPONENTS.len(),
            inventory.components.len()
        );
    }
    for (component, _) in REQUIRED_COMPONENTS {
        if !inventory
            .components
            .iter()
            .any(|c| c.component == *component)
        {
            bail!("component `{component}` missing from inventory");
        }
    }
    if inventory.findings.is_empty() {
        bail!("inventory emitted zero findings");
    }
    for finding in &inventory.findings {
        if finding.path.is_empty() {
            bail!("finding missing path: {:?}", finding);
        }
    }
    // At least one finding per component must carry an H_node after host-parse.
    for component in inventory.components.iter().filter(|c| c.present) {
        let linked = inventory
            .findings
            .iter()
            .any(|f| f.component == component.component && f.h_node.is_some());
        if !linked {
            bail!(
                "component `{}` has no H_node-linked findings",
                component.component
            );
        }
    }
    if !inventory.ok {
        bail!("inventory.ok is false: {}", inventory.detail);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn required_components_are_eleven() {
        assert_eq!(REQUIRED_COMPONENTS.len(), 11);
    }

    #[test]
    fn detect_missing_on_empty_root() {
        let tmp = tempfile::tempdir().unwrap();
        let missing = detect_missing_crates(tmp.path());
        assert_eq!(missing.len(), REQUIRED_COMPONENTS.len());
    }
}
