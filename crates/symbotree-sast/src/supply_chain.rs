//! Supply-chain zero-trust auditing (SECURITY-801).
//!
//! Ingests a known-safe third-party package revision into the CACHE-201 SQLite
//! AST store (caching each file's \(H_{node}\) roll-up), then on a version bump
//! runs CACHE-202's incremental differential scan and CI-1003 pattern queries
//! over changed subtrees only. Newly introduced shell/exec, network, disk, or
//! RawSQLExecution sinks without a matching documented benign capability
//! change are treated as a supply-chain attack and block install/merge
//! admission. Pure structural refactors that introduce no such sinks are
//! admitted.

use crate::rules::{
    is_supply_chain_rule, match_rule, supply_chain_rule_ids, supply_chain_rules, Severity,
};
use crate::scan::{scan_changed_subtrees, SastFinding, SastScanStats};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;
use symbotree_cache::{AstCache, HashMode};
use symbotree_core::{leaf_text, AstNode, Language, ParseResult};
use symbotree_stream::{classify_kind, IntentOp};
use thiserror::Error;
use tracing::info_span;

/// Install / merge admission for a dependency update.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdmissionDecision {
    /// No unexpected supply-chain sinks — safe to install / merge.
    Admitted,
    /// Unexpected malicious structural nodes — block install / merge.
    Blocked,
}

impl AdmissionDecision {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Admitted => "admitted",
            Self::Blocked => "blocked",
        }
    }

    pub fn blocks_install(self) -> bool {
        matches!(self, Self::Blocked)
    }
}

/// One unexpected supply-chain sink found in a dependency update delta.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupplyChainFinding {
    pub rule_id: String,
    pub severity: Severity,
    pub message: String,
    pub path: String,
    pub matched_name: String,
    pub node_id: u64,
    pub start_byte: usize,
    pub end_byte: usize,
    pub start_row: usize,
    pub start_column: usize,
    pub end_row: usize,
    pub end_column: usize,
    pub change_kind: String,
    /// True when package docs/changelog acknowledge this capability.
    pub documented: bool,
}

/// Per-file differential audit result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupplyChainFileReport {
    pub path: String,
    pub unchanged: bool,
    pub was_cached: bool,
    pub unexpected_findings: Vec<SupplyChainFinding>,
    pub benign_structural_change: bool,
    pub stats: SastScanStats,
    pub baseline_sink_count: usize,
    pub update_sink_count: usize,
}

/// Package-level audit report used to gate install / merge admission.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupplyChainAuditReport {
    pub package_name: String,
    pub baseline_version: String,
    pub update_version: String,
    pub admission: AdmissionDecision,
    /// Convenience mirror of `admission.blocks_install()`.
    pub blocked: bool,
    pub unexpected_findings: Vec<SupplyChainFinding>,
    /// True when at least one file had CACHE-202 changes but no attack sinks.
    pub benign_structural_changes: bool,
    pub documented_capabilities: Vec<String>,
    pub files: Vec<SupplyChainFileReport>,
    pub files_audited: usize,
    pub elapsed_us: u64,
}

/// Options for [`audit_package_update`].
#[derive(Debug, Clone, Default)]
pub struct SupplyChainAuditOptions {
    pub package_name: Option<String>,
    pub baseline_version: Option<String>,
    pub update_version: Option<String>,
    /// Free-form changelog / README text that may document new capabilities.
    pub documentation: Option<String>,
    pub hash_mode: Option<HashMode>,
}

#[derive(Debug, Error)]
pub enum SupplyChainError {
    #[error("baseline package directory not found: {0}")]
    MissingBaseline(PathBuf),
    #[error("update package directory not found: {0}")]
    MissingUpdate(PathBuf),
    #[error("no auditable source files found under update package")]
    EmptyPackage,
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Msg(String),
}

impl From<anyhow::Error> for SupplyChainError {
    fn from(err: anyhow::Error) -> Self {
        Self::Msg(format!("{err:#}"))
    }
}

/// Relative source paths under `root` that the polyglot parser can ingest.
pub fn discover_package_sources(root: &Path) -> Result<Vec<PathBuf>, SupplyChainError> {
    if !root.is_dir() {
        return Err(SupplyChainError::Msg(format!(
            "package directory not found: {}",
            root.display()
        )));
    }
    let mut out = Vec::new();
    walk_sources(root, root, &mut out)?;
    out.sort();
    Ok(out)
}

fn walk_sources(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), SupplyChainError> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or_default();
            if name.starts_with('.') || name == "target" || name == "node_modules" {
                continue;
            }
            walk_sources(root, &path, out)?;
            continue;
        }
        let Some(rel) = path.strip_prefix(root).ok() else {
            continue;
        };
        let display = rel.to_string_lossy();
        if matches!(Language::from_path(display.as_ref()), Language::Unknown) {
            continue;
        }
        // Skip changelog / docs that happen to have a source extension.
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if file_name.contains("changelog") || file_name == "readme.md" {
            continue;
        }
        out.push(rel.to_path_buf());
    }
    Ok(())
}

/// Read optional package metadata (`VERSION`, `package.name`) from a package root.
pub fn read_package_meta(root: &Path) -> (Option<String>, Option<String>) {
    let name = fs::read_to_string(root.join("package.name"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let version = fs::read_to_string(root.join("VERSION"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    (name, version)
}

/// Load documentation text used to acknowledge benign capability changes.
pub fn load_documentation(paths: &[PathBuf]) -> Result<String, SupplyChainError> {
    let mut parts = Vec::new();
    for path in paths {
        if path.is_file() {
            parts.push(fs::read_to_string(path)?);
        }
    }
    Ok(parts.join("\n"))
}

/// Auto-discover CHANGELOG / README documentation under a package root.
pub fn discover_documentation(root: &Path) -> String {
    let candidates = [
        "CHANGELOG.md",
        "CHANGELOG",
        "CHANGES.md",
        "README.md",
        "README",
        "docs/CHANGES.md",
    ];
    let mut parts = Vec::new();
    for rel in candidates {
        let path = root.join(rel);
        if let Ok(text) = fs::read_to_string(&path) {
            parts.push(text);
        }
    }
    parts.join("\n")
}

/// Ingest a known-safe package revision: parse every source file and persist
/// \(H_{node}\) into `cache` as the supply-chain baseline.
pub fn ingest_baseline_package(
    cache: &mut AstCache,
    package_dir: &Path,
    parse: impl Fn(&str, &str, Language) -> Result<ParseResult, String>,
) -> Result<Vec<String>, SupplyChainError> {
    if !package_dir.is_dir() {
        return Err(SupplyChainError::MissingBaseline(package_dir.to_path_buf()));
    }
    let sources = discover_package_sources(package_dir)?;
    if sources.is_empty() {
        return Err(SupplyChainError::EmptyPackage);
    }
    let mut ingested = Vec::with_capacity(sources.len());
    for rel in sources {
        let abs = package_dir.join(&rel);
        let path_key = rel.to_string_lossy().replace('\\', "/");
        let language = Language::from_path(&path_key);
        let source = fs::read_to_string(&abs)?;
        let parsed = parse(&path_key, &source, language)
            .map_err(|e| SupplyChainError::Msg(format!("baseline parse {path_key}: {e}")))?;
        cache.upsert_parse(&parsed)?;
        ingested.push(path_key);
    }
    Ok(ingested)
}

/// Collect supply-chain sink identities `(rule_id, matched_name)` from a full AST.
pub fn collect_supply_chain_sinks(
    parsed: &ParseResult,
    source: &str,
) -> BTreeSet<(String, String)> {
    let mut sinks = BTreeSet::new();
    walk_sinks(&parsed.root, source, &mut sinks);
    sinks
}

fn walk_sinks(node: &AstNode, source: &str, out: &mut BTreeSet<(String, String)>) {
    let op = classify_kind(&node.kind);
    if matches!(op, Some(IntentOp::Call | IntentOp::Func | IntentOp::Decl)) {
        if let Some(name) = first_identifier_name(node, source) {
            if let Some(rule) = match_rule(&name, supply_chain_rules()) {
                if is_supply_chain_rule(rule.id) {
                    // Function/decl names only count for raw-SQL helper identities
                    // (mirrors CI-1003 scan semantics).
                    let keep = match op {
                        Some(IntentOp::Func | IntentOp::Decl) => rule.id == "raw-sql",
                        _ => true,
                    };
                    if keep {
                        out.insert((rule.id.to_string(), name));
                    }
                }
            }
        }
    }
    for child in &node.children {
        walk_sinks(child, source, out);
    }
}

fn first_identifier_name(node: &AstNode, source: &str) -> Option<String> {
    if is_identifier_kind(&node.kind) {
        return leaf_text(source, node).map(str::to_owned);
    }
    for child in &node.children {
        if let Some(name) = first_identifier_name(child, source) {
            return Some(name);
        }
    }
    None
}

fn is_identifier_kind(kind: &str) -> bool {
    matches!(
        kind,
        "identifier"
            | "type_identifier"
            | "name"
            | "field_identifier"
            | "property_identifier"
            | "scoped_identifier"
    )
}

/// True when free-form package documentation acknowledges a sink category.
pub fn documentation_covers(docs: &str, rule_id: &str) -> bool {
    if docs.trim().is_empty() {
        return false;
    }
    let lower = docs.to_ascii_lowercase();
    let needles: &[&str] = match rule_id {
        "cmd-injection" | "eval-exec" => &[
            "shell",
            "system(",
            "command execution",
            "exec ",
            "subprocess",
            "popen",
            "remote code",
            "rce",
        ],
        "network-egress" => &[
            "network",
            "socket",
            "http client",
            "outbound",
            "connect(",
            "egress",
            "curl",
        ],
        "disk-access" => &[
            "filesystem",
            "disk",
            "file write",
            "fwrite",
            "fopen",
            "write to disk",
        ],
        "raw-sql" => &["sql", "database query", "rawsqlexecution", "sqlite"],
        _ => return false,
    };
    needles.iter().any(|n| lower.contains(n))
}

/// Audit an incoming package revision against a known-safe baseline.
///
/// `parse` is injected so unit tests and the CLI can share the same Tree-sitter
/// path (PARSER-101..104) without coupling this crate to `symbotree-parser`.
pub fn audit_package_update(
    baseline_dir: &Path,
    update_dir: &Path,
    options: &SupplyChainAuditOptions,
    parse: impl Fn(&str, &str, Language) -> Result<ParseResult, String>,
) -> Result<SupplyChainAuditReport, SupplyChainError> {
    let span = info_span!(
        "supply_chain_audit",
        baseline = %baseline_dir.display(),
        update = %update_dir.display(),
        admission = tracing::field::Empty,
        unexpected = tracing::field::Empty,
        elapsed_us = tracing::field::Empty,
    );
    let _guard = span.enter();
    let started = Instant::now();

    if !baseline_dir.is_dir() {
        return Err(SupplyChainError::MissingBaseline(
            baseline_dir.to_path_buf(),
        ));
    }
    if !update_dir.is_dir() {
        return Err(SupplyChainError::MissingUpdate(update_dir.to_path_buf()));
    }

    let (meta_name, meta_base_ver) = read_package_meta(baseline_dir);
    let (_, meta_upd_ver) = read_package_meta(update_dir);
    let package_name = options
        .package_name
        .clone()
        .or(meta_name)
        .unwrap_or_else(|| {
            update_dir
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("dependency")
                .to_string()
        });
    let baseline_version = options
        .baseline_version
        .clone()
        .or(meta_base_ver)
        .unwrap_or_else(|| "baseline".into());
    let update_version = options
        .update_version
        .clone()
        .or(meta_upd_ver)
        .unwrap_or_else(|| "update".into());

    let docs = options
        .documentation
        .clone()
        .unwrap_or_else(|| discover_documentation(update_dir));

    let mode = options.hash_mode.unwrap_or(HashMode::Content);
    let update_sources = discover_package_sources(update_dir)?;
    if update_sources.is_empty() {
        return Err(SupplyChainError::EmptyPackage);
    }

    let mut cache = AstCache::open_in_memory()?;
    let _ingested = ingest_baseline_package(&mut cache, baseline_dir, &parse)?;

    let mut file_reports = Vec::with_capacity(update_sources.len());
    let mut all_unexpected = Vec::new();
    let mut benign_structural_changes = false;
    let mut documented_caps: BTreeSet<String> = BTreeSet::new();

    for rel in &update_sources {
        let path_key = rel.to_string_lossy().replace('\\', "/");
        let update_abs = update_dir.join(rel);
        let language = Language::from_path(&path_key);
        let update_source = fs::read_to_string(&update_abs)?;
        let update_parsed = parse(&path_key, &update_source, language)
            .map_err(|e| SupplyChainError::Msg(format!("update parse {path_key}: {e}")))?;

        // Baseline may omit a brand-new file — treat as empty baseline sinks.
        let baseline_abs = baseline_dir.join(rel);
        let (baseline_sinks, baseline_present) = if baseline_abs.is_file() {
            let baseline_source = fs::read_to_string(&baseline_abs)?;
            let baseline_parsed = parse(&path_key, &baseline_source, language)
                .map_err(|e| SupplyChainError::Msg(format!("baseline parse {path_key}: {e}")))?;
            (
                collect_supply_chain_sinks(&baseline_parsed, &baseline_source),
                true,
            )
        } else {
            (BTreeSet::new(), false)
        };

        // Ensure baseline rows exist even when discover order differed.
        if baseline_present {
            let baseline_source = fs::read_to_string(&baseline_abs)?;
            let baseline_parsed = parse(&path_key, &baseline_source, language)
                .map_err(|e| SupplyChainError::Msg(format!("baseline reparse {path_key}: {e}")))?;
            cache.upsert_parse(&baseline_parsed)?;
        }

        let diff = cache.diff_parse_with(&update_parsed, mode)?;
        let update_sinks = collect_supply_chain_sinks(&update_parsed, &update_source);
        let sast = if diff.is_unchanged() {
            crate::scan::SastScanReport {
                path: path_key.clone(),
                findings: Vec::new(),
                stats: SastScanStats::default(),
                unchanged: true,
                was_cached: diff.was_cached,
                content_change: false,
                cold_cache: diff.is_cold_cache(),
            }
        } else {
            scan_changed_subtrees(&update_parsed, &update_source, &diff)
        };

        // Primary signal: package-level sink inventory delta (update − baseline).
        // This catches SECURITY-801 network/disk rules that are intentionally
        // outside CI-1003 default_rules, while still reusing differential SAST
        // findings for precise locations when available.
        let mut unexpected = Vec::new();
        let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
        for finding in &sast.findings {
            if !is_supply_chain_rule(&finding.rule_id) {
                continue;
            }
            let key = (finding.rule_id.clone(), finding.matched_name.clone());
            if baseline_sinks.contains(&key) || !seen.insert(key.clone()) {
                continue;
            }
            let documented = documentation_covers(&docs, &finding.rule_id);
            if documented {
                documented_caps.insert(finding.rule_id.clone());
            }
            unexpected.push(finding_to_supply(finding, documented));
        }

        for (rule_id, name) in &update_sinks {
            let key = (rule_id.clone(), name.clone());
            if baseline_sinks.contains(&key) || seen.contains(&key) {
                continue;
            }
            seen.insert(key);
            let documented = documentation_covers(&docs, rule_id);
            if documented {
                documented_caps.insert(rule_id.clone());
            }
            let located = locate_sink_call(&update_parsed.root, &update_source, name);
            let change_kind = if baseline_present {
                "modified"
            } else {
                "added"
            };
            unexpected.push(SupplyChainFinding {
                rule_id: rule_id.clone(),
                severity: Severity::Error,
                message: format!(
                    "supply-chain attack surface: new `{name}` sink ({rule_id}) without baseline presence"
                ),
                path: path_key.clone(),
                matched_name: name.clone(),
                node_id: located.map(|n| n.id).unwrap_or(0),
                start_byte: located.map(|n| n.start_byte).unwrap_or(0),
                end_byte: located.map(|n| n.end_byte).unwrap_or(0),
                start_row: located.map(|n| n.start_row).unwrap_or(0),
                start_column: located.map(|n| n.start_column).unwrap_or(0),
                end_row: located.map(|n| n.end_row).unwrap_or(0),
                end_column: located.map(|n| n.end_column).unwrap_or(0),
                change_kind: change_kind.into(),
                documented,
            });
        }

        let attack_findings: Vec<_> = unexpected
            .iter()
            .filter(|f| !f.documented)
            .cloned()
            .collect();
        let benign = !diff.is_unchanged() && attack_findings.is_empty();
        if benign {
            benign_structural_changes = true;
        }
        all_unexpected.extend(attack_findings.iter().cloned());
        // Keep documented unexpected sinks in the file report for transparency,
        // but they do not contribute to blocking.
        file_reports.push(SupplyChainFileReport {
            path: path_key,
            unchanged: diff.is_unchanged(),
            was_cached: diff.was_cached,
            unexpected_findings: unexpected,
            benign_structural_change: benign,
            stats: sast.stats,
            baseline_sink_count: baseline_sinks.len(),
            update_sink_count: update_sinks.len(),
        });
        let _ = diff;
    }

    let admission = if all_unexpected.is_empty() {
        AdmissionDecision::Admitted
    } else {
        AdmissionDecision::Blocked
    };
    let elapsed_us = started.elapsed().as_micros() as u64;
    span.record("admission", admission.as_str());
    span.record("unexpected", all_unexpected.len());
    span.record("elapsed_us", elapsed_us);

    Ok(SupplyChainAuditReport {
        package_name,
        baseline_version,
        update_version,
        admission,
        blocked: admission.blocks_install(),
        unexpected_findings: all_unexpected,
        benign_structural_changes,
        documented_capabilities: documented_caps.into_iter().collect(),
        files: file_reports,
        files_audited: update_sources.len(),
        elapsed_us,
    })
}

fn locate_sink_call<'a>(
    root: &'a AstNode,
    source: &str,
    matched_name: &str,
) -> Option<&'a AstNode> {
    let mut best: Option<&AstNode> = None;
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        let op = classify_kind(&node.kind);
        if matches!(op, Some(IntentOp::Call | IntentOp::Func | IntentOp::Decl)) {
            if let Some(name) = first_identifier_name(node, source) {
                if name == matched_name {
                    let tighter = match best {
                        None => true,
                        Some(prev) => {
                            (node.end_byte - node.start_byte) < (prev.end_byte - prev.start_byte)
                        }
                    };
                    if tighter {
                        best = Some(node);
                    }
                }
            }
        }
        for child in &node.children {
            stack.push(child);
        }
    }
    best
}

fn finding_to_supply(finding: &SastFinding, documented: bool) -> SupplyChainFinding {
    SupplyChainFinding {
        rule_id: finding.rule_id.clone(),
        severity: finding.severity,
        message: finding.message.clone(),
        path: finding.path.clone(),
        matched_name: finding.matched_name.clone(),
        node_id: finding.node_id,
        start_byte: finding.start_byte,
        end_byte: finding.end_byte,
        start_row: finding.start_row,
        start_column: finding.start_column,
        end_row: finding.end_row,
        end_column: finding.end_column,
        change_kind: finding.change_kind.clone(),
        documented,
    }
}

/// Summarize which supply-chain rule ids are covered by documentation.
pub fn documented_rule_ids(docs: &str) -> Vec<&'static str> {
    supply_chain_rule_ids()
        .iter()
        .copied()
        .filter(|id| documentation_covers(docs, id))
        .collect()
}

/// Helper used by tests: audit two in-memory source maps without touching disk
/// package trees. Keys are relative path strings shared by baseline and update.
pub fn audit_source_maps(
    baseline: &HashMap<String, String>,
    update: &HashMap<String, String>,
    options: &SupplyChainAuditOptions,
    parse: impl Fn(&str, &str, Language) -> Result<ParseResult, String>,
) -> Result<SupplyChainAuditReport, SupplyChainError> {
    let tmp = tempfile_dir()?;
    let base_dir = tmp.join("baseline");
    let upd_dir = tmp.join("update");
    fs::create_dir_all(&base_dir)?;
    fs::create_dir_all(&upd_dir)?;
    for (path, src) in baseline {
        let abs = base_dir.join(path);
        if let Some(parent) = abs.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&abs, src)?;
    }
    for (path, src) in update {
        let abs = upd_dir.join(path);
        if let Some(parent) = abs.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&abs, src)?;
    }
    if let Some(docs) = &options.documentation {
        fs::write(upd_dir.join("CHANGELOG.md"), docs)?;
    }
    // Write VERSION files when provided via options so read_package_meta works.
    if let Some(v) = &options.baseline_version {
        fs::write(base_dir.join("VERSION"), v)?;
    }
    if let Some(v) = &options.update_version {
        fs::write(upd_dir.join("VERSION"), v)?;
    }
    if let Some(n) = &options.package_name {
        fs::write(base_dir.join("package.name"), n)?;
        fs::write(upd_dir.join("package.name"), n)?;
    }
    let mut opts = options.clone();
    // Prefer the in-memory docs over rediscovery when set.
    if options.documentation.is_some() {
        opts.documentation = options.documentation.clone();
    }
    audit_package_update(&base_dir, &upd_dir, &opts, parse)
}

fn tempfile_dir() -> Result<PathBuf, SupplyChainError> {
    let dir = std::env::temp_dir().join(format!(
        "symbotree-supply-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Inspect a [`CacheDiff`] + SAST report and classify admission for one file.
/// Exposed for callers that already hold CACHE-202 / CI-1003 artifacts.
pub fn classify_differential_findings(
    baseline_sinks: &BTreeSet<(String, String)>,
    findings: &[SastFinding],
    docs: &str,
    diff_unchanged: bool,
) -> (AdmissionDecision, Vec<SupplyChainFinding>, bool) {
    let mut unexpected = Vec::new();
    for finding in findings {
        if !is_supply_chain_rule(&finding.rule_id) {
            continue;
        }
        let key = (finding.rule_id.clone(), finding.matched_name.clone());
        if baseline_sinks.contains(&key) {
            continue;
        }
        let documented = documentation_covers(docs, &finding.rule_id);
        if !documented {
            unexpected.push(finding_to_supply(finding, false));
        } else {
            unexpected.push(finding_to_supply(finding, true));
        }
    }
    let attack: Vec<_> = unexpected
        .iter()
        .filter(|f| !f.documented)
        .cloned()
        .collect();
    let benign = !diff_unchanged && attack.is_empty();
    let admission = if attack.is_empty() {
        AdmissionDecision::Admitted
    } else {
        AdmissionDecision::Blocked
    };
    (admission, unexpected, benign)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documentation_covers_shell_and_network() {
        assert!(documentation_covers(
            "This release adds intentional shell execution for install hooks.",
            "cmd-injection"
        ));
        assert!(documentation_covers(
            "Adds outbound network socket client",
            "network-egress"
        ));
        assert!(!documentation_covers(
            "bugfix and refactor",
            "cmd-injection"
        ));
    }

    #[test]
    fn supply_chain_rule_ids_include_exec_and_network() {
        assert!(is_supply_chain_rule("cmd-injection"));
        assert!(is_supply_chain_rule("network-egress"));
        assert!(is_supply_chain_rule("disk-access"));
        assert!(!is_supply_chain_rule("unsafe-strcpy"));
    }
}
