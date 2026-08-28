//! WORLD-3602 — Durable WorldCommit artifact (git_sha ↔ H(S)).
//!
//! Persist/load `.symbotree/world/<world_id>/commit.json` with schema
//! `symbotree-world-commit-v1` (WORLD-3601 freeze). Indexes git tip + horizon
//! digest + minimal working-set rehydrate payload — never forks source trees.
//!
//! Law:
//! \[
//! \mathrm{reload}(\mathrm{WorldCommit})=\mathrm{bit\text{-}identical}\ H(S)
//! \quad\text{iff}\quad
//! \mathrm{git\_sha}=\mathrm{tip} \land \mathrm{parse\_ok}
//! \]
//! Mismatch / corrupt / missing ⇒ cold land (or evolve via WORLD-3603 sync),
//! never silent stale horizon use.
//!
//! Complexity: persist/load \(O(|S|)\); `git_sha` compare \(O(1)\).
//! WORLD-3603 tip sync: tip compare \(O(1)\); evolve
//! \(O(d\log n + n\log n)\) capped under \(B\) (never full re-land).
//! LIVE-0014 tip-lag honesty: plane tip vs workspace/`origin/main` compare
//! \(O(1)\); optional name-only `lag_kind` \(O(k)\) — never full-repo pack,
//! never invents sync/multi-host success.
//! No new MCP tool/mode; maturity FS never mutated.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

pub const WORLD_COMMIT_TICKET: &str = "WORLD-3602";
/// WORLD-3603 — Repo→World tip sync (git Δ → evolve ratchet). No new MCP tool.
pub const WORLD_SYNC_TICKET: &str = "WORLD-3603";
/// WORLD-3604 — World→Repo sandbox/PR → post-merge tip sync handoff. No new MCP tool.
pub const WORLD_TO_REPO_TICKET: &str = "WORLD-3604";
/// LIVE-0014 — tip-lag honesty on land/WorldCommit (O(1) SHA compare; not sync success).
pub const TIP_LAG_TICKET: &str = "LIVE-0014";
pub const WORLD_COMMIT_SCHEMA: &str = "symbotree-world-commit-v1";
pub const WORLD_COMMIT_CLAIM_BOUND: &str =
    "reload_bit_identical_iff_git_sha_matches_tip_and_parse_ok";
/// W3: after tip advance, sync completes in ≤ 1 evolve (never full re-land).
pub const WORLD_SYNC_CLAIM_BOUND: &str = "p95_turns_tip_to_H_S_leq_1_evolve_after_tip_advance";
/// W4: agent path never force-promotes to main; WorldCommit advances only after tip.
pub const WORLD_TO_REPO_CLAIM_BOUND: &str =
    "main_untouched_unless_human_merge_and_false_promote_to_main_eq_0";
/// LIVE-0014: tip compare is honesty only — never invents sync/multi-host success.
pub const TIP_LAG_CLAIM_BOUND: &str = "tip_compare_O1_not_sync_success";
/// Default compare ref when no agent workspace tip is resolvable.
pub const TIP_LAG_DEFAULT_COMPARE_REF: &str = "origin/main";
pub const MATURITY_SHA256_PIN: &str =
    "5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2";

/// One horizon / hub_bank locus — stream markers only, never source bytes.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CommitLocus {
    pub path: String,
    pub continent: String,
    pub stream_tokens: usize,
    pub body: String,
    pub value: f64,
    #[serde(default)]
    pub h_node: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CommitContinent {
    pub id: String,
    pub path: String,
    pub file_count: usize,
    pub l0_summary: String,
}

/// Minimal rehydrate payload (epic: optional Merkle / working-set object).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct WorkingSet {
    #[serde(default)]
    pub horizon: Vec<CommitLocus>,
    #[serde(default)]
    pub hub_bank: Vec<CommitLocus>,
    #[serde(default)]
    pub continents: Vec<CommitContinent>,
    #[serde(default)]
    pub retained_tokens: usize,
    #[serde(default)]
    pub candidate_stream_tokens: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct StickyMirror {
    #[serde(default)]
    pub host_id: Option<String>,
    #[serde(default)]
    pub e4_fs_stitch: Option<String>,
    #[serde(default)]
    pub affinity_key: Option<String>,
    #[serde(default)]
    pub lease_gen: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct PlasticMirror {
    #[serde(default)]
    pub durable_content_hash: Option<String>,
    #[serde(default)]
    pub sync_mode: Option<String>,
    #[serde(default)]
    pub promote_ready: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LeaseRecord {
    pub agent_id: String,
    pub scope: String,
    pub target: String,
    pub mode: String,
    #[serde(default)]
    pub expires_at: Option<String>,
    #[serde(default)]
    pub gen: Option<u64>,
}

/// Normative WorldCommit document (WORLD-3601 D1) + working_set for rehydrate.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WorldCommit {
    pub schema: String,
    pub world_id: String,
    pub git_sha: String,
    #[serde(rename = "H(S)")]
    pub h_s: String,
    #[serde(default)]
    pub retained_tokens: usize,
    #[serde(default)]
    pub sticky: Option<StickyMirror>,
    #[serde(default)]
    pub plastic: Option<PlasticMirror>,
    #[serde(default)]
    pub leases: Vec<LeaseRecord>,
    /// AGENT-3705: paths created via FileRoot/CrateRoot Inject (New≡Inject(H_file)).
    /// Evolve consumes these to stamp `delta_kinds.added` then clears them so
    /// a null-delta re-evolve keeps `never_reland`.
    #[serde(default)]
    pub created_paths: Vec<String>,
    /// WORLD-4002: Merkle / rolling digest of site-engram locus heads.
    /// Additive: omitted on pre-4002 `commit.json` (`serde default` → None).
    /// Schema id stays `symbotree-world-commit-v1` (no fork).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engrams_head: Option<String>,
    #[serde(default)]
    pub claim_bound: String,
    #[serde(default)]
    pub written_at: String,
    /// Minimal rehydrate payload — loci/stream only; not a source tree.
    #[serde(default)]
    pub working_set: WorkingSet,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadOutcome {
    /// Artifact present, parse OK, git_sha == tip — safe to rehydrate.
    MatchTip,
    /// Artifact present but tip moved — never silent-use.
    GitShaMismatch { artifact: String, tip: String },
    /// JSON / schema / H(S) integrity failure.
    Corrupt { reason: String },
    /// No file at the expected path.
    Absent,
}

#[derive(Debug, Clone)]
pub struct LoadResult {
    pub outcome: LoadOutcome,
    pub commit: Option<WorldCommit>,
    pub tip_git_sha: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone)]
pub struct PersistResult {
    pub written: bool,
    pub path: PathBuf,
    pub git_sha: String,
    pub h_s: String,
    pub reason: &'static str,
}

#[derive(Debug, Clone, Default)]
pub struct WorldCommitHonesty {
    pub loaded: bool,
    pub written: bool,
    pub git_sha: Option<String>,
    pub tip_git_sha: Option<String>,
    pub h_s: Option<String>,
    pub path: Option<String>,
    pub reason: String,
    pub rehydrated: bool,
    pub maturity_fs_mutated: bool,
    /// WORLD-4002 honesty (additive; None on pre-4002 artifacts).
    pub engrams_head: Option<String>,
    pub engrams_head_present: bool,
}

impl WorldCommitHonesty {
    pub fn absent(tip: &str) -> Self {
        Self {
            loaded: false,
            written: false,
            git_sha: None,
            tip_git_sha: Some(tip.to_string()),
            h_s: None,
            path: None,
            reason: "absent".into(),
            rehydrated: false,
            maturity_fs_mutated: false,
            engrams_head: None,
            engrams_head_present: false,
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "ticket": WORLD_COMMIT_TICKET,
            "schema": WORLD_COMMIT_SCHEMA,
            "world_commit_loaded": self.loaded,
            "world_commit_written": self.written,
            "world_commit_git_sha": self.git_sha,
            "tip_git_sha": self.tip_git_sha,
            "H(S)": self.h_s,
            "path": self.path,
            "reason": self.reason,
            "rehydrated": self.rehydrated,
            "maturity_fs_mutated": self.maturity_fs_mutated,
            "engrams_head": self.engrams_head,
            "engrams_head_present": self.engrams_head_present,
            "claim_bound": WORLD_COMMIT_CLAIM_BOUND,
            "complexity": {
                "persist": "O(|S|)",
                "load": "O(|S|)",
                "git_sha_compare": "O(1)",
            },
        })
    }
}

/// Relative path under workspace: `.symbotree/world/<world_id>/commit.json`.
/// Override base via `SYMBOTREE_WORLD_DIR` (absolute or workspace-relative) for
/// isolated tests — never the maturity filename.
pub fn commit_rel_path(world_id: &str) -> String {
    let safe = sanitize_world_id(world_id);
    format!(".symbotree/world/{safe}/commit.json")
}

pub fn commit_abs_path(root: &Path, world_id: &str) -> PathBuf {
    if let Ok(raw) = std::env::var("SYMBOTREE_WORLD_DIR") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            let base = PathBuf::from(trimmed);
            let base = if base.is_absolute() {
                base
            } else {
                root.join(base)
            };
            return base.join(sanitize_world_id(world_id)).join("commit.json");
        }
    }
    root.join(commit_rel_path(world_id))
}

fn sanitize_world_id(world_id: &str) -> String {
    world_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Resolve current tip SHA. Prefer `git rev-parse HEAD` (O(1) compare later).
pub fn git_tip_sha(root: &Path) -> Result<String, String> {
    git_rev_parse_ref(root, "HEAD")
}

/// Resolve any git ref to a full SHA (`git rev-parse <ref>`). \(O(1)\) vs tip length.
pub fn git_rev_parse_ref(root: &Path, git_ref: &str) -> Result<String, String> {
    let output = Command::new("git")
        .args(["rev-parse", git_ref])
        .current_dir(root)
        .output()
        .map_err(|e| format!("git_rev_parse_failed: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "git_rev_parse_nonzero: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let sha = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if sha.len() < 7 || !sha.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!("git_sha_malformed: {sha}"));
    }
    Ok(sha)
}

/// LIVE-0014 lag kind. `docs_only` / `code` only when a cheap name-only diff succeeds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipLagKind {
    None,
    DocsOnly,
    Code,
    Unknown,
}

impl TipLagKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::DocsOnly => "docs_only",
            Self::Code => "code",
            Self::Unknown => "unknown",
        }
    }
}

/// LIVE-0014 tip-lag honesty envelope (land/WorldCommit attach). Not a sync mutator.
#[derive(Debug, Clone)]
pub struct TipLagHonesty {
    pub present: bool,
    pub plane_tip_git_sha: String,
    pub workspace_tip_git_sha: Option<String>,
    pub origin_main_tip_git_sha: Option<String>,
    pub compare_ref: String,
    pub compare_source: String,
    pub lag_kind: TipLagKind,
}

impl TipLagHonesty {
    pub fn to_json(&self) -> Value {
        json!({
            "ticket": TIP_LAG_TICKET,
            "present": self.present,
            "plane_tip_git_sha": self.plane_tip_git_sha,
            "workspace_tip_git_sha": self.workspace_tip_git_sha,
            "origin_main_tip_git_sha": self.origin_main_tip_git_sha,
            "compare_ref": self.compare_ref,
            "compare_source": self.compare_source,
            "lag_kind": self.lag_kind.as_str(),
            "claim_bound": TIP_LAG_CLAIM_BOUND,
            "sync_applied": false,
            "mcp_tools_new": 0,
            "complexity": {
                "tip_compare": "O(1)",
                "lag_kind_name_only": "O(k_changed_paths)",
                "full_repo_pack": "refused",
            },
        })
    }
}

fn agent_workspace_root() -> Option<PathBuf> {
    for key in ["SYMBOTREE_AGENT_WORKSPACE", "SYMBOTREE_WORKSPACE"] {
        if let Ok(raw) = std::env::var(key) {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                let p = PathBuf::from(trimmed);
                if p.is_dir() {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn tip_lag_compare_ref() -> String {
    std::env::var("SYMBOTREE_TIP_COMPARE_REF")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| TIP_LAG_DEFAULT_COMPARE_REF.to_string())
}

/// LIVE-0014 compare inputs. Prefer explicit opts in tests (env pins race under LOAD≠0).
#[derive(Debug, Clone)]
pub struct TipLagOpts {
    pub agent_workspace: Option<PathBuf>,
    pub compare_ref: String,
}

impl TipLagOpts {
    pub fn from_env() -> Self {
        Self {
            agent_workspace: agent_workspace_root(),
            compare_ref: tip_lag_compare_ref(),
        }
    }
}

fn path_looks_docs_only(path: &str) -> bool {
    let p = path.trim().trim_start_matches("./");
    if p.is_empty() {
        return false;
    }
    if p.starts_with("docs/") || p.starts_with("docs\\") {
        return true;
    }
    let lower = p.to_ascii_lowercase();
    lower.ends_with(".md") || lower.ends_with(".mdx") || lower.ends_with(".txt")
}

/// Cheap \(O(k)\) name-only classification between two SHAs. Never packs the repo.
fn classify_lag_kind(root: &Path, plane_tip: &str, compare_tip: &str) -> TipLagKind {
    if plane_tip.is_empty() || compare_tip.is_empty() || plane_tip == compare_tip {
        return TipLagKind::None;
    }
    let range = format!("{plane_tip}..{compare_tip}");
    let output = Command::new("git")
        .args(["diff", "--name-only", "--diff-filter=ACMRD", &range])
        .current_dir(root)
        .output();
    let Ok(output) = output else {
        return TipLagKind::Unknown;
    };
    if !output.status.success() {
        return TipLagKind::Unknown;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut any = false;
    let mut all_docs = true;
    for line in text.lines() {
        let path = line.trim();
        if path.is_empty() {
            continue;
        }
        any = true;
        if !path_looks_docs_only(path) {
            all_docs = false;
            break;
        }
    }
    if !any {
        TipLagKind::Unknown
    } else if all_docs {
        TipLagKind::DocsOnly
    } else {
        TipLagKind::Code
    }
}

/// LIVE-0014: compare plane tip to agent workspace HEAD (preferred) or `origin/main`.
///
/// **Assumption:** compare order is (1) agent workspace HEAD when set and
/// resolvable (`SYMBOTREE_AGENT_WORKSPACE` / `SYMBOTREE_WORKSPACE`), else (2)
/// `SYMBOTREE_TIP_COMPARE_REF` (default `origin/main`) on `plane_root`.
/// Tip lag never sets plasticity `sync_applied` / never upgrades `e4_fs_stitch`.
pub fn compute_tip_lag(plane_root: &Path, plane_tip: &str) -> TipLagHonesty {
    compute_tip_lag_with(plane_root, plane_tip, &TipLagOpts::from_env())
}

pub fn compute_tip_lag_with(
    plane_root: &Path,
    plane_tip: &str,
    opts: &TipLagOpts,
) -> TipLagHonesty {
    let compare_ref = if opts.compare_ref.trim().is_empty() {
        TIP_LAG_DEFAULT_COMPARE_REF.to_string()
    } else {
        opts.compare_ref.clone()
    };
    let workspace_tip = opts
        .agent_workspace
        .as_ref()
        .and_then(|ws| git_tip_sha(ws).ok());
    let origin_main_tip = git_rev_parse_ref(plane_root, &compare_ref).ok();

    let (compare_tip, compare_source) = if let Some(ref ws_tip) = workspace_tip {
        (ws_tip.clone(), "workspace_head".to_string())
    } else if let Some(ref origin_tip) = origin_main_tip {
        (origin_tip.clone(), format!("git_ref:{compare_ref}"))
    } else {
        (
            plane_tip.to_string(),
            "compare_unresolved_eq_plane".to_string(),
        )
    };

    let present =
        !plane_tip.is_empty() && !compare_tip.is_empty() && plane_tip != compare_tip.as_str();

    let classify_root = opts
        .agent_workspace
        .as_ref()
        .filter(|_ws| workspace_tip.is_some())
        .cloned()
        .unwrap_or_else(|| plane_root.to_path_buf());
    let lag_kind = if present {
        classify_lag_kind(&classify_root, plane_tip, &compare_tip)
    } else {
        TipLagKind::None
    };

    TipLagHonesty {
        present,
        plane_tip_git_sha: plane_tip.to_string(),
        workspace_tip_git_sha: workspace_tip,
        origin_main_tip_git_sha: origin_main_tip,
        compare_ref,
        compare_source,
        lag_kind,
    }
}

/// Attach LIVE-0014 `tip_lag` onto a land/WorldCommit payload. Never mutates maturity.
pub fn attach_tip_lag(payload: &mut Value, lag: &TipLagHonesty) {
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("tip_lag".into(), lag.to_json());
    }
}

/// Convenience: compute + attach tip lag from plane root + optional plane tip override.
pub fn attach_tip_lag_for_root(payload: &mut Value, root: &Path, plane_tip: Option<&str>) {
    let plane = plane_tip
        .map(str::to_string)
        .or_else(|| git_tip_sha(root).ok())
        .unwrap_or_default();
    let lag = compute_tip_lag(root, &plane);
    attach_tip_lag(payload, &lag);
}

/// Merkle of working-set horizon — must match daemon `merkle_horizon` inputs:
/// sorted path + stream_tokens + sha256(body).
pub fn merkle_working_set(horizon: &[CommitLocus]) -> String {
    let mut hasher = Sha256::new();
    let mut rows: Vec<&CommitLocus> = horizon.iter().collect();
    rows.sort_by(|a, b| a.path.cmp(&b.path));
    for row in rows {
        hasher.update(row.path.as_bytes());
        hasher.update(b"\0");
        hasher.update(row.stream_tokens.to_string().as_bytes());
        hasher.update(b"\0");
        hasher.update(Sha256::digest(row.body.as_bytes()));
        hasher.update(b"\n");
    }
    hex::encode(hasher.finalize())
}

fn iso8601_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{secs}")
}

/// Refuse maturity path writes (WORLD-3602 / 3517 hygiene).
fn path_is_maturity(path: &Path) -> bool {
    path.file_name()
        .and_then(|s| s.to_str())
        .map(|n| n == "sigma-weights-maturity-v1.json")
        .unwrap_or(false)
}

/// Persist WorldCommit. \(O(|S|)\) serialize + atomic rename.
#[allow(clippy::too_many_arguments)] // mirrors WorldCommit field set; keep flat for call-site clarity
pub fn persist_world_commit(
    root: &Path,
    world_id: &str,
    git_sha: &str,
    h_s: &str,
    working_set: WorkingSet,
    sticky: Option<StickyMirror>,
    plastic: Option<PlasticMirror>,
    leases: Vec<LeaseRecord>,
) -> Result<PersistResult, String> {
    let path = commit_abs_path(root, world_id);
    if path_is_maturity(&path) {
        return Err("maturity_path_forbidden".into());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("world_commit_mkdir_failed: {e}"))?;
    }
    let recomputed = merkle_working_set(&working_set.horizon);
    if recomputed != h_s {
        return Err(format!(
            "world_commit_h_s_mismatch: provided={h_s} recomputed={recomputed}"
        ));
    }
    let retained_tokens = if working_set.retained_tokens > 0 {
        working_set.retained_tokens
    } else {
        working_set
            .horizon
            .iter()
            .map(|h| h.stream_tokens)
            .sum::<usize>()
    };
    // AGENT-3705: preserve pending greenfield created_paths across land/evolve/
    // lease rewrites unless the caller supplies an explicit list via
    // `record_created_path` / `consume_created_paths`.
    let prior = load_world_commit(root, world_id).commit;
    let prior_created = prior
        .as_ref()
        .map(|c| c.created_paths.clone())
        .unwrap_or_default();
    // WORLD-4002: preserve additive engrams_head across land/evolve/lease rewrites
    // (same pattern as created_paths). Schema id unchanged.
    let prior_engrams_head = prior.and_then(|c| c.engrams_head);
    let doc = WorldCommit {
        schema: WORLD_COMMIT_SCHEMA.to_string(),
        world_id: world_id.to_string(),
        git_sha: git_sha.to_string(),
        h_s: h_s.to_string(),
        retained_tokens,
        sticky,
        plastic,
        leases,
        created_paths: prior_created,
        engrams_head: prior_engrams_head,
        claim_bound: "working_set_coverage_under_B_not_omniscience".into(),
        written_at: iso8601_now(),
        working_set,
    };
    let bytes = serde_json::to_vec_pretty(&doc)
        .map_err(|e| format!("world_commit_serialize_failed: {e}"))?;
    // Atomic-ish write via temp + rename within same dir (same pattern as 3517).
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, &bytes).map_err(|e| format!("world_commit_write_failed: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| format!("world_commit_rename_failed: {e}"))?;
    Ok(PersistResult {
        written: true,
        path,
        git_sha: git_sha.to_string(),
        h_s: h_s.to_string(),
        reason: "written",
    })
}

/// WORLD-4002: stamp additive `engrams_head` onto an existing commit.json.
/// No-op when the artifact is absent (ledger may exist first). \(O(|commit|)\).
pub(crate) fn set_engrams_head(
    root: &Path,
    world_id: &str,
    digest: Option<String>,
) -> Result<(), String> {
    let load = load_world_commit(root, world_id);
    let Some(mut commit) = load.commit else {
        return Ok(());
    };
    commit.engrams_head = digest;
    write_world_commit_doc(root, &commit)?;
    Ok(())
}

/// Rewrite an already-validated [`WorldCommit`] document (preserves all fields).
fn write_world_commit_doc(root: &Path, doc: &WorldCommit) -> Result<PersistResult, String> {
    let path = commit_abs_path(root, &doc.world_id);
    if path_is_maturity(&path) {
        return Err("maturity_path_forbidden".into());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("world_commit_mkdir_failed: {e}"))?;
    }
    let bytes = serde_json::to_vec_pretty(doc)
        .map_err(|e| format!("world_commit_serialize_failed: {e}"))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, &bytes).map_err(|e| format!("world_commit_write_failed: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| format!("world_commit_rename_failed: {e}"))?;
    Ok(PersistResult {
        written: true,
        path,
        git_sha: doc.git_sha.clone(),
        h_s: doc.h_s.clone(),
        reason: "written",
    })
}

/// AGENT-3705: append a greenfield-created path to WorldCommit (idempotent).
///
/// Requires an existing WorldCommit (land first). Complexity: \(O(|created|)\)
/// append + single atomic rewrite.
pub fn record_created_path(root: &Path, world_id: &str, created: &str) -> Result<(), String> {
    let load = load_world_commit(root, world_id);
    let mut commit = load
        .commit
        .ok_or_else(|| "world_commit_absent_for_created_path".to_string())?;
    let key = created.trim();
    if key.is_empty() {
        return Err("created_path_empty".into());
    }
    if !commit.created_paths.iter().any(|p| p == key) {
        commit.created_paths.push(key.to_string());
    }
    write_world_commit_doc(root, &commit)?;
    Ok(())
}

/// AGENT-3705: return pending created paths intersecting `watch`, then clear
/// those entries so a subsequent null-delta evolve keeps `never_reland`.
pub fn consume_created_paths(
    root: &Path,
    world_id: &str,
    watch: &[String],
) -> Result<Vec<String>, String> {
    let load = load_world_commit(root, world_id);
    let Some(mut commit) = load.commit else {
        return Ok(Vec::new());
    };
    if commit.created_paths.is_empty() {
        return Ok(Vec::new());
    }
    let mut hit = Vec::new();
    let mut remain = Vec::new();
    for p in commit.created_paths.drain(..) {
        let matched = watch.iter().any(|w| w == &p || paths_equivalent(w, &p));
        if matched {
            hit.push(p);
        } else {
            remain.push(p);
        }
    }
    commit.created_paths = remain;
    if !hit.is_empty() {
        write_world_commit_doc(root, &commit)?;
    }
    Ok(hit)
}

fn paths_equivalent(a: &str, b: &str) -> bool {
    let na = a.replace('\\', "/");
    let nb = b.replace('\\', "/");
    na == nb || na.ends_with(&nb) || nb.ends_with(&na)
}

/// Load WorldCommit and classify outcome vs tip. Never panics on corrupt JSON.
pub fn load_world_commit(root: &Path, world_id: &str) -> LoadResult {
    let path = commit_abs_path(root, world_id);
    let tip = git_tip_sha(root).unwrap_or_else(|_| String::new());
    if !path.is_file() {
        return LoadResult {
            outcome: LoadOutcome::Absent,
            commit: None,
            tip_git_sha: tip,
            path,
        };
    }
    let bytes = match fs::read(&path) {
        Ok(b) => b,
        Err(e) => {
            return LoadResult {
                outcome: LoadOutcome::Corrupt {
                    reason: format!("read_failed: {e}"),
                },
                commit: None,
                tip_git_sha: tip,
                path,
            };
        }
    };
    let commit: WorldCommit = match serde_json::from_slice(&bytes) {
        Ok(c) => c,
        Err(e) => {
            return LoadResult {
                outcome: LoadOutcome::Corrupt {
                    reason: format!("parse_failed: {e}"),
                },
                commit: None,
                tip_git_sha: tip,
                path,
            };
        }
    };
    if commit.schema != WORLD_COMMIT_SCHEMA {
        return LoadResult {
            outcome: LoadOutcome::Corrupt {
                reason: format!("schema_mismatch: {}", commit.schema),
            },
            commit: Some(commit),
            tip_git_sha: tip,
            path,
        };
    }
    if commit.world_id != world_id
        && sanitize_world_id(&commit.world_id) != sanitize_world_id(world_id)
    {
        return LoadResult {
            outcome: LoadOutcome::Corrupt {
                reason: format!("world_id_mismatch: {}", commit.world_id),
            },
            commit: Some(commit),
            tip_git_sha: tip,
            path,
        };
    }
    if commit.git_sha.is_empty() || commit.h_s.is_empty() {
        return LoadResult {
            outcome: LoadOutcome::Corrupt {
                reason: "missing_git_sha_or_h_s".into(),
            },
            commit: Some(commit),
            tip_git_sha: tip,
            path,
        };
    }
    let recomputed = merkle_working_set(&commit.working_set.horizon);
    if recomputed != commit.h_s {
        return LoadResult {
            outcome: LoadOutcome::Corrupt {
                reason: format!(
                    "h_s_integrity_failed: stored={} recomputed={recomputed}",
                    commit.h_s
                ),
            },
            commit: Some(commit),
            tip_git_sha: tip,
            path,
        };
    }
    if tip.is_empty() {
        return LoadResult {
            outcome: LoadOutcome::Corrupt {
                reason: "tip_unresolved".into(),
            },
            commit: Some(commit),
            tip_git_sha: tip,
            path,
        };
    }
    if commit.git_sha != tip {
        return LoadResult {
            outcome: LoadOutcome::GitShaMismatch {
                artifact: commit.git_sha.clone(),
                tip: tip.clone(),
            },
            commit: Some(commit),
            tip_git_sha: tip,
            path,
        };
    }
    LoadResult {
        outcome: LoadOutcome::MatchTip,
        commit: Some(commit),
        tip_git_sha: tip,
        path,
    }
}

pub fn honesty_from_load(load: &LoadResult) -> WorldCommitHonesty {
    let rel = load
        .path
        .file_name()
        .map(|_| {
            // Prefer repo-relative display when possible.
            load.path
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/")
        })
        .unwrap_or_default();
    let path_disp = if rel.contains(".symbotree/world/") {
        let idx = rel.find(".symbotree/world/").unwrap_or(0);
        rel[idx..].to_string()
    } else {
        load.path.display().to_string()
    };
    match &load.outcome {
        LoadOutcome::MatchTip => {
            let c = load.commit.as_ref().expect("MatchTip has commit");
            WorldCommitHonesty {
                loaded: true,
                written: false,
                git_sha: Some(c.git_sha.clone()),
                tip_git_sha: Some(load.tip_git_sha.clone()),
                h_s: Some(c.h_s.clone()),
                path: Some(path_disp),
                reason: "loaded_bit_identical".into(),
                rehydrated: true,
                maturity_fs_mutated: false,
                engrams_head: c.engrams_head.clone(),
                engrams_head_present: c.engrams_head.is_some(),
            }
        }
        LoadOutcome::GitShaMismatch { artifact, tip } => WorldCommitHonesty {
            loaded: false,
            written: false,
            git_sha: Some(artifact.clone()),
            tip_git_sha: Some(tip.clone()),
            h_s: load.commit.as_ref().map(|c| c.h_s.clone()),
            path: Some(path_disp),
            reason: "git_sha_mismatch".into(),
            rehydrated: false,
            maturity_fs_mutated: false,
            engrams_head: load.commit.as_ref().and_then(|c| c.engrams_head.clone()),
            engrams_head_present: load
                .commit
                .as_ref()
                .and_then(|c| c.engrams_head.as_ref())
                .is_some(),
        },
        LoadOutcome::Corrupt { reason } => WorldCommitHonesty {
            loaded: false,
            written: false,
            git_sha: load.commit.as_ref().map(|c| c.git_sha.clone()),
            tip_git_sha: Some(load.tip_git_sha.clone()),
            h_s: load.commit.as_ref().map(|c| c.h_s.clone()),
            path: Some(path_disp),
            reason: format!("corrupt:{reason}"),
            rehydrated: false,
            maturity_fs_mutated: false,
            engrams_head: load.commit.as_ref().and_then(|c| c.engrams_head.clone()),
            engrams_head_present: false,
        },
        LoadOutcome::Absent => WorldCommitHonesty {
            loaded: false,
            written: false,
            git_sha: None,
            tip_git_sha: Some(load.tip_git_sha.clone()),
            h_s: None,
            path: Some(path_disp),
            reason: "absent".into(),
            rehydrated: false,
            maturity_fs_mutated: false,
            engrams_head: None,
            engrams_head_present: false,
        },
    }
}

pub fn honesty_after_write(
    prior: WorldCommitHonesty,
    persist: &PersistResult,
) -> WorldCommitHonesty {
    let path_disp = persist
        .path
        .display()
        .to_string()
        .split(".symbotree/world/")
        .nth(1)
        .map(|s| format!(".symbotree/world/{s}"))
        .unwrap_or_else(|| persist.path.display().to_string());
    WorldCommitHonesty {
        loaded: prior.loaded,
        written: persist.written,
        git_sha: Some(persist.git_sha.clone()),
        tip_git_sha: prior.tip_git_sha.or_else(|| Some(persist.git_sha.clone())),
        h_s: Some(persist.h_s.clone()),
        path: Some(path_disp),
        reason: if prior.rehydrated {
            "loaded_bit_identical".into()
        } else if prior.reason.starts_with("corrupt") || prior.reason == "git_sha_mismatch" {
            format!("{};written", prior.reason)
        } else if prior.reason == "absent" {
            "written".into()
        } else {
            persist.reason.into()
        },
        rehydrated: prior.rehydrated,
        maturity_fs_mutated: false,
        engrams_head: prior.engrams_head,
        engrams_head_present: prior.engrams_head_present,
    }
}

pub fn attach_world_commit(payload: &mut Value, honesty: &WorldCommitHonesty) {
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("world_commit".into(), honesty.to_json());
        // Flat convenience fields (mission examples).
        obj.insert("world_commit_loaded".into(), json!(honesty.loaded));
        obj.insert("world_commit_written".into(), json!(honesty.written));
        obj.insert(
            "world_commit_git_sha".into(),
            json!(honesty.git_sha.clone()),
        );
        obj.insert("world_commit_reason".into(), json!(honesty.reason.clone()));
        obj.insert("engrams_head".into(), json!(honesty.engrams_head.clone()));
        obj.insert(
            "engrams_head_present".into(),
            json!(honesty.engrams_head_present),
        );
    }
}

/// WORLD-3603 sync honesty envelope (library / CI / agent — not a new MCP tool).
#[derive(Debug, Clone)]
pub struct WorldSyncHonesty {
    pub applied: bool,
    pub lag_evolves: u32,
    pub reason: String,
    pub before_git_sha: Option<String>,
    pub after_git_sha: Option<String>,
    pub before_h_s: Option<String>,
    pub after_h_s: Option<String>,
    pub tip_git_sha: String,
    pub never_reland: bool,
    pub patch_over_b: Option<f64>,
    pub clamped: bool,
    pub context_loss: bool,
    pub ok: bool,
    pub maturity_fs_mutated: bool,
}

impl WorldSyncHonesty {
    pub fn to_json(&self) -> Value {
        json!({
            "ticket": WORLD_SYNC_TICKET,
            "claim_bound": WORLD_SYNC_CLAIM_BOUND,
            "world_sync_applied": self.applied,
            "world_sync_lag_evolves": self.lag_evolves,
            "world_sync_reason": self.reason,
            "before_git_sha": self.before_git_sha,
            "after_git_sha": self.after_git_sha,
            "before_H(S)": self.before_h_s,
            "after_H(S)": self.after_h_s,
            "tip_git_sha": self.tip_git_sha,
            "never_reland": self.never_reland,
            "patch_over_B": self.patch_over_b,
            "clamped": self.clamped,
            "context_loss": self.context_loss,
            "ok": self.ok,
            "maturity_fs_mutated": self.maturity_fs_mutated,
            "mcp_tools_new": 0,
            "complexity": {
                "tip_compare": "O(1)",
                "evolve": "O(d log n + n log n) capped under B",
                "load": "O(|S|)",
                "persist": "O(|S|)",
            },
        })
    }
}

pub fn attach_world_sync(payload: &mut Value, sync: &WorldSyncHonesty) {
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("world_sync".into(), sync.to_json());
        obj.insert("world_sync_applied".into(), json!(sync.applied));
        obj.insert("world_sync_lag_evolves".into(), json!(sync.lag_evolves));
        obj.insert("world_sync_reason".into(), json!(sync.reason.clone()));
        obj.insert("world_sync_ok".into(), json!(sync.ok));
    }
}

/// WORLD-3604 post-merge World→Repo handoff honesty (library / CI — not MCP).
#[derive(Debug, Clone)]
pub struct WorldToRepoSyncHonesty {
    pub applied: bool,
    pub sandbox_branch: Option<String>,
    pub pr_created: bool,
    pub main_untouched: bool,
    pub force_push_main: bool,
    pub false_promote_to_main: u64,
    pub lease_stub: Option<String>,
    pub post_merge_sync_applied: bool,
    pub post_merge_sync_lag_evolves: u32,
    pub post_merge_sync_reason: String,
    pub before_git_sha: Option<String>,
    pub after_git_sha: Option<String>,
    pub before_h_s: Option<String>,
    pub after_h_s: Option<String>,
    pub tip_git_sha: String,
    pub ok: bool,
    pub maturity_fs_mutated: bool,
}

impl WorldToRepoSyncHonesty {
    pub fn to_json(&self) -> Value {
        json!({
            "ticket": WORLD_TO_REPO_TICKET,
            "claim_bound": WORLD_TO_REPO_CLAIM_BOUND,
            "world_to_repo_applied": self.applied,
            "sandbox_branch": self.sandbox_branch,
            "pr_created": self.pr_created,
            "main_untouched": self.main_untouched,
            "force_push_main": self.force_push_main,
            "false_promote_to_main": self.false_promote_to_main,
            "lease_stub": self.lease_stub,
            "post_merge_sync_applied": self.post_merge_sync_applied,
            "post_merge_sync_lag_evolves": self.post_merge_sync_lag_evolves,
            "post_merge_sync_reason": self.post_merge_sync_reason,
            "before_git_sha": self.before_git_sha,
            "after_git_sha": self.after_git_sha,
            "before_H(S)": self.before_h_s,
            "after_H(S)": self.after_h_s,
            "tip_git_sha": self.tip_git_sha,
            "ok": self.ok,
            "maturity_fs_mutated": self.maturity_fs_mutated,
            "mcp_tools_new": 0,
            "complexity": {
                "promote_status_check": "O(1)",
                "tip_compare": "O(1)",
                "sync_reuse_3603": "O(d log n + n log n) capped under B",
                "full_repo_pack": "refused",
            },
        })
    }
}

pub fn attach_world_to_repo(payload: &mut Value, w4: &WorldToRepoSyncHonesty) {
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("world_to_repo".into(), w4.to_json());
        obj.insert("world_to_repo_applied".into(), json!(w4.applied));
        obj.insert("sandbox_branch".into(), json!(w4.sandbox_branch.clone()));
        obj.insert("pr_created".into(), json!(w4.pr_created));
        obj.insert("main_untouched".into(), json!(w4.main_untouched));
        obj.insert(
            "false_promote_to_main".into(),
            json!(w4.false_promote_to_main),
        );
        obj.insert(
            "post_merge_sync_applied".into(),
            json!(w4.post_merge_sync_applied),
        );
        obj.insert(
            "post_merge_sync_lag_evolves".into(),
            json!(w4.post_merge_sync_lag_evolves),
        );
        obj.insert(
            "post_merge_sync_reason".into(),
            json!(w4.post_merge_sync_reason.clone()),
        );
        obj.insert("lease_stub".into(), json!(w4.lease_stub.clone()));
    }
}

/// Stamp a single-agent lease onto an existing tip-matching WorldCommit
/// without changing `git_sha` / `H(S)` / working_set.
///
/// WORLD-3605: delegates to [`crate::agent_leases::stamp_real_lease_from_stub`]
/// so the record participates in the real admit/refuse matrix while preserving
/// W4 honesty string `agent:write:sandbox` for legacy sandbox stubs.
pub fn stamp_lease_stub(
    root: &Path,
    world_id: &str,
    agent_id: &str,
    scope: &str,
    target: &str,
) -> Result<LeaseRecord, String> {
    crate::agent_leases::stamp_real_lease_from_stub(root, world_id, agent_id, scope, target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn sample_locus(path: &str, body: &str) -> CommitLocus {
        CommitLocus {
            path: path.into(),
            continent: "symbotree-daemon".into(),
            stream_tokens: 12,
            body: body.into(),
            value: 12.0,
            h_node: "abc".into(),
        }
    }

    fn init_git_repo(dir: &Path) -> String {
        let _ = Command::new("git")
            .args(["init"])
            .current_dir(dir)
            .output()
            .expect("git init");
        let _ = Command::new("git")
            .args(["config", "user.email", "world3602@test"])
            .current_dir(dir)
            .output();
        let _ = Command::new("git")
            .args(["config", "user.name", "world3602"])
            .current_dir(dir)
            .output();
        fs::write(dir.join("README"), b"world-3602").unwrap();
        let _ = Command::new("git")
            .args(["add", "README"])
            .current_dir(dir)
            .output();
        let _ = Command::new("git")
            .args(["commit", "-m", "init"])
            .current_dir(dir)
            .output();
        git_tip_sha(dir).expect("tip")
    }

    #[test]
    fn round_trip_persist_load_bit_identical_h_s() {
        let dir = tempdir().unwrap();
        let tip = init_git_repo(dir.path());
        let horizon = vec![
            sample_locus("crates/a.rs", "module\nfunc a"),
            sample_locus("crates/b.rs", "module\nfunc b"),
        ];
        let h_s = merkle_working_set(&horizon);
        let ws = WorkingSet {
            horizon: horizon.clone(),
            hub_bank: horizon.clone(),
            continents: vec![CommitContinent {
                id: "symbotree-daemon".into(),
                path: "crates/symbotree-daemon".into(),
                file_count: 1,
                l0_summary: "continent=symbotree-daemon files=1".into(),
            }],
            retained_tokens: 24,
            candidate_stream_tokens: 24,
        };
        let written = persist_world_commit(
            dir.path(),
            "w3602-rt",
            &tip,
            &h_s,
            ws,
            None,
            Some(PlasticMirror {
                durable_content_hash: None,
                sync_mode: Some("inactive".into()),
                promote_ready: Some(false),
            }),
            vec![],
        )
        .expect("persist");
        assert!(written.written);
        assert!(commit_abs_path(dir.path(), "w3602-rt").is_file());

        let loaded = load_world_commit(dir.path(), "w3602-rt");
        assert_eq!(loaded.outcome, LoadOutcome::MatchTip);
        let c = loaded.commit.as_ref().expect("commit");
        assert_eq!(c.git_sha, tip);
        assert_eq!(c.h_s, h_s);
        assert_eq!(merkle_working_set(&c.working_set.horizon), h_s);
        let honesty = honesty_from_load(&loaded);
        assert!(honesty.loaded);
        assert!(honesty.rehydrated);
        assert_eq!(honesty.reason, "loaded_bit_identical");
        assert!(!honesty.maturity_fs_mutated);
    }

    #[test]
    fn wrong_git_sha_refuses_silent_use() {
        let dir = tempdir().unwrap();
        let tip = init_git_repo(dir.path());
        let horizon = vec![sample_locus("crates/a.rs", "module\nfunc a")];
        let h_s = merkle_working_set(&horizon);
        let ws = WorkingSet {
            horizon,
            ..Default::default()
        };
        persist_world_commit(
            dir.path(),
            "w3602-mm",
            "deadbeefdeadbeefdeadbeefdeadbeefdeadbeef",
            &h_s,
            ws,
            None,
            None,
            vec![],
        )
        .unwrap();
        let loaded = load_world_commit(dir.path(), "w3602-mm");
        match &loaded.outcome {
            LoadOutcome::GitShaMismatch { artifact, tip: t } => {
                assert_eq!(artifact, "deadbeefdeadbeefdeadbeefdeadbeefdeadbeef");
                assert_eq!(t, &tip);
            }
            other => panic!("expected mismatch, got {other:?}"),
        }
        let honesty = honesty_from_load(&loaded);
        assert!(!honesty.loaded);
        assert!(!honesty.rehydrated);
        assert_eq!(honesty.reason, "git_sha_mismatch");
    }

    #[test]
    fn corrupt_json_refuses_without_panic() {
        let dir = tempdir().unwrap();
        let _ = init_git_repo(dir.path());
        let path = commit_abs_path(dir.path(), "w3602-bad");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"{not json!!!").unwrap();
        let loaded = load_world_commit(dir.path(), "w3602-bad");
        match &loaded.outcome {
            LoadOutcome::Corrupt { reason } => assert!(reason.contains("parse_failed")),
            other => panic!("expected corrupt, got {other:?}"),
        }
        let honesty = honesty_from_load(&loaded);
        assert!(!honesty.loaded);
        assert!(honesty.reason.starts_with("corrupt:"));
    }

    #[test]
    fn missing_file_is_absent() {
        let dir = tempdir().unwrap();
        let tip = init_git_repo(dir.path());
        let loaded = load_world_commit(dir.path(), "no-such-world");
        assert_eq!(loaded.outcome, LoadOutcome::Absent);
        assert_eq!(loaded.tip_git_sha, tip);
        let honesty = honesty_from_load(&loaded);
        assert_eq!(honesty.reason, "absent");
    }

    #[test]
    fn pre4002_commit_without_engrams_head_still_loads() {
        let dir = tempdir().unwrap();
        let tip = init_git_repo(dir.path());
        let horizon = vec![sample_locus("crates/a.rs", "module\nfunc a")];
        let h_s = merkle_working_set(&horizon);
        let ws = WorkingSet {
            horizon,
            ..Default::default()
        };
        persist_world_commit(
            dir.path(),
            "w3602-pre4002",
            &tip,
            &h_s,
            ws,
            None,
            None,
            vec![],
        )
        .unwrap();
        let path = commit_abs_path(dir.path(), "w3602-pre4002");
        let mut doc: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        doc.as_object_mut().unwrap().remove("engrams_head");
        assert!(doc.get("engrams_head").is_none());
        fs::write(&path, serde_json::to_vec_pretty(&doc).unwrap()).unwrap();
        let loaded = load_world_commit(dir.path(), "w3602-pre4002");
        assert_eq!(loaded.outcome, LoadOutcome::MatchTip);
        let c = loaded.commit.as_ref().expect("commit");
        assert_eq!(c.schema, WORLD_COMMIT_SCHEMA);
        assert!(c.engrams_head.is_none());
        assert_eq!(c.git_sha, tip);
        let honesty = honesty_from_load(&loaded);
        assert!(!honesty.engrams_head_present);
    }

    #[test]
    fn h_s_tamper_detected_as_corrupt() {
        let dir = tempdir().unwrap();
        let tip = init_git_repo(dir.path());
        let horizon = vec![sample_locus("crates/a.rs", "module\nfunc a")];
        let h_s = merkle_working_set(&horizon);
        let ws = WorkingSet {
            horizon,
            ..Default::default()
        };
        persist_world_commit(
            dir.path(),
            "w3602-tamper",
            &tip,
            &h_s,
            ws,
            None,
            None,
            vec![],
        )
        .unwrap();
        let path = commit_abs_path(dir.path(), "w3602-tamper");
        let mut doc: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        doc["H(S)"] = json!("0".repeat(64));
        fs::write(&path, serde_json::to_vec_pretty(&doc).unwrap()).unwrap();
        let loaded = load_world_commit(dir.path(), "w3602-tamper");
        assert!(matches!(loaded.outcome, LoadOutcome::Corrupt { .. }));
    }

    #[test]
    fn every_commit_carries_git_sha_w2() {
        let dir = tempdir().unwrap();
        let tip = init_git_repo(dir.path());
        let horizon = vec![sample_locus("x.rs", "module")];
        let h_s = merkle_working_set(&horizon);
        persist_world_commit(
            dir.path(),
            "w2",
            &tip,
            &h_s,
            WorkingSet {
                horizon,
                ..Default::default()
            },
            None,
            None,
            vec![],
        )
        .unwrap();
        let c = load_world_commit(dir.path(), "w2").commit.unwrap();
        assert!(!c.git_sha.is_empty());
        assert_eq!(c.schema, WORLD_COMMIT_SCHEMA);
    }

    #[test]
    fn complexity_fields_document_bounds() {
        let h = WorldCommitHonesty::absent("abc");
        let j = h.to_json();
        assert_eq!(j["complexity"]["persist"], "O(|S|)");
        assert_eq!(j["complexity"]["load"], "O(|S|)");
        assert_eq!(j["complexity"]["git_sha_compare"], "O(1)");
        assert_eq!(j["ticket"], WORLD_COMMIT_TICKET);
    }

    #[test]
    fn maturity_pin_constant_matches_expected() {
        assert_eq!(
            MATURITY_SHA256_PIN,
            "5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2"
        );
    }

    #[test]
    fn world_sync_honesty_documents_w3_bounds() {
        let h = WorldSyncHonesty {
            applied: true,
            lag_evolves: 1,
            reason: "evolved_to_tip".into(),
            before_git_sha: Some("a".repeat(40)),
            after_git_sha: Some("b".repeat(40)),
            before_h_s: Some("c".repeat(64)),
            after_h_s: Some("d".repeat(64)),
            tip_git_sha: "b".repeat(40),
            never_reland: true,
            patch_over_b: Some(0.01),
            clamped: false,
            context_loss: false,
            ok: true,
            maturity_fs_mutated: false,
        };
        let j = h.to_json();
        assert_eq!(j["ticket"], WORLD_SYNC_TICKET);
        assert_eq!(j["world_sync_lag_evolves"], 1);
        assert_eq!(j["complexity"]["tip_compare"], "O(1)");
        assert_eq!(
            j["complexity"]["evolve"],
            "O(d log n + n log n) capped under B"
        );
        assert_eq!(j["mcp_tools_new"], 0);
        assert!(!j["maturity_fs_mutated"].as_bool().unwrap());
    }

    fn git_ok(dir: &Path, args: &[&str]) {
        let out = Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .expect("git");
        assert!(
            out.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
    }

    #[test]
    fn tip_lag_match_present_false_lag_kind_none() {
        let dir = tempdir().unwrap();
        let tip = init_git_repo(dir.path());
        // Point origin/main at HEAD so compare resolves equal (no agent workspace).
        git_ok(
            dir.path(),
            &["update-ref", "refs/remotes/origin/main", &tip],
        );
        let opts = TipLagOpts {
            agent_workspace: None,
            compare_ref: TIP_LAG_DEFAULT_COMPARE_REF.into(),
        };
        let lag = compute_tip_lag_with(dir.path(), &tip, &opts);
        assert!(!lag.present);
        assert_eq!(lag.lag_kind, TipLagKind::None);
        assert_eq!(lag.plane_tip_git_sha, tip);
        assert_eq!(lag.origin_main_tip_git_sha.as_deref(), Some(tip.as_str()));
        let j = lag.to_json();
        assert_eq!(j["ticket"], TIP_LAG_TICKET);
        assert_eq!(j["claim_bound"], TIP_LAG_CLAIM_BOUND);
        assert_eq!(j["sync_applied"], false);
        assert_eq!(j["mcp_tools_new"], 0);
        assert_eq!(j["complexity"]["tip_compare"], "O(1)");
        assert_eq!(j["complexity"]["full_repo_pack"], "refused");
    }

    #[test]
    fn tip_lag_mismatch_via_agent_workspace_present_true() {
        let plane = tempdir().unwrap();
        let workspace = tempdir().unwrap();
        let plane_tip = init_git_repo(plane.path());
        let _ = init_git_repo(workspace.path());
        // Distinct content so SHAs cannot collide under identical author/time.
        fs::write(workspace.path().join("README"), b"workspace-distinct").unwrap();
        git_ok(workspace.path(), &["add", "README"]);
        git_ok(workspace.path(), &["commit", "-m", "ws diverge"]);
        let ws_tip = git_tip_sha(workspace.path()).expect("ws tip");
        assert_ne!(plane_tip, ws_tip);
        let opts = TipLagOpts {
            agent_workspace: Some(workspace.path().to_path_buf()),
            compare_ref: TIP_LAG_DEFAULT_COMPARE_REF.into(),
        };
        let lag = compute_tip_lag_with(plane.path(), &plane_tip, &opts);
        assert!(lag.present);
        assert_eq!(lag.plane_tip_git_sha, plane_tip);
        assert_eq!(lag.workspace_tip_git_sha.as_deref(), Some(ws_tip.as_str()));
        assert_eq!(lag.compare_source, "workspace_head");
        // Distinct repos ⇒ name-only range may be unknown.
        assert!(matches!(
            lag.lag_kind,
            TipLagKind::Unknown | TipLagKind::Code | TipLagKind::DocsOnly
        ));
        assert!(!lag.to_json()["sync_applied"].as_bool().unwrap());
    }

    #[test]
    fn tip_lag_docs_only_when_name_only_diff_is_docs() {
        let dir = tempdir().unwrap();
        let tip0 = init_git_repo(dir.path());
        fs::create_dir_all(dir.path().join("docs")).unwrap();
        fs::write(dir.path().join("docs/note.md"), b"# lag docs").unwrap();
        git_ok(dir.path(), &["add", "docs/note.md"]);
        git_ok(dir.path(), &["commit", "-m", "docs only"]);
        let tip1 = git_tip_sha(dir.path()).expect("tip1");
        assert_ne!(tip0, tip1);
        let opts = TipLagOpts {
            agent_workspace: Some(dir.path().to_path_buf()),
            compare_ref: TIP_LAG_DEFAULT_COMPARE_REF.into(),
        };
        let lag = compute_tip_lag_with(dir.path(), &tip0, &opts);
        assert!(lag.present);
        assert_eq!(lag.workspace_tip_git_sha.as_deref(), Some(tip1.as_str()));
        assert_eq!(lag.lag_kind, TipLagKind::DocsOnly);
    }

    #[test]
    fn tip_lag_code_when_name_only_diff_has_non_docs() {
        let dir = tempdir().unwrap();
        let tip0 = init_git_repo(dir.path());
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::write(dir.path().join("src/lib.rs"), b"fn f() {}").unwrap();
        git_ok(dir.path(), &["add", "src/lib.rs"]);
        git_ok(dir.path(), &["commit", "-m", "code"]);
        let tip1 = git_tip_sha(dir.path()).expect("tip1");
        let opts = TipLagOpts {
            agent_workspace: Some(dir.path().to_path_buf()),
            compare_ref: TIP_LAG_DEFAULT_COMPARE_REF.into(),
        };
        let lag = compute_tip_lag_with(dir.path(), &tip0, &opts);
        assert!(lag.present);
        assert_eq!(lag.workspace_tip_git_sha.as_deref(), Some(tip1.as_str()));
        assert_eq!(lag.lag_kind, TipLagKind::Code);
    }

    #[test]
    fn tip_lag_origin_main_fallback_without_agent_workspace() {
        let dir = tempdir().unwrap();
        let tip0 = init_git_repo(dir.path());
        fs::write(dir.path().join("extra.txt"), b"x").unwrap();
        git_ok(dir.path(), &["add", "extra.txt"]);
        git_ok(dir.path(), &["commit", "-m", "second"]);
        let tip1 = git_tip_sha(dir.path()).expect("tip1");
        git_ok(
            dir.path(),
            &["update-ref", "refs/remotes/origin/main", &tip1],
        );
        git_ok(dir.path(), &["reset", "--hard", &tip0]);
        let head = git_tip_sha(dir.path()).expect("head");
        assert_eq!(head, tip0);
        let opts = TipLagOpts {
            agent_workspace: None,
            compare_ref: TIP_LAG_DEFAULT_COMPARE_REF.into(),
        };
        let lag = compute_tip_lag_with(dir.path(), &head, &opts);
        assert!(lag.present);
        assert_eq!(lag.origin_main_tip_git_sha.as_deref(), Some(tip1.as_str()));
        assert!(lag.compare_source.starts_with("git_ref:"));
        assert_eq!(lag.workspace_tip_git_sha, None);
    }

    #[test]
    fn attach_tip_lag_does_not_claim_sync_or_mutate_maturity_pin() {
        let dir = tempdir().unwrap();
        let tip = init_git_repo(dir.path());
        git_ok(
            dir.path(),
            &["update-ref", "refs/remotes/origin/main", &tip],
        );
        let mut payload = json!({"ok": true, "plasticity": {"sync_applied": false}});
        let opts = TipLagOpts {
            agent_workspace: None,
            compare_ref: TIP_LAG_DEFAULT_COMPARE_REF.into(),
        };
        let lag = compute_tip_lag_with(dir.path(), &tip, &opts);
        attach_tip_lag(&mut payload, &lag);
        assert_eq!(payload["tip_lag"]["present"], false);
        assert_eq!(payload["tip_lag"]["sync_applied"], false);
        assert_eq!(payload["plasticity"]["sync_applied"], false);
        assert_eq!(
            MATURITY_SHA256_PIN,
            "5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2"
        );
    }
}
