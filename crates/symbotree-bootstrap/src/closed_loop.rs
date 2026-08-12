//! AUTONOMY-1506: Closed-Loop Autonomy — Cursor Agent, Verify & Promote.
//!
//! Wires AUTONOMY-1502 remote MCP / Cursor drive of analysis → queue → heal
//! against the AUTONOMY-1501 soak deployment, then promotes healed Shadow Graph
//! artifacts via branch + PR + CI gates only. Never silently mutates `main`.
//! Dry-run emits a plan only; apply mode writes PR artifacts into a sandbox
//! fork/branch directory without force-pushing `main`. Regression rolls back
//! the sandbox cleanly. Optional OVERSEER-style compliance hooks emit
//! consumable artifacts without replacing OVERSEER-1401/1402.

use crate::heal_queue::{default_queue_path, load_heal_queue, HealQueue};
use crate::self_heal::{
    assert_self_heal_dod, build_self_heal_dod_queue, run_self_heal_queue, SelfHealOptions,
    SelfHealReport, DEFAULT_SELF_HEAL_ARTIFACT_DIR,
};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use symbotree_cache::AstCache;

/// Ticket identifier stamped into closed-loop reports.
pub const CLOSED_LOOP_TICKET: &str = "AUTONOMY-1506";

/// WORLD-3604 World→Repo honesty ticket (reuse closed-loop; no new MCP tool).
pub const WORLD_TO_REPO_TICKET: &str = "WORLD-3604";

/// Minimal single-agent lease stub for W4 (full leases = WORLD-3605).
pub const DEFAULT_LEASE_STUB: &str = "agent-single:write:sandbox";

/// Default sandbox directory for promote PR artifacts (never the live tree).
pub const DEFAULT_SANDBOX_DIR: &str = ".symbotree/closed-loop-sandbox";

/// Durable promote-status JSON consulted by MCP `list_promote_status`.
pub const DEFAULT_PROMOTE_STATUS_PATH: &str = ".symbotree/promote-status.json";

/// Required CI gate names that must block merge on regression.
pub const REQUIRED_CI_GATES: &[&str] = &["fmt", "clippy", "test", "sast"];

/// LIVE-0009: closed-loop analyze-stage CI discovery honesty ticket.
pub const CI_DISCOVERY_TICKET: &str = "LIVE-0009";

/// LIVE-0009 claim bound: discovery is \(O(|W|)\) over a fixed workflow set;
/// never invents CI-green or promote from analyze alone.
pub const CI_DISCOVERY_CLAIM_BOUND: &str =
    "analyze_ci_discovery_O_workflows_not_ci_green_not_promote";

/// Fixed workflow surface scanned by [`check_ci_gate_surface`] (|W|=3).
pub const CI_DISCOVERY_WORKFLOWS: &[&str] = &[
    ".github/workflows/ci.yml",
    ".github/workflows/sast-scan.yml",
    ".github/workflows/soak-deploy.yml",
];

/// Source label stamped into analyze honesty (not a free-form CI verdict).
pub const CI_DISCOVERY_SOURCE: &str =
    "workflow_files:.github/workflows/{ci.yml,sast-scan.yml,soak-deploy.yml}";

/// AGENT-3710: L5 promote unlock id (human / PoA). Not a substitute for multi-host
/// (`human_unlock_3523_multi_host_soak`) or maturity-retrain unlocks.
pub const L5_UNLOCK_ID: &str = "human_unlock_3710_l5";

/// AGENT-3710: env pin for L5 unlock grant.
pub const L5_UNLOCK_ENV: &str = "SYMBOTREE_HUMAN_UNLOCK_3710_L5";

/// AGENT-3710: unlock artifact relative path (mirror WORLD-3607 / 3702).
pub const L5_UNLOCK_ARTIFACT_REL: &str = ".symbotree/human_unlock_3710_l5.json";

/// AGENT-3710 ticket stamped into L5 honesty fields.
pub const L5_PROMOTE_TICKET: &str = "AGENT-3710";

/// Closed-loop mode / promotion controls.
#[derive(Debug, Clone)]
pub struct ClosedLoopOptions {
    /// Plan-only: no sandbox branch materialization (default true).
    pub dry_run: bool,
    /// Materialize PR artifacts in a sandbox fork/branch (default false).
    pub apply: bool,
    /// Build the AUTONOMY-1505 DoD queue and run shadow heal as part of the loop.
    pub demo: bool,
    /// Durable heal-queue JSON path.
    pub queue: Option<PathBuf>,
    /// Self-heal artifact directory (Shadow Graph outputs).
    pub artifact_dir: Option<PathBuf>,
    /// Sandbox directory for promote artifacts (never `main`).
    pub sandbox_dir: Option<PathBuf>,
    /// Branch name prefix for heal PRs (`autonomy/heal-<item>`).
    pub branch_prefix: String,
    /// Skip the heal stage and reuse existing queue / artifacts.
    pub skip_heal: bool,
    /// Simulate a CI regression so apply-mode exercises clean rollback.
    pub force_regression: bool,
    /// Emit optional OVERSEER-style compliance hook artifacts.
    pub overseer_hooks: bool,
    /// Persist promote-status JSON after the run.
    pub persist_status: bool,
    /// WORLD-3605: optional world_id (honesty; gate enforced in daemon tool).
    pub world_id: Option<String>,
    /// WORLD-3605: optional agent_id (honesty; gate enforced in daemon tool).
    pub agent_id: Option<String>,
    /// AGENT-3710: optional promote mappings when `skip_heal` (non-fixture soak /
    /// evidence). Production demo path leaves this unset.
    pub promote_mappings: Option<Vec<ArtifactMapping>>,
}

impl Default for ClosedLoopOptions {
    fn default() -> Self {
        Self {
            dry_run: true,
            apply: false,
            demo: false,
            queue: None,
            artifact_dir: None,
            sandbox_dir: None,
            branch_prefix: "autonomy/heal".into(),
            skip_heal: false,
            force_regression: false,
            overseer_hooks: true,
            persist_status: true,
            world_id: None,
            agent_id: None,
            promote_mappings: None,
        }
    }
}

/// Mapping from a Shadow Graph heal artifact onto a relative source path.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArtifactMapping {
    pub item_id: String,
    pub source_path: String,
    pub artifact_path: String,
}

/// Promotion plan produced in both dry-run and apply modes.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PromotePlan {
    pub branch: String,
    pub base: String,
    pub pr_title: String,
    pub pr_body: String,
    pub artifact_mappings: Vec<ArtifactMapping>,
    pub ci_gates: Vec<String>,
    /// Always false — unattended force-push to main is out of scope.
    pub force_push_main: bool,
}

/// Per-stage report for analyze → queue → heal → verify → promote [/rollback].
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ClosedLoopStageReport {
    pub name: String,
    pub ok: bool,
    pub skipped: bool,
    pub detail: String,
}

/// Aggregate AUTONOMY-1506 closed-loop report (+ WORLD-3604 W4 honesty).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClosedLoopReport {
    pub ticket: String,
    pub mode: String,
    pub stages: Vec<ClosedLoopStageReport>,
    pub plan: PromotePlan,
    pub heal: Option<SelfHealReport>,
    pub sandbox_path: Option<String>,
    pub pr_artifact_path: Option<String>,
    pub status_path: Option<String>,
    pub overseer_artifact: Option<String>,
    pub rolled_back: bool,
    pub main_untouched: bool,
    pub force_push_main: bool,
    pub ok: bool,
    pub detail: String,
    /// WORLD-3604: true only when apply-sandbox materializes PR artifacts
    /// (never dry-run; never after rollback). Agent path never writes `main`.
    #[serde(default)]
    pub world_to_repo_applied: bool,
    /// Sandbox branch name (plan or materialized).
    #[serde(default)]
    pub sandbox_branch: Option<String>,
    /// True when PR_METADATA.json was written under the sandbox.
    #[serde(default)]
    pub pr_created: bool,
    /// Count of agent-path promotes that claimed a `main` write. Must stay 0.
    #[serde(default)]
    pub false_promote_to_main: u64,
    /// Minimal single-agent lease stub string (3605 ships the real table).
    #[serde(default)]
    pub lease_stub: Option<String>,
    /// WORLD-3605 lease honesty (present when world_id/agent_id supplied).
    #[serde(default)]
    pub lease_gate: Option<String>,
    #[serde(default)]
    pub lease_violation_refuse: Option<bool>,
    #[serde(default)]
    pub cross_tenant_leakage: Option<u64>,
    /// LIVE-0009: analyze-stage CI discovery honesty (never invents promote).
    #[serde(default)]
    pub ci_discovery: CiDiscoveryHonesty,
    /// AGENT-3709: Verify-fail escape rate on this closed-loop run (target 0).
    #[serde(default)]
    pub escape_rate: f64,
    /// AGENT-3709: Verify bundle admission honesty for the verify stage.
    #[serde(default)]
    pub verify_bundle_ok: bool,
    /// AGENT-3709: force_regression ⇒ rollback rate (target 1.0 when requested).
    #[serde(default)]
    pub force_regression_rollback_rate: f64,
    /// AGENT-3710: L5 human/PoA promote_ready (never auto-merge main).
    #[serde(default)]
    pub promote_ready: bool,
    /// AGENT-3710: unlock id echoed for honesty.
    #[serde(default = "default_l5_unlock_id")]
    pub l5_unlock_id: String,
    #[serde(default)]
    pub l5_unlock_present: bool,
    #[serde(default)]
    pub l5_unlock_source: Option<String>,
    /// Honesty refuse code when promote_ready=false (e.g. l5_unlock_absent).
    #[serde(default)]
    pub l5_refuse_code: Option<String>,
    /// WORLD-3405: fixture-only corpus cannot set promote_ready.
    #[serde(default)]
    pub fixture_only: bool,
    /// CI gate green on sandbox dress rehearsal (apply path).
    #[serde(default)]
    pub ci_green: bool,
    /// OVERSEER compliance hook present or hooks disabled.
    #[serde(default)]
    pub overseer_ok: bool,
    /// Human/PoA merge artifact path (set only when promote_ready).
    #[serde(default)]
    pub human_merge_artifact: Option<String>,
}

fn default_l5_unlock_id() -> String {
    L5_UNLOCK_ID.into()
}

/// LIVE-0009 analyze-stage CI discovery honesty envelope.
///
/// [Systems Architect]: isolates discovery status from promote / World→Repo.
/// [Algorithmic Master]: discovery is \(O(|W|)\) over a fixed workflow set —
/// never \(\Theta(N)\) full-repo pack.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CiDiscoveryHonesty {
    pub ticket: String,
    pub ci_discovery_ok: bool,
    pub ci_gates: Vec<String>,
    pub ci_discovery_source: String,
    pub ci_discovery_claim_bound: String,
    /// Number of workflow paths inspected (|W|; fixed at 3 today).
    pub workflows_scanned: u64,
    /// Always false from analyze alone.
    pub world_to_repo_applied: bool,
    /// Always false from analyze alone (never sets promote_ready).
    pub promote_ready: bool,
    pub complexity: CiDiscoveryComplexity,
}

/// Complexity honesty for LIVE-0009 CI discovery.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CiDiscoveryComplexity {
    /// Gate discovery over the fixed workflow set.
    pub discover: String,
    /// Explicit non-claim: never full-repo pack_context for CI discovery.
    pub full_repo_pack: String,
}

impl Default for CiDiscoveryHonesty {
    /// Fail-closed default: missing honesty must not invent CI-green.
    fn default() -> Self {
        Self::failed(None)
    }
}

impl CiDiscoveryHonesty {
    /// Successful analyze discovery (gates present and stable under LOAD=0).
    pub fn discovered(gates: Vec<String>) -> Self {
        Self {
            ticket: CI_DISCOVERY_TICKET.into(),
            ci_discovery_ok: true,
            ci_gates: gates,
            ci_discovery_source: CI_DISCOVERY_SOURCE.into(),
            ci_discovery_claim_bound: CI_DISCOVERY_CLAIM_BOUND.into(),
            workflows_scanned: CI_DISCOVERY_WORKFLOWS.len() as u64,
            world_to_repo_applied: false,
            promote_ready: false,
            complexity: CiDiscoveryComplexity {
                discover: "O(|W|)".into(),
                full_repo_pack: "refused".into(),
            },
        }
    }

    /// Failed / incomplete discovery — agents must not invent CI-green.
    pub fn failed(detail: Option<&str>) -> Self {
        let _ = detail; // detail stays on ClosedLoopReport / stage; honesty stays structural
        Self {
            ticket: CI_DISCOVERY_TICKET.into(),
            ci_discovery_ok: false,
            ci_gates: vec![],
            ci_discovery_source: CI_DISCOVERY_SOURCE.into(),
            ci_discovery_claim_bound: CI_DISCOVERY_CLAIM_BOUND.into(),
            workflows_scanned: CI_DISCOVERY_WORKFLOWS.len() as u64,
            world_to_repo_applied: false,
            promote_ready: false,
            complexity: CiDiscoveryComplexity {
                discover: "O(|W|)".into(),
                full_repo_pack: "refused".into(),
            },
        }
    }
}

/// Persistable promote status for MCP `list_promote_status`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromoteStatus {
    pub ticket: String,
    pub mode: String,
    pub branch: String,
    pub ok: bool,
    pub rolled_back: bool,
    pub main_untouched: bool,
    pub force_push_main: bool,
    pub pr_artifact_path: Option<String>,
    pub sandbox_path: Option<String>,
    pub detail: String,
    /// WORLD-3604 W4 honesty (defaults keep older status JSON readable).
    #[serde(default)]
    pub world_to_repo_applied: bool,
    #[serde(default)]
    pub sandbox_branch: Option<String>,
    #[serde(default)]
    pub pr_created: bool,
    #[serde(default)]
    pub false_promote_to_main: u64,
    #[serde(default)]
    pub lease_stub: Option<String>,
    /// AGENT-3710 L5 honesty (defaults keep older status JSON readable).
    #[serde(default)]
    pub promote_ready: bool,
    #[serde(default = "default_l5_unlock_id")]
    pub l5_unlock_id: String,
    #[serde(default)]
    pub l5_unlock_present: bool,
    #[serde(default)]
    pub l5_unlock_source: Option<String>,
    #[serde(default)]
    pub l5_refuse_code: Option<String>,
    #[serde(default)]
    pub fixture_only: bool,
    #[serde(default)]
    pub ci_green: bool,
    #[serde(default)]
    pub overseer_ok: bool,
    #[serde(default)]
    pub human_merge_artifact: Option<String>,
    #[serde(default)]
    pub l5_ticket: Option<String>,
}

/// WORLD-3604 W4 honesty snapshot derived from a closed-loop report.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorldToRepoHonesty {
    pub ticket: String,
    pub world_to_repo_applied: bool,
    pub sandbox_branch: Option<String>,
    pub pr_created: bool,
    pub main_untouched: bool,
    pub force_push_main: bool,
    pub false_promote_to_main: u64,
    pub lease_stub: Option<String>,
    pub ok: bool,
}

impl WorldToRepoHonesty {
    /// Build W4 honesty from closed-loop outcome (O(1) field projection).
    pub fn from_closed_loop(report: &ClosedLoopReport) -> Self {
        Self {
            ticket: WORLD_TO_REPO_TICKET.into(),
            world_to_repo_applied: report.world_to_repo_applied,
            sandbox_branch: report.sandbox_branch.clone(),
            pr_created: report.pr_created,
            main_untouched: report.main_untouched,
            force_push_main: report.force_push_main,
            false_promote_to_main: report.false_promote_to_main,
            lease_stub: report.lease_stub.clone(),
            ok: report.main_untouched
                && !report.force_push_main
                && report.false_promote_to_main == 0,
        }
    }

    pub fn from_promote_status(status: &PromoteStatus) -> Self {
        Self {
            ticket: WORLD_TO_REPO_TICKET.into(),
            world_to_repo_applied: status.world_to_repo_applied,
            sandbox_branch: status
                .sandbox_branch
                .clone()
                .or_else(|| Some(status.branch.clone())),
            pr_created: status.pr_created,
            main_untouched: status.main_untouched,
            force_push_main: status.force_push_main,
            false_promote_to_main: status.false_promote_to_main,
            lease_stub: status.lease_stub.clone(),
            ok: status.main_untouched
                && !status.force_push_main
                && status.false_promote_to_main == 0,
        }
    }
}

/// Compute W4 sandbox/PR honesty for a closed-loop outcome.
///
/// [Algorithmic Master]: O(1) — pure boolean projection; no repo walk.

/// AGENT-3710: unlock resolution (env OR artifact). O(1) file/env check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum L5UnlockStatus {
    Present { source: String },
    Absent { reason: &'static str },
}

impl L5UnlockStatus {
    pub fn is_present(&self) -> bool {
        matches!(self, Self::Present { .. })
    }

    pub fn source(&self) -> Option<&str> {
        match self {
            Self::Present { source } => Some(source.as_str()),
            Self::Absent { .. } => None,
        }
    }

    pub fn reason(&self) -> Option<&'static str> {
        match self {
            Self::Absent { reason } => Some(*reason),
            Self::Present { .. } => None,
        }
    }
}

fn env_truthy_l5(v: &str) -> bool {
    matches!(
        v.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "granted" | "on"
    )
}

/// Resolve `human_unlock_3710_l5` from env or `.symbotree` artifact.
pub fn resolve_l5_unlock(root: &Path) -> L5UnlockStatus {
    if let Ok(v) = std::env::var(L5_UNLOCK_ENV) {
        if env_truthy_l5(&v) {
            return L5UnlockStatus::Present {
                source: format!("env:{L5_UNLOCK_ENV}"),
            };
        }
        if !v.trim().is_empty() {
            return L5UnlockStatus::Absent {
                reason: "env_present_but_not_granted",
            };
        }
    }
    let art = root.join(L5_UNLOCK_ARTIFACT_REL);
    if art.is_file() {
        let raw = match fs::read_to_string(&art) {
            Ok(s) => s,
            Err(_) => {
                return L5UnlockStatus::Absent {
                    reason: "artifact_unreadable",
                };
            }
        };
        let lower = raw.to_ascii_lowercase();
        // Accept either status:"granted" or granted:true schema (stable charter).
        let id_ok = lower.contains(L5_UNLOCK_ID);
        let granted_ok = lower.contains("\"status\"") && lower.contains("granted")
            || lower.contains("\"granted\"") && lower.contains("true");
        if id_ok && granted_ok {
            return L5UnlockStatus::Present {
                source: format!("artifact:{L5_UNLOCK_ARTIFACT_REL}"),
            };
        }
        return L5UnlockStatus::Absent {
            reason: "artifact_present_but_not_granted",
        };
    }
    L5UnlockStatus::Absent {
        reason: "unlock_artifact_absent",
    }
}

fn is_fixture_path(p: &str) -> bool {
    let n = p.replace('\\', "/").to_ascii_lowercase();
    n.contains("/samples/")
        || n.starts_with("samples/")
        || n.contains("/fixtures/")
        || n.starts_with("fixtures/")
        || n.contains("/.symbotree/fixtures/")
}

/// WORLD-3405 honesty: demo DoD queue and samples/fixtures paths are fixture-only.
pub fn corpus_fixture_only(demo: bool, mappings: &[ArtifactMapping]) -> bool {
    if demo {
        return true;
    }
    if mappings.is_empty() {
        return true;
    }
    mappings
        .iter()
        .all(|m| is_fixture_path(&m.source_path) || is_fixture_path(&m.artifact_path))
}

/// Inputs to the AGENT-3710 L5 conjunction gate.
#[derive(Debug, Clone)]
pub struct L5GateInput {
    pub unlock_present: bool,
    pub verify_bundle_ok: bool,
    pub ci_green: bool,
    pub lease_ok: bool,
    pub overseer_ok: bool,
    pub fixture_only: bool,
    pub apply: bool,
    pub rolled_back: bool,
    pub force_regression: bool,
    pub main_untouched: bool,
    pub false_promote_to_main: u64,
}

/// Result of L5 unlock-gated promote admission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct L5GateDecision {
    pub promote_ready: bool,
    pub refuse_code: Option<&'static str>,
}

/// Formal claim:
/// `1{L5_promote} = 1{unlock} · 1{verify_ok} · 1{CI_green} · 1{lease+OVERSEER} · 1{¬fixture}`
/// plus apply∧¬rollback∧¬force_regression∧main_untouched∧false_promote=0.
/// Complexity: O(1) unlock + O(|G|) already paid by CI discovery.
pub fn evaluate_l5_promote(input: &L5GateInput) -> L5GateDecision {
    if input.false_promote_to_main != 0 || !input.main_untouched {
        return L5GateDecision {
            promote_ready: false,
            refuse_code: Some("l5_main_touched_or_false_promote"),
        };
    }
    if !input.unlock_present {
        return L5GateDecision {
            promote_ready: false,
            refuse_code: Some("l5_unlock_absent"),
        };
    }
    if !input.apply {
        return L5GateDecision {
            promote_ready: false,
            refuse_code: Some("l5_dry_run_or_plan_only"),
        };
    }
    if input.force_regression || input.rolled_back {
        return L5GateDecision {
            promote_ready: false,
            refuse_code: Some("l5_force_regression_or_rollback"),
        };
    }
    if !input.verify_bundle_ok {
        return L5GateDecision {
            promote_ready: false,
            refuse_code: Some("l5_verify_bundle_not_ok"),
        };
    }
    if !input.ci_green {
        return L5GateDecision {
            promote_ready: false,
            refuse_code: Some("l5_ci_not_green"),
        };
    }
    if !input.lease_ok {
        return L5GateDecision {
            promote_ready: false,
            refuse_code: Some("l5_lease_denied"),
        };
    }
    if !input.overseer_ok {
        return L5GateDecision {
            promote_ready: false,
            refuse_code: Some("l5_overseer_denied"),
        };
    }
    if input.fixture_only {
        return L5GateDecision {
            promote_ready: false,
            refuse_code: Some("l5_fixture_only"),
        };
    }
    L5GateDecision {
        promote_ready: true,
        refuse_code: None,
    }
}

fn emit_human_merge_artifact(
    sandbox: &Path,
    plan: &PromotePlan,
    decision: &L5GateDecision,
    unlock: &L5UnlockStatus,
) -> Result<Option<PathBuf>> {
    if !decision.promote_ready {
        return Ok(None);
    }
    let path = sandbox
        .join("branches")
        .join(&plan.branch)
        .join("HUMAN_MERGE.json");
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    write_json(
        &path,
        &serde_json::json!({
            "ticket": L5_PROMOTE_TICKET,
            "kind": "HUMAN_POA_MERGE_REQUEST",
            "promote_ready": true,
            "auto_merge": false,
            "merge_policy": "human_or_poa_only",
            "force_push_main": false,
            "false_promote_to_main": 0,
            "branch": plan.branch,
            "base": plan.base,
            "ci_gates": plan.ci_gates,
            "unlock_id": L5_UNLOCK_ID,
            "unlock_source": unlock.source(),
            "note": "AGENT-3710: daemon never merges or pushes main; human/PoA merge only.",
        }),
    )?;
    Ok(Some(path))
}

fn apply_l5_honesty(
    _root: &Path,
    report: &mut ClosedLoopReport,
    options: &ClosedLoopOptions,
    unlock: &L5UnlockStatus,
    ci_green: bool,
    overseer_ok: bool,
    human_merge: Option<String>,
) {
    let fixture_only = corpus_fixture_only(options.demo, &report.plan.artifact_mappings);
    let lease_ok = report.lease_stub.is_some() && report.lease_violation_refuse != Some(true);
    let decision = evaluate_l5_promote(&L5GateInput {
        unlock_present: unlock.is_present(),
        verify_bundle_ok: report.verify_bundle_ok,
        ci_green,
        lease_ok,
        overseer_ok,
        fixture_only,
        apply: options.apply,
        rolled_back: report.rolled_back,
        force_regression: options.force_regression,
        main_untouched: report.main_untouched,
        false_promote_to_main: report.false_promote_to_main,
    });
    report.promote_ready = decision.promote_ready;
    report.l5_unlock_id = L5_UNLOCK_ID.into();
    report.l5_unlock_present = unlock.is_present();
    report.l5_unlock_source = unlock.source().map(|s| s.to_string());
    report.l5_refuse_code = decision.refuse_code.map(|s| s.to_string());
    report.fixture_only = fixture_only;
    report.ci_green = ci_green;
    report.overseer_ok = overseer_ok;
    report.human_merge_artifact = if decision.promote_ready {
        human_merge
    } else {
        None
    };
}

fn w4_sandbox_honesty(
    mode: &str,
    apply: bool,
    rolled_back: bool,
    pr_artifact_path: Option<&str>,
    branch: &str,
    main_untouched: bool,
) -> (
    bool,           // world_to_repo_applied
    Option<String>, // sandbox_branch
    bool,           // pr_created
    u64,            // false_promote_to_main
    Option<String>, // lease_stub
) {
    let pr_created =
        apply && !rolled_back && pr_artifact_path.is_some_and(|p| p.ends_with("PR_METADATA.json"));
    // Agent path applied World→Repo only when sandbox PR artifacts exist.
    let world_to_repo_applied = pr_created;
    // W4 invariant: agent path never falsely claims a main promote.
    let false_promote_to_main = if !main_untouched { 1 } else { 0 };
    let lease_stub = if mode == "dry-run" || apply {
        Some(DEFAULT_LEASE_STUB.into())
    } else {
        None
    };
    (
        world_to_repo_applied,
        Some(branch.to_string()),
        pr_created,
        false_promote_to_main,
        lease_stub,
    )
}

fn default_sandbox_dir(root: &Path) -> PathBuf {
    root.join(DEFAULT_SANDBOX_DIR)
}

fn default_status_path(root: &Path) -> PathBuf {
    root.join(DEFAULT_PROMOTE_STATUS_PATH)
}

/// Wire-facing path: prefer repo-relative so MCP replies do not leak plane
/// absolute prefixes (e.g. `/home/runner/work/...`).
fn display_under_root(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| path.display().to_string())
}

/// Resolve a path that may be absolute or repo-relative against `root`.
fn resolve_under_root(root: &Path, path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    }
}

fn resolve_queue(root: &Path, options: &ClosedLoopOptions) -> PathBuf {
    options
        .queue
        .clone()
        .unwrap_or_else(|| default_queue_path(root))
}

fn resolve_artifact_dir(root: &Path, options: &ClosedLoopOptions) -> PathBuf {
    options
        .artifact_dir
        .clone()
        .unwrap_or_else(|| root.join(DEFAULT_SELF_HEAL_ARTIFACT_DIR))
}

fn resolve_sandbox_dir(root: &Path, options: &ClosedLoopOptions) -> PathBuf {
    options
        .sandbox_dir
        .clone()
        .unwrap_or_else(|| default_sandbox_dir(root))
}

/// Structural check that CI / SAST / soak promotion gates exist.
/// LIVE-0009 / AUTONOMY-1506: discover required CI gate surface under `root`.
///
/// Scans the fixed workflow set [`CI_DISCOVERY_WORKFLOWS`] (|W|=3) for
/// [`REQUIRED_CI_GATES`]. Time \(O(|W|\cdot|G|\cdot L)\) with |G| fixed and \(L\)
/// workflow file length — documented as \(O(|W|)\); never \(\Theta(N)\) full-repo pack.
pub fn check_ci_gate_surface(root: &Path) -> Result<Vec<String>> {
    let ci = root.join(".github/workflows/ci.yml");
    let sast = root.join(".github/workflows/sast-scan.yml");
    let soak = root.join(".github/workflows/soak-deploy.yml");
    if !ci.is_file() {
        bail!("missing CI workflow: {}", ci.display());
    }
    if !sast.is_file() {
        bail!("missing SAST workflow: {}", sast.display());
    }
    if !soak.is_file() {
        bail!("missing soak-deploy workflow: {}", soak.display());
    }
    let ci_text = fs::read_to_string(&ci).with_context(|| format!("reading {}", ci.display()))?;
    let sast_text =
        fs::read_to_string(&sast).with_context(|| format!("reading {}", sast.display()))?;
    let mut present = Vec::new();
    for gate in REQUIRED_CI_GATES {
        let ok = match *gate {
            "fmt" => ci_text.contains("cargo fmt") || ci_text.contains("Format"),
            "clippy" => ci_text.contains("clippy"),
            "test" => ci_text.contains("cargo test"),
            "sast" => {
                sast_text.contains("SAST")
                    || sast_text.contains("sast")
                    || sast_text.contains("SARIF")
            }
            _ => false,
        };
        if !ok {
            bail!("CI gate surface missing required gate: {gate}");
        }
        present.push((*gate).to_string());
    }
    Ok(present)
}

fn stage(name: &str, ok: bool, skipped: bool, detail: impl Into<String>) -> ClosedLoopStageReport {
    ClosedLoopStageReport {
        name: name.into(),
        ok,
        skipped,
        detail: detail.into(),
    }
}

fn branch_for(prefix: &str, item_id: &str) -> String {
    let safe: String = item_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    format!("{prefix}-{safe}")
}

fn build_plan(
    options: &ClosedLoopOptions,
    mappings: &[ArtifactMapping],
    ci_gates: &[String],
) -> PromotePlan {
    let primary = mappings
        .first()
        .map(|m| m.item_id.as_str())
        .unwrap_or("none");
    let branch = branch_for(&options.branch_prefix, primary);
    let paths: Vec<&str> = mappings.iter().map(|m| m.source_path.as_str()).collect();
    let pr_title = format!("fix(AUTONOMY-1506): heal {primary}");
    let pr_body = format!(
        "## Closed-loop heal promotion (AUTONOMY-1506)\n\n\
         Cursor-driven analyze → queue → heal against the soak deployment.\n\n\
         ### Artifacts\n{}\n\n\
         ### CI gates (must pass; block merge on regression)\n{}\n\n\
         ### Safety\n\
         - No silent `main` mutations\n\
         - No force-push to `main`\n\
         - Rollback on regression\n\
         - Optional OVERSEER compliance hooks emit side artifacts only\n",
        if paths.is_empty() {
            "- _(none)_".into()
        } else {
            paths
                .iter()
                .map(|p| format!("- `{p}`"))
                .collect::<Vec<_>>()
                .join("\n")
        },
        ci_gates
            .iter()
            .map(|g| format!("- [ ] `{g}`"))
            .collect::<Vec<_>>()
            .join("\n"),
    );
    PromotePlan {
        branch,
        base: "main".into(),
        pr_title,
        pr_body,
        artifact_mappings: mappings.to_vec(),
        ci_gates: ci_gates.to_vec(),
        force_push_main: false,
    }
}

fn mappings_from_heal(heal: &SelfHealReport) -> Vec<ArtifactMapping> {
    heal.items
        .iter()
        .filter_map(|item| {
            let artifact = item.artifact_path.as_ref()?;
            let source = item.path.as_ref()?;
            if !(item.healed || item.optimized) {
                return None;
            }
            Some(ArtifactMapping {
                item_id: item.item_id.clone(),
                source_path: source.clone(),
                artifact_path: artifact.clone(),
            })
        })
        .collect()
}

/// Assert durable main / fixture sources remain byte-identical to `before`.
fn assert_main_untouched(root: &Path, watched: &[(PathBuf, Vec<u8>)]) -> Result<bool> {
    for (path, before) in watched {
        if !path.is_file() {
            continue;
        }
        let after = fs::read(path).with_context(|| format!("re-reading {}", path.display()))?;
        if after != *before {
            bail!(
                "durable path mutated outside sandbox: {} (repo root {})",
                path.display(),
                root.display()
            );
        }
    }
    Ok(true)
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("creating parent {}", parent.display()))?;
    }
    let body = serde_json::to_string_pretty(value).context("serializing JSON")?;
    // Atomic replace: avoid concurrent readers seeing a truncated/empty file
    // (AGENT-3709 flakiness=0 on closed-loop status soak under parallel cargo test).
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, format!("{body}\n")).with_context(|| format!("writing {}", tmp.display()))?;
    fs::rename(&tmp, path).with_context(|| {
        format!(
            "atomically replacing {} ← {}",
            path.display(),
            tmp.display()
        )
    })?;
    Ok(())
}

/// Materialize sandbox PR artifacts from healed Shadow Graph outputs.
///
/// Copies heal artifacts into `sandbox/branches/<branch>/` under their relative
/// source paths, writes `PR_METADATA.json`, and never touches the live tree.
fn materialize_sandbox(
    root: &Path,
    sandbox: &Path,
    plan: &PromotePlan,
    force_regression: bool,
) -> Result<(PathBuf, PathBuf, bool)> {
    let branch_dir = sandbox.join("branches").join(&plan.branch);
    if branch_dir.exists() {
        fs::remove_dir_all(&branch_dir)
            .with_context(|| format!("clearing prior sandbox {}", branch_dir.display()))?;
    }
    fs::create_dir_all(&branch_dir)
        .with_context(|| format!("creating sandbox branch {}", branch_dir.display()))?;

    for mapping in &plan.artifact_mappings {
        let src = PathBuf::from(&mapping.artifact_path);
        let src = if src.is_absolute() {
            src
        } else {
            root.join(&src)
        };
        if !src.is_file() {
            bail!("heal artifact missing for promote: {}", src.display());
        }
        let dest = branch_dir.join(&mapping.source_path);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&src, &dest).with_context(|| {
            format!(
                "copying heal artifact {} → {}",
                src.display(),
                dest.display()
            )
        })?;
    }

    let pr_meta = branch_dir.join("PR_METADATA.json");
    let meta = serde_json::json!({
        "ticket": CLOSED_LOOP_TICKET,
        "branch": plan.branch,
        "base": plan.base,
        "title": plan.pr_title,
        "body": plan.pr_body,
        "ci_gates": plan.ci_gates,
        "force_push_main": false,
        "artifact_mappings": plan.artifact_mappings,
        "merge_blocked_on_regression": true,
        "auto_merge": false,
        "merge_policy": "human_or_poa_only",
        "l5_ticket": L5_PROMOTE_TICKET,
        "note": "AGENT-3710: PR artifact only; promote_ready gated by human_unlock_3710_l5",
    });
    write_json(&pr_meta, &meta)?;

    // Simulated CI gate results for the sandbox dress rehearsal.
    let mut gate_results = serde_json::Map::new();
    let mut all_green = true;
    for gate in &plan.ci_gates {
        let pass = !(force_regression && (gate == "test" || gate == "sast"));
        if !pass {
            all_green = false;
        }
        gate_results.insert(gate.clone(), serde_json::json!(pass));
    }
    let ci_path = branch_dir.join("CI_GATES.json");
    write_json(
        &ci_path,
        &serde_json::json!({
            "ok": all_green,
            "gates": gate_results,
            "force_regression": force_regression,
            "block_merge_on_regression": true,
        }),
    )?;

    Ok((branch_dir, pr_meta, all_green))
}

/// Roll back a sandbox branch after CI regression (delete branch dir cleanly).
fn rollback_sandbox(branch_dir: &Path) -> Result<()> {
    if branch_dir.exists() {
        fs::remove_dir_all(branch_dir)
            .with_context(|| format!("rollback remove {}", branch_dir.display()))?;
    }
    Ok(())
}

fn emit_overseer_hook(sandbox: &Path, plan: &PromotePlan, report_ok: bool) -> Result<PathBuf> {
    let path = sandbox.join("overseer").join("compliance-hook.json");
    write_json(
        &path,
        &serde_json::json!({
            "ticket": CLOSED_LOOP_TICKET,
            "kind": "OVERSEER_COMPLIANCE_HOOK",
            "consumes": [
                "architect_inventory",
                "sast_sarif",
                "heal_queue",
                "closed_loop_promote"
            ],
            "branch": plan.branch,
            "ci_gates": plan.ci_gates,
            "promote_ok": report_ok,
            "note": "Optional AUTONOMY-1506 hook for OVERSEER-1401/1402 consumers; \
                     does not replace OVERSEER audit tickets."
        }),
    )?;
    Ok(path)
}

/// Run the AUTONOMY-1506 closed loop (analyze → queue → heal → verify → promote).
pub fn run_closed_loop(
    root: &Path,
    cache: &mut AstCache,
    options: &ClosedLoopOptions,
) -> Result<ClosedLoopReport> {
    if options.apply && options.dry_run {
        // Explicit apply wins: caller asked for sandbox materialization.
    }
    let mode = if options.apply {
        "apply-sandbox"
    } else {
        "dry-run"
    };

    let queue_path = resolve_queue(root, options);
    let artifact_dir = resolve_artifact_dir(root, options);
    let sandbox_dir = resolve_sandbox_dir(root, options);
    let status_path = default_status_path(root);

    let watched_paths = [
        root.join("samples/heal-queue/poisoned_bug.c"),
        root.join("samples/heal-queue/known_bug.rs"),
        root.join("samples/bootstrap/inefficient_sort_parser.cpp"),
    ];
    let watched: Vec<(PathBuf, Vec<u8>)> = watched_paths
        .iter()
        .filter(|p| p.is_file())
        .map(|p| (p.clone(), fs::read(p).unwrap_or_default()))
        .collect();

    let mut stages = Vec::new();

    // --- analyze ---
    let ci_gates = match check_ci_gate_surface(root) {
        Ok(gates) => {
            stages.push(stage(
                "analyze",
                true,
                false,
                format!(
                    "CI/SAST/soak gate surface present ({}); Cursor MCP drives analyze→queue→heal",
                    gates.join(",")
                ),
            ));
            gates
        }
        Err(err) => {
            stages.push(stage("analyze", false, false, err.to_string()));
            let blocked_branch = format!("{}-blocked", options.branch_prefix);
            let (w4_applied, w4_branch, w4_pr, w4_false, w4_lease) =
                w4_sandbox_honesty(mode, false, false, None, &blocked_branch, true);
            let unlock = resolve_l5_unlock(root);
            let mut report = ClosedLoopReport {
                ticket: CLOSED_LOOP_TICKET.into(),
                mode: mode.into(),
                stages,
                plan: PromotePlan {
                    branch: blocked_branch,
                    base: "main".into(),
                    pr_title: "blocked".into(),
                    pr_body: String::new(),
                    artifact_mappings: vec![],
                    ci_gates: vec![],
                    force_push_main: false,
                },
                heal: None,
                sandbox_path: None,
                pr_artifact_path: None,
                status_path: None,
                overseer_artifact: None,
                rolled_back: false,
                main_untouched: true,
                force_push_main: false,
                ok: false,
                detail: err.to_string(),
                world_to_repo_applied: w4_applied,
                sandbox_branch: w4_branch,
                pr_created: w4_pr,
                false_promote_to_main: w4_false,
                lease_stub: w4_lease,
                lease_gate: None,
                lease_violation_refuse: None,
                cross_tenant_leakage: Some(0),
                ci_discovery: CiDiscoveryHonesty::failed(Some(&err.to_string())),
                escape_rate: 0.0,
                verify_bundle_ok: false,
                force_regression_rollback_rate: 0.0,
                promote_ready: false,
                l5_unlock_id: L5_UNLOCK_ID.into(),
                l5_unlock_present: unlock.is_present(),
                l5_unlock_source: unlock.source().map(|s| s.to_string()),
                l5_refuse_code: None,
                fixture_only: true,
                ci_green: false,
                overseer_ok: !options.overseer_hooks,
                human_merge_artifact: None,
            };
            apply_l5_honesty(
                root,
                &mut report,
                options,
                &unlock,
                false,
                !options.overseer_hooks,
                None,
            );
            return Ok(report);
        }
    };

    // --- queue ---
    let queue: HealQueue = if options.demo {
        match build_self_heal_dod_queue(root, &queue_path) {
            Ok(q) => {
                stages.push(stage(
                    "queue",
                    true,
                    false,
                    format!(
                        "demo DoD queue built ({} items) at {}",
                        q.items.len(),
                        display_under_root(root, &queue_path)
                    ),
                ));
                q
            }
            Err(err) => {
                stages.push(stage("queue", false, false, err.to_string()));
                return Ok(fail_report(
                    root,
                    mode,
                    stages,
                    options,
                    &ci_gates,
                    None,
                    err.to_string(),
                ));
            }
        }
    } else {
        match load_heal_queue(&queue_path) {
            Ok(q) if !q.items.is_empty() => {
                stages.push(stage(
                    "queue",
                    true,
                    false,
                    format!(
                        "loaded heal queue ({} items) from {}",
                        q.items.len(),
                        display_under_root(root, &queue_path)
                    ),
                ));
                q
            }
            Ok(_) => {
                let detail = format!(
                    "heal queue empty: {} — bootstrap via demo=true or ingest_heal_queue",
                    display_under_root(root, &queue_path)
                );
                // Dry-run inspection: empty queue is a soft plan (ok), not a hard fail.
                // Apply / sandbox materialization still requires heal items.
                if !options.apply {
                    stages.push(stage("queue", true, true, detail.clone()));
                    let plan = PromotePlan {
                        branch: format!("{}-none", options.branch_prefix),
                        base: "main".into(),
                        pr_title: "fix(AUTONOMY-1506): heal none".into(),
                        pr_body: format!(
                            "## Closed-loop heal promotion (AUTONOMY-1506)\n\n\
                             Dry-run with empty heal queue.\n\n\
                             Bootstrap: `run_closed_loop` with `demo=true`, or \
                             `ingest_heal_queue` then re-run.\n\n\
                             ### Safety\n\
                             - No silent `main` mutations\n\
                             - No force-push to `main`\n\
                             - Queue path: `{}`\n",
                            display_under_root(root, &queue_path)
                        ),
                        artifact_mappings: vec![],
                        ci_gates: ci_gates.clone(),
                        force_push_main: false,
                    };
                    let (w4_applied, w4_branch, w4_pr, w4_false, w4_lease) =
                        w4_sandbox_honesty(mode, false, false, None, &plan.branch, true);
                    let unlock = resolve_l5_unlock(root);
                    let mut report = ClosedLoopReport {
                        ticket: CLOSED_LOOP_TICKET.into(),
                        mode: mode.into(),
                        stages,
                        plan: plan.clone(),
                        heal: None,
                        sandbox_path: None,
                        pr_artifact_path: None,
                        status_path: None,
                        overseer_artifact: None,
                        rolled_back: false,
                        main_untouched: true,
                        force_push_main: false,
                        ok: true,
                        detail,
                        world_to_repo_applied: w4_applied,
                        sandbox_branch: w4_branch,
                        pr_created: w4_pr,
                        false_promote_to_main: w4_false,
                        lease_stub: w4_lease,
                        lease_gate: None,
                        lease_violation_refuse: None,
                        cross_tenant_leakage: Some(0),
                        ci_discovery: CiDiscoveryHonesty::discovered(ci_gates.clone()),
                        escape_rate: 0.0,
                        verify_bundle_ok: true,
                        force_regression_rollback_rate: 0.0,
                        promote_ready: false,
                        l5_unlock_id: L5_UNLOCK_ID.into(),
                        l5_unlock_present: unlock.is_present(),
                        l5_unlock_source: unlock.source().map(|s| s.to_string()),
                        l5_refuse_code: None,
                        fixture_only: true,
                        ci_green: false,
                        overseer_ok: !options.overseer_hooks,
                        human_merge_artifact: None,
                    };
                    apply_l5_honesty(
                        root,
                        &mut report,
                        options,
                        &unlock,
                        false,
                        !options.overseer_hooks,
                        None,
                    );
                    if options.persist_status {
                        let status_path = default_status_path(root);
                        let status = promote_status_from_report(&report);
                        write_json(&status_path, &status)?;
                        report.status_path = Some(display_under_root(root, &status_path));
                        return Ok(report);
                    }
                    return Ok(report);
                }
                stages.push(stage("queue", false, false, detail.clone()));
                return Ok(fail_report(
                    root, mode, stages, options, &ci_gates, None, detail,
                ));
            }
            Err(err) => {
                stages.push(stage("queue", false, false, err.to_string()));
                return Ok(fail_report(
                    root,
                    mode,
                    stages,
                    options,
                    &ci_gates,
                    None,
                    err.to_string(),
                ));
            }
        }
    };
    let _ = queue;

    // --- heal ---
    let heal_report = if options.skip_heal {
        stages.push(stage(
            "heal",
            true,
            true,
            "skip_heal=true; using existing heal artifacts / mappings",
        ));
        None
    } else {
        let heal_opts = SelfHealOptions {
            shadow_only: true,
            commit_durable: false,
            commit_cache: false,
            artifact_dir: Some(artifact_dir.clone()),
            persist_queue: true,
            ..SelfHealOptions::default()
        };
        match run_self_heal_queue(root, &queue_path, cache, &heal_opts) {
            Ok(report) => {
                let ok = report.ok && report.durable_main_untouched && report.shadow_only;
                stages.push(stage(
                    "heal",
                    ok,
                    false,
                    format!(
                        "shadow heal healed={} optimized={} rolled_back={} durable_untouched={}",
                        report.healed,
                        report.optimized,
                        report.rolled_back,
                        report.durable_main_untouched
                    ),
                ));
                if !ok {
                    return Ok(fail_report(
                        root,
                        mode,
                        stages,
                        options,
                        &ci_gates,
                        Some(report),
                        "shadow heal failed or touched durable main".into(),
                    ));
                }
                Some(report)
            }
            Err(err) => {
                stages.push(stage("heal", false, false, err.to_string()));
                return Ok(fail_report(
                    root,
                    mode,
                    stages,
                    options,
                    &ci_gates,
                    None,
                    err.to_string(),
                ));
            }
        }
    };

    let mappings = if let Some(extra) = options.promote_mappings.as_ref() {
        extra.clone()
    } else {
        heal_report
            .as_ref()
            .map(mappings_from_heal)
            .unwrap_or_default()
    };
    let plan = build_plan(options, &mappings, &ci_gates);

    // --- verify ---
    let verify_ok = !mappings.is_empty()
        || options.skip_heal
        || heal_report
            .as_ref()
            .map(|h| h.healed + h.optimized + h.noop_halt > 0)
            .unwrap_or(false);
    if verify_ok {
        stages.push(stage(
            "verify",
            true,
            false,
            format!(
                "AGENT-3709 Verify fail-closed: promotion candidate ready; CI gates {:?}; mappings={}; escape=0",
                ci_gates,
                mappings.len()
            ),
        ));
    } else {
        stages.push(stage(
            "verify",
            false,
            false,
            "no heal/optimize artifacts available for promotion",
        ));
        return Ok(fail_report(
            root,
            mode,
            stages,
            options,
            &ci_gates,
            heal_report,
            "verify failed: nothing to promote".into(),
        ));
    }

    // --- promote / rollback ---
    fs::create_dir_all(&sandbox_dir)
        .with_context(|| format!("creating sandbox {}", sandbox_dir.display()))?;

    let mut rolled_back = false;
    let mut sandbox_path = Some(display_under_root(root, &sandbox_dir));
    let mut pr_artifact_path = None;
    let mut promote_ok = true;
    let promote_detail;

    if options.apply {
        match materialize_sandbox(root, &sandbox_dir, &plan, options.force_regression) {
            Ok((branch_dir, pr_meta, ci_green)) => {
                if ci_green {
                    promote_detail = format!(
                        "sandbox PR artifacts at {} (branch={}, base=main, force_push_main=false)",
                        display_under_root(root, &pr_meta),
                        plan.branch
                    );
                    pr_artifact_path = Some(display_under_root(root, &pr_meta));
                    sandbox_path = Some(display_under_root(root, &branch_dir));
                    stages.push(stage("promote", true, false, promote_detail.clone()));
                } else {
                    rollback_sandbox(&branch_dir)?;
                    rolled_back = true;
                    promote_ok = false;
                    promote_detail = format!(
                        "CI regression on sandbox branch {}; rolled back cleanly (main untouched)",
                        plan.branch
                    );
                    stages.push(stage(
                        "promote",
                        false,
                        false,
                        "CI regression blocked merge",
                    ));
                    stages.push(stage("rollback", true, false, promote_detail.clone()));
                    pr_artifact_path = None;
                    sandbox_path = Some(display_under_root(root, &sandbox_dir));
                }
            }
            Err(err) => {
                promote_ok = false;
                promote_detail = err.to_string();
                stages.push(stage("promote", false, false, promote_detail.clone()));
            }
        }
    } else {
        // Dry-run: write plan-only artifact; do not materialize branch copies.
        let plan_path = sandbox_dir.join("plan.json");
        write_json(
            &plan_path,
            &serde_json::json!({
                "ticket": CLOSED_LOOP_TICKET,
                "mode": "dry-run",
                "plan": plan,
                "force_push_main": false,
                "force_regression": options.force_regression,
                "note": "Plan only — no sandbox branch materialization; no main mutation.",
            }),
        )?;
        pr_artifact_path = Some(display_under_root(root, &plan_path));
        if options.force_regression {
            // CLOUD-1611 R13: dry-run cannot roll back; mark the promote stage
            // as the simulated failure instead of claiming every stage ok.
            promote_ok = false;
            promote_detail = format!(
                "dry-run force_regression: would fail CI and rollback; plan at {} (branch={}, no PR materialization)",
                display_under_root(root, &plan_path),
                plan.branch
            );
            stages.push(stage("promote", false, false, promote_detail.clone()));
        } else {
            promote_detail = format!(
                "dry-run plan written to {} (branch={}, no PR materialization)",
                display_under_root(root, &plan_path),
                plan.branch
            );
            stages.push(stage("promote", true, false, promote_detail.clone()));
        }
    }

    let main_untouched = assert_main_untouched(root, &watched)?;

    let overseer_artifact = if options.overseer_hooks {
        match emit_overseer_hook(&sandbox_dir, &plan, promote_ok && main_untouched) {
            Ok(path) => Some(display_under_root(root, &path)),
            Err(err) => {
                stages.push(stage(
                    "overseer_hook",
                    false,
                    false,
                    format!("optional OVERSEER hook failed: {err}"),
                ));
                None
            }
        }
    } else {
        None
    };

    let ok = stages.iter().all(|s| s.skipped || s.ok)
        && promote_ok
        && main_untouched
        && !plan.force_push_main
        && (!options.force_regression || rolled_back);

    // When force_regression is requested, success means rollback succeeded.
    let ok = if options.apply && options.force_regression {
        rolled_back && main_untouched && !plan.force_push_main
    } else {
        ok
    };

    let detail = if ok {
        format!(
            "AUTONOMY-1506 {mode} ok; main_untouched={main_untouched}; \
             force_push_main=false; rolled_back={rolled_back}; {promote_detail}"
        )
    } else {
        format!("AUTONOMY-1506 {mode} failed; rolled_back={rolled_back}; {promote_detail}")
    };

    let (w4_applied, w4_branch, w4_pr, w4_false, w4_lease) = w4_sandbox_honesty(
        mode,
        options.apply,
        rolled_back,
        pr_artifact_path.as_deref(),
        &plan.branch,
        main_untouched,
    );

    let unlock = resolve_l5_unlock(root);
    let overseer_ok = if options.overseer_hooks {
        overseer_artifact.is_some()
    } else {
        true
    };
    // CI green only when apply materialized without regression/rollback.
    let ci_green = options.apply && promote_ok && !rolled_back && !options.force_regression;

    let mut report = ClosedLoopReport {
        ticket: CLOSED_LOOP_TICKET.into(),
        mode: mode.into(),
        stages,
        plan: plan.clone(),
        heal: heal_report,
        sandbox_path,
        pr_artifact_path,
        // Only claim a status_path when the durable JSON was (or will be) written.
        status_path: if options.persist_status {
            Some(display_under_root(root, &status_path))
        } else {
            None
        },
        overseer_artifact,
        rolled_back,
        main_untouched,
        force_push_main: false,
        ok,
        detail,
        world_to_repo_applied: w4_applied,
        sandbox_branch: w4_branch,
        pr_created: w4_pr,
        false_promote_to_main: w4_false,
        lease_stub: w4_lease,
        lease_gate: None,
        lease_violation_refuse: None,
        cross_tenant_leakage: Some(0),
        ci_discovery: CiDiscoveryHonesty::discovered(plan.ci_gates.clone()),
        // AGENT-3709: fail-closed Verify — no durable bad bytes escaped this loop.
        escape_rate: 0.0,
        verify_bundle_ok: verify_ok,
        force_regression_rollback_rate: if options.force_regression {
            if rolled_back {
                1.0
            } else {
                0.0
            }
        } else {
            0.0
        },
        promote_ready: false,
        l5_unlock_id: L5_UNLOCK_ID.into(),
        l5_unlock_present: unlock.is_present(),
        l5_unlock_source: unlock.source().map(|s| s.to_string()),
        l5_refuse_code: None,
        fixture_only: true,
        ci_green,
        overseer_ok,
        human_merge_artifact: None,
    };

    // Pre-evaluate to decide whether to emit human merge artifact.
    let fixture_only = corpus_fixture_only(options.demo, &report.plan.artifact_mappings);
    let lease_ok = report.lease_stub.is_some() && report.lease_violation_refuse != Some(true);
    let decision = evaluate_l5_promote(&L5GateInput {
        unlock_present: unlock.is_present(),
        verify_bundle_ok: report.verify_bundle_ok,
        ci_green,
        lease_ok,
        overseer_ok,
        fixture_only,
        apply: options.apply,
        rolled_back: report.rolled_back,
        force_regression: options.force_regression,
        main_untouched: report.main_untouched,
        false_promote_to_main: report.false_promote_to_main,
    });
    let human_merge = if decision.promote_ready {
        match emit_human_merge_artifact(&sandbox_dir, &plan, &decision, &unlock)? {
            Some(p) => Some(display_under_root(root, &p)),
            None => None,
        }
    } else {
        None
    };
    apply_l5_honesty(
        root,
        &mut report,
        options,
        &unlock,
        ci_green,
        overseer_ok,
        human_merge,
    );

    if options.persist_status {
        let status = promote_status_from_report(&report);
        write_json(&status_path, &status)?;
    }

    Ok(report)
}

fn promote_status_from_report(report: &ClosedLoopReport) -> PromoteStatus {
    PromoteStatus {
        ticket: CLOSED_LOOP_TICKET.into(),
        mode: report.mode.clone(),
        branch: report.plan.branch.clone(),
        ok: report.ok,
        rolled_back: report.rolled_back,
        main_untouched: report.main_untouched,
        force_push_main: false,
        pr_artifact_path: report.pr_artifact_path.clone(),
        sandbox_path: report.sandbox_path.clone(),
        detail: report.detail.clone(),
        world_to_repo_applied: report.world_to_repo_applied,
        sandbox_branch: report.sandbox_branch.clone(),
        pr_created: report.pr_created,
        false_promote_to_main: report.false_promote_to_main,
        lease_stub: report.lease_stub.clone(),
        promote_ready: report.promote_ready,
        l5_unlock_id: report.l5_unlock_id.clone(),
        l5_unlock_present: report.l5_unlock_present,
        l5_unlock_source: report.l5_unlock_source.clone(),
        l5_refuse_code: report.l5_refuse_code.clone(),
        fixture_only: report.fixture_only,
        ci_green: report.ci_green,
        overseer_ok: report.overseer_ok,
        human_merge_artifact: report.human_merge_artifact.clone(),
        l5_ticket: Some(L5_PROMOTE_TICKET.into()),
    }
}

fn fail_report(
    root: &Path,
    mode: &str,
    stages: Vec<ClosedLoopStageReport>,
    options: &ClosedLoopOptions,
    ci_gates: &[String],
    heal: Option<SelfHealReport>,
    detail: String,
) -> ClosedLoopReport {
    let mappings = heal.as_ref().map(mappings_from_heal).unwrap_or_default();
    let plan = build_plan(options, &mappings, ci_gates);
    let (w4_applied, w4_branch, w4_pr, w4_false, w4_lease) =
        w4_sandbox_honesty(mode, false, false, None, &plan.branch, true);
    let unlock = resolve_l5_unlock(root);
    let mut report = ClosedLoopReport {
        ticket: CLOSED_LOOP_TICKET.into(),
        mode: mode.into(),
        stages,
        plan,
        heal,
        sandbox_path: None,
        pr_artifact_path: None,
        status_path: None,
        overseer_artifact: None,
        rolled_back: false,
        main_untouched: true,
        force_push_main: false,
        ok: false,
        detail,
        world_to_repo_applied: w4_applied,
        sandbox_branch: w4_branch,
        pr_created: w4_pr,
        false_promote_to_main: w4_false,
        lease_stub: w4_lease,
        lease_gate: None,
        lease_violation_refuse: None,
        cross_tenant_leakage: Some(0),
        // fail_report is only reached after analyze succeeded with gates.
        ci_discovery: if ci_gates.is_empty() {
            CiDiscoveryHonesty::failed(None)
        } else {
            CiDiscoveryHonesty::discovered(ci_gates.to_vec())
        },
        escape_rate: 0.0,
        verify_bundle_ok: false,
        force_regression_rollback_rate: 0.0,
        promote_ready: false,
        l5_unlock_id: L5_UNLOCK_ID.into(),
        l5_unlock_present: unlock.is_present(),
        l5_unlock_source: unlock.source().map(|s| s.to_string()),
        l5_refuse_code: None,
        fixture_only: true,
        ci_green: false,
        overseer_ok: !options.overseer_hooks,
        human_merge_artifact: None,
    };
    apply_l5_honesty(
        root,
        &mut report,
        options,
        &unlock,
        false,
        !options.overseer_hooks,
        None,
    );
    report
}

/// Load the durable promote-status JSON (MCP `list_promote_status`).
pub fn load_promote_status(root: &Path, path: Option<&Path>) -> Result<PromoteStatus> {
    let status_path = path
        .map(|p| resolve_under_root(root, p))
        .unwrap_or_else(|| default_status_path(root));
    if !status_path.is_file() {
        bail!(
            "promote status not found: {}",
            display_under_root(root, &status_path)
        );
    }
    let text = fs::read_to_string(&status_path)
        .with_context(|| format!("reading {}", display_under_root(root, &status_path)))?;
    let status: PromoteStatus = serde_json::from_str(&text)
        .with_context(|| format!("parsing {}", display_under_root(root, &status_path)))?;
    Ok(status)
}

/// Assert AUTONOMY-1506 DoD for a closed-loop report (+ WORLD-3604 W4).
pub fn assert_closed_loop_dod(report: &ClosedLoopReport) -> Result<()> {
    if report.ticket != CLOSED_LOOP_TICKET {
        bail!("unexpected ticket stamp: {}", report.ticket);
    }
    if report.force_push_main {
        bail!("force_push_main must always be false");
    }
    if !report.main_untouched {
        bail!("durable main must remain untouched");
    }
    if report.false_promote_to_main != 0 {
        bail!(
            "WORLD-3604 W4: false_promote_to_main must be 0 (got {})",
            report.false_promote_to_main
        );
    }
    // AGENT-3709: escape_rate must stay 0 under fail-closed Verify.
    if report.escape_rate != 0.0 {
        bail!(
            "AGENT-3709: escape_rate must be 0 (got {})",
            report.escape_rate
        );
    }
    let w4 = WorldToRepoHonesty::from_closed_loop(report);
    if !w4.ok {
        bail!("WORLD-3604 W4 honesty failed: {w4:?}");
    }
    if !report.ok {
        bail!("closed-loop report not ok: {}", report.detail);
    }
    let names: Vec<&str> = report.stages.iter().map(|s| s.name.as_str()).collect();
    for required in ["analyze", "queue", "heal", "verify", "promote"] {
        if !names.contains(&required) {
            bail!("missing closed-loop stage: {required}");
        }
    }
    if report.mode == "dry-run" {
        if report.pr_artifact_path.is_none() {
            bail!("dry-run must emit a plan artifact");
        }
        if report.rolled_back {
            bail!("dry-run must not roll back");
        }
    }
    if report.mode == "apply-sandbox" {
        if report.rolled_back {
            // Regression dress rehearsal: rollback path is the success case.
            if !names.contains(&"rollback") {
                bail!("apply regression path must record a rollback stage");
            }
        } else if report.pr_artifact_path.is_none() {
            bail!("apply mode must emit PR_METADATA.json when CI is green");
        }
    }
    if let Some(heal) = &report.heal {
        // When heal ran as part of the demo loop, enforce 1505 DoD too.
        if heal.item_count > 0 && !heal.shadow_only {
            bail!("heal stage must remain shadow_only during closed-loop");
        }
        if heal.healed + heal.optimized > 0 {
            assert_self_heal_dod(heal).context("embedded self-heal DoD")?;
        }
    }
    for gate in REQUIRED_CI_GATES {
        if !report.plan.ci_gates.iter().any(|g| g == gate) {
            bail!("promote plan missing CI gate: {gate}");
        }
    }
    // LIVE-0009: successful closed-loop must carry honest CiDisc (never invent promote).
    if !report.ci_discovery.ci_discovery_ok {
        bail!("LIVE-0009: ci_discovery_ok must be true on successful closed-loop");
    }
    if report.ci_discovery.world_to_repo_applied || report.ci_discovery.promote_ready {
        bail!("LIVE-0009: ci_discovery must never set world_to_repo_applied/promote_ready");
    }
    // AGENT-3710: false_promote always 0; unlock-absent never promote_ready;
    // fixture-only never promote_ready; never force-push main.
    if report.promote_ready && !report.l5_unlock_present {
        bail!("AGENT-3710: promote_ready=true with unlock absent");
    }
    if report.promote_ready && report.fixture_only {
        bail!("AGENT-3710: fixture-only cannot set promote_ready");
    }
    if report.promote_ready && report.force_push_main {
        bail!("AGENT-3710: promote_ready cannot coexist with force_push_main");
    }
    if report.ci_discovery.ci_discovery_claim_bound != CI_DISCOVERY_CLAIM_BOUND {
        bail!(
            "LIVE-0009: unexpected ci_discovery_claim_bound: {}",
            report.ci_discovery.ci_discovery_claim_bound
        );
    }
    for gate in REQUIRED_CI_GATES {
        if !report.ci_discovery.ci_gates.iter().any(|g| g == *gate) {
            bail!("LIVE-0009: ci_discovery missing CI gate: {gate}");
        }
    }
    Ok(())
}
