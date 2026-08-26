//! AGENT-3703 — Mission compiler playbook DAG + J harness (Phase 47 / AGENT-3700).
//!
//! Extends AGENT-3702 `SelectPlaybook(g)` (`|P|≤32`, exact argmin on \(\hat J\))
//! with Nav/Loc/Mut/New/SAST/Heal/Resume initiation shapes. `greenfield_inject`
//! is Full (AGENT-3705). `novel_splice` is Full after AGENT-3706 Admit@k suite.
//! `mutate_via_template` is Full after AGENT-3715 (Fluency K_core Mut rail).
//! MCP tool `mission` stays unregistered (`mcp_tools_new=0`). Reply surface fields unchanged.
//!
//! Hard rule: known `(path, name)` → NEVER land/roam first; emit
//! `query_ast_node` → `pack_context` edit (or Loc-only query) — never land.
//!
//! Cost model (frozen): \(J = 1\cdot T + 50\cdot S + 200\cdot E\).
//! CI gate: `harness_optimal_beats_naive` (known Γ≥6; explore Γ≥1.5; median Γ≥2.0).

use crate::agent_tool_paths::{harness_optimal_beats_naive, optimal_cost, Job, ALPHA, BETA, GAMMA};
use crate::allowlist::ToolAllowlist;
use crate::mission_q::{self, QHonesty};
use crate::structured_refuse::tool_refuse;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::path::Path;

pub const MISSION_TICKET: &str = "AGENT-3703";
pub const MISSION_EPIC: &str = "AGENT-3700";
/// Prior ticket that shipped the compiler façade (reply shape frozen).
pub const MISSION_COMPILER_ORIGIN: &str = "AGENT-3702";
pub const UNLOCK_ID: &str = "human_unlock_3702_mcp_mission";
pub const UNLOCK_ENV: &str = "SYMBOTREE_HUMAN_UNLOCK_3702_MCP_MISSION";
pub const UNLOCK_ARTIFACT_REL: &str = ".symbotree/human_unlock_3702_mcp_mission.json";
pub const MAX_PLAYBOOKS: usize = 32;
/// Land-first tax vs R3 on known symbol (ADR stress-test class): \(\Delta J\ge +1154\).
pub const LAND_ON_KNOWN_DELTA_J_FLOOR: f64 = 1154.0;
pub const MATURITY_SHA256_PIN: &str =
    "5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2";
pub const MATURITY_CONTENT_HASH_PIN: &str =
    "57319b315ba20d4fe6f2178dae4e0cbab68f4ce60e3ae92dbd416dc23de5a740";

/// MissionStep state machine:
/// `INIT → (NAV?) → LOC → READ → MUT? → VER? → DONE`
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MissionStep {
    Init,
    Nav,
    Loc,
    Read,
    Mut,
    Ver,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaybookMaturity {
    /// Phase-0 / 3525 tables — full next_calls emission.
    Full,
    /// Later atoms (3704–3709…) — selectable via force; refuse emission.
    StubNotYet,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    pub tool: String,
    pub arguments: Value,
}

#[derive(Clone, Debug, Default)]
pub struct MissionGoal {
    pub goal: String,
    pub path: Option<String>,
    pub name: Option<String>,
    pub force_playbook: Option<String>,
    pub world_id: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct MissionReply {
    pub ok: bool,
    pub ticket: &'static str,
    pub playbook_id: Option<&'static str>,
    pub next_calls: Vec<ToolCall>,
    pub j_estimate: Option<f64>,
    pub stop_when: Option<&'static str>,
    pub recovery_hint: Value,
    pub refuse_if: Vec<&'static str>,
    pub refuse_code: Option<&'static str>,
    pub mission_steps: Vec<MissionStep>,
    pub mcp_tools_new: u32,
    pub maturity_sha256_pin: &'static str,
    pub weight_source: String,
    pub land_emitted: bool,
    pub known_symbol: bool,
    pub playbook_maturity: &'static str,
    pub select_complexity: &'static str,
    /// AGENT-3711 near-Ĵ σ honesty (fail-closed by default).
    pub q: QHonesty,
}

impl MissionReply {
    pub fn to_json(&self) -> Value {
        json!({
            "ok": self.ok,
            "ticket": self.ticket,
            "epic": MISSION_EPIC,
            "playbook_id": self.playbook_id,
            "next_calls": self.next_calls.iter().map(|c| json!({
                "tool": c.tool,
                "arguments": c.arguments,
            })).collect::<Vec<_>>(),
            "j_estimate": self.j_estimate,
            "stop_when": self.stop_when,
            "recovery_hint": self.recovery_hint,
            "refuse_if": self.refuse_if,
            "refuse_code": self.refuse_code,
            "mission_steps": self.mission_steps,
            "mcp_tools_new": self.mcp_tools_new,
            "maturity_sha256_pin": self.maturity_sha256_pin,
            "weight_source": self.weight_source,
            "land_emitted": self.land_emitted,
            "known_symbol": self.known_symbol,
            "playbook_maturity": self.playbook_maturity,
            "select_complexity": self.select_complexity,
            "j_model": { "alpha": ALPHA, "beta": BETA, "gamma": GAMMA },
            "claim_bound": "mission_compiler_orchestrator_skill_first_mcp_unlock_gated",
            "q_tiebreak_applied": self.q.q_tiebreak_applied,
            "candidates": self.q.candidates,
            "cal_ok": self.q.cal_ok,
            "load_source": self.q.load_source,
            "maturity_pin_sha256": self.q.maturity_pin_sha256,
            "maturity_pin_content_hash": self.q.maturity_pin_content_hash,
            "q_refuse_code": self.q.q_refuse_code,
            "epsilon_j": self.q.epsilon_j,
        })
    }
}

#[derive(Clone, Copy)]
struct Playbook {
    id: &'static str,
    job: Option<Job>,
    maturity: PlaybookMaturity,
    /// Steps after INIT, before DONE (NAV/LOC/READ/MUT/VER subset).
    body_steps: &'static [MissionStep],
    stop_when: &'static str,
    refuse_if: &'static [&'static str],
}

/// Finite catalog `|P|≤32`. Phase-1 full rows cover Nav/Loc/SAST/Heal/Resume/New/Mut.
/// `mutate_via_template` graduated Full in AGENT-3715 (Fluency Mut rail).
const PLAYBOOKS: &[Playbook] = &[
    Playbook {
        id: "locate_edit_known_symbol",
        job: Some(Job::LocateEditKnownSymbol),
        maturity: PlaybookMaturity::Full,
        body_steps: &[MissionStep::Loc, MissionStep::Read],
        stop_when: "hash_match_count checked; edit bytes in hand (node_id unique)",
        refuse_if: &[
            "pack_context mode=land",
            "pack_context mode=roam",
            "bare query_ast_node without name",
        ],
    },
    Playbook {
        id: "locate_known_symbol",
        job: Some(Job::LocateKnownSymbol),
        maturity: PlaybookMaturity::Full,
        body_steps: &[MissionStep::Loc],
        stop_when: "named match returned; Loc only — no land; edit not yet",
        refuse_if: &["pack_context mode=land", "bare query_ast_node without name"],
    },
    // R1 pack a known source FILE (no ::name). Cheaper than land (Ĵ=1623).
    // Never query_ast_node without a name (LIVE-0012 path-only dump).
    Playbook {
        id: "comprehend_known_file",
        job: None,
        maturity: PlaybookMaturity::Full,
        body_steps: &[MissionStep::Read],
        stop_when: "pack_context mode=comprehend on the source FILE; never land; no nameless query",
        refuse_if: &[
            "pack_context mode=land",
            "pack_context mode=roam",
            "pack_context mode=edit without node_id",
            "query_ast_node without name (path-only index dump)",
        ],
    },
    Playbook {
        id: "explore_unknown_crate",
        job: Some(Job::ExploreUnknownCrate),
        maturity: PlaybookMaturity::Full,
        body_steps: &[MissionStep::Nav, MissionStep::Loc, MissionStep::Read],
        stop_when: "hub/path identified; do not re-land",
        refuse_if: &[
            "blank world_id",
            "land budget_tokens<3600",
            "roam focus=directory",
        ],
    },
    Playbook {
        id: "heavy_roam_explore",
        job: Some(Job::HeavyRoamExplore),
        maturity: PlaybookMaturity::Full,
        body_steps: &[MissionStep::Nav, MissionStep::Loc, MissionStep::Read],
        stop_when: "heavy roam (T≈853) horizon; do not re-land; outlier must not flip suite median",
        refuse_if: &[
            "blank world_id",
            "land budget_tokens<3600",
            "roam focus=directory",
        ],
    },
    Playbook {
        id: "world_navigate",
        job: Some(Job::WorldNavigate),
        maturity: PlaybookMaturity::Full,
        body_steps: &[MissionStep::Nav, MissionStep::Loc, MissionStep::Read],
        stop_when: "probe k=1 corridor; full_dest_dump=false; evolve not re-land",
        refuse_if: &[
            "land budget_tokens<3600",
            "roam focus=directory",
            "blank world_id",
        ],
    },
    Playbook {
        id: "sast_known_file",
        job: Some(Job::SastKnownFile),
        maturity: PlaybookMaturity::Full,
        body_steps: &[MissionStep::Loc, MissionStep::Read],
        stop_when: "SARIF/findings returned; skip land",
        refuse_if: &["pack_context mode=land before sast"],
    },
    Playbook {
        id: "heal_queue_drain",
        job: Some(Job::HealQueueDrain),
        maturity: PlaybookMaturity::Full,
        body_steps: &[MissionStep::Loc, MissionStep::Read],
        stop_when: "heal queue listed; skip land",
        refuse_if: &["pack_context mode=land before heal"],
    },
    Playbook {
        id: "heal_sast_known_file",
        job: Some(Job::HealSastKnownFile),
        maturity: PlaybookMaturity::Full,
        body_steps: &[MissionStep::Loc, MissionStep::Read],
        stop_when: "scan/heal aggregates returned; skip land",
        refuse_if: &["pack_context mode=land before sast/heal"],
    },
    Playbook {
        id: "closed_loop_status",
        job: Some(Job::ClosedLoopStatus),
        maturity: PlaybookMaturity::Full,
        body_steps: &[MissionStep::Loc, MissionStep::Read],
        stop_when: "status honesty; never apply by default",
        refuse_if: &["run_closed_loop apply without verify bundle"],
    },
    Playbook {
        id: "resume_null_delta",
        job: Some(Job::ResumeNullDelta),
        maturity: PlaybookMaturity::Full,
        body_steps: &[MissionStep::Nav, MissionStep::Read],
        stop_when: "evolve patch applied or null-delta; never_reland",
        refuse_if: &["full re-land on resume", "blank world_id"],
    },
    // AGENT-3715 / Fluency: K_core Mut rail. Keyword match only — never
    // steals Job A (`edit path::name` stays locate_edit, Ĵ=220). Ĵ=270 sits
    // between Job A and greenfield (280) so templates beat novel_splice (520).
    Playbook {
        id: "mutate_via_template",
        job: None,
        maturity: PlaybookMaturity::Full,
        body_steps: &[MissionStep::Loc, MissionStep::Read, MissionStep::Mut],
        stop_when: "query→edit-pack→execute_ast_surgery K_core dry_run; apply only after verify_passed",
        refuse_if: &[
            "freeform file dump as Mut authority",
            "land/roam before Mut on known path::name",
            "lockfile mutate",
            "applied=true on Deny/dry_run",
            "prefer this rail when a K_core kind exists (else novel_splice)",
        ],
    },
    Playbook {
        id: "greenfield_inject",
        job: None,
        maturity: PlaybookMaturity::Full,
        body_steps: &[MissionStep::Mut, MissionStep::Loc, MissionStep::Read],
        stop_when: "create→query→edit; evolve added≥1; never_reland",
        refuse_if: &[
            "path escape / leave-repo",
            "overwrite existing without lease",
            "freeform file dump as New authority",
        ],
    },
    Playbook {
        id: "novel_splice",
        job: None,
        maturity: PlaybookMaturity::Full,
        body_steps: &[MissionStep::Mut],
        stop_when: "IR→CST→H_struct RT→SMT→splice; repair≤3; Deny⇒rollback",
        refuse_if: &[
            "freeform file dump as Mut authority",
            "prefer K_core template when kind exists (e.g. RawSQL→parameterized_query)",
            "applied=true on Deny/dry_run",
        ],
    },
    Playbook {
        id: "non_ast_adapt",
        job: None,
        maturity: PlaybookMaturity::Full,
        body_steps: &[MissionStep::Mut],
        stop_when: "adapter patch→schema/heading verify; lockfile refuse=1.0; ∑c+c_m≤B",
        refuse_if: &[
            "freeform whole-file dump as NonAst Mut authority",
            "lockfile mutate (Cargo.lock/package-lock/poetry.lock/yarn.lock/pnpm-lock/go.sum)",
            "JSON-patch on AST source (.rs/.py/…); prefer K_core/ast_splice_v1",
            "AST splice on media/lockfile paths",
            "applied=true on Deny/dry_run/schema_miss/path_escape",
        ],
    },
    // AGENT-3708: scheduled E∞ soak — Full. Prefer over unscheduled roam when
    // cum_hub_cov < φ and goal is coverage; never on Job A known-symbol paths.
    Playbook {
        id: "scheduled_e_infinity_soak",
        job: None,
        maturity: PlaybookMaturity::Full,
        body_steps: &[MissionStep::Nav, MissionStep::Loc, MissionStep::Read],
        stop_when: "cum_hub_cov>=0.45 OR L_bar>tau_L honest abort; max 8 scheduled turns; meets_floor truthful",
        refuse_if: &[
            "known path::name (Job A) — use locate_edit; do not soak forever",
            "double-count hub ids / fake meets_floor",
            "ignore overload abort",
            "blank world_id",
            "land budget_tokens<3600",
        ],
    },
    Playbook {
        id: "verify_on_apply",
        job: None,
        maturity: PlaybookMaturity::Full,
        body_steps: &[MissionStep::Ver],
        stop_when: "Verify pass ⇒ admit durable apply; Verify fail/timeout ⇒ applied=0 escape=0",
        refuse_if: &[
            "apply without Verify",
            "soft-admit on Verify timeout",
            "claim escape=0 without suite evidence",
        ],
    },
    // AGENT-3710: L5 human/PoA promote — Full. Specific keywords only so bare
    // "promote" still selects closed_loop_status (Ĵ=180); never steals Job A (Ĵ=220).
    Playbook {
        id: "l5_promote_human",
        job: None,
        maturity: PlaybookMaturity::Full,
        body_steps: &[MissionStep::Ver, MissionStep::Loc, MissionStep::Read],
        stop_when: "promote_ready only under human_unlock_3710_l5 ∧ verify ∧ CI ∧ lease+OVERSEER ∧ ¬fixture; never auto-merge main",
        refuse_if: &[
            "unlock absent ⇒ promote_ready",
            "fixture-only corpus ⇒ promote_ready",
            "auto-merge / force-push main",
            "bypass AGENT-3709 Verify fail-closed",
        ],
    },
];

const _: () = assert!(PLAYBOOKS.len() <= MAX_PLAYBOOKS);

fn playbook_j_hat(p: &Playbook) -> f64 {
    match p.job {
        Some(job) => optimal_cost(job).j(),
        // AGENT-3705: Full New rail without Job table row — finite Ĵ so
        // initiation select + reply J_estimate stay numeric (not INF).
        None if p.id == "comprehend_known_file" => 80.0, // T≈30 S=1 E=0; never land
        None if p.id == "mutate_via_template" => 270.0,
        None if p.id == "greenfield_inject" => 280.0,
        // AGENT-3706: novel splice is slower than template (SMT D) — finite Ĵ
        // so force_playbook works; never wins argmin vs locate_edit (Ĵ=220).
        None if p.id == "novel_splice" => 520.0,
        // AGENT-3707: media adapter between greenfield and novel (no SMT D).
        None if p.id == "non_ast_adapt" => 340.0,
        // AGENT-3708: land + ≤7 force-unseen roams; above explore so coverage
        // keywords win only when matched; known-symbol still prefers Ĵ=220.
        None if p.id == "scheduled_e_infinity_soak" => 2800.0,
        // AGENT-3709: Ver atom — cheaper than Mut; never steals Job A (Ĵ=220).
        None if p.id == "verify_on_apply" => 160.0,
        // AGENT-3710: between Ver (160) and closed_loop_status Job (180); below Job A (220).
        None if p.id == "l5_promote_human" => 175.0,
        None => f64::INFINITY, // remaining stubs never win argmin unless forced
    }
}

fn weight_source_pin() -> String {
    format!("calibrated:{MATURITY_CONTENT_HASH_PIN}")
}

/// Parse `path::name` (or `edit path::name`) from free-text goals.
pub fn parse_path_name_from_goal(goal: &str) -> (Option<String>, Option<String>) {
    let trimmed = goal.trim();
    if trimmed.is_empty() {
        return (None, None);
    }
    // Prefer explicit `foo.rs::bar` / path segments with `::`.
    if let Some((left, right)) = trimmed.rsplit_once("::") {
        let path_part = left
            .trim()
            .trim_start_matches("edit ")
            .trim_start_matches("Edit ")
            .trim();
        let name_part = right.split_whitespace().next().unwrap_or("").trim();
        if !path_part.is_empty() && !name_part.is_empty() {
            // Take last path-looking token from left (handles "edit allowlist.rs").
            let path = path_part
                .split_whitespace()
                .last()
                .unwrap_or(path_part)
                .to_string();
            return (Some(path), Some(name_part.to_string()));
        }
    }
    (parse_source_path_from_goal(trimmed), None)
}

/// Code file in the goal without `::name` (R1 pack that FILE; never land).
const SOURCE_EXTS: &[&str] = &[
    ".rs", ".c", ".h", ".cc", ".cpp", ".cxx", ".hpp", ".py", ".js", ".ts", ".jsx", ".tsx",
    ".java", ".go",
];

fn is_source_path_token(tok: &str) -> bool {
    if tok.contains("::") || tok.contains("://") {
        return false;
    }
    if !tok
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "/._-~".contains(c))
    {
        return false;
    }
    SOURCE_EXTS.iter().any(|ext| tok.ends_with(ext))
}

fn parse_source_path_from_goal(goal: &str) -> Option<String> {
    for raw in goal.split_whitespace() {
        let tok = raw.trim_matches(|c: char| ".,:;!?()[]{}'\"`".contains(c));
        if is_source_path_token(tok) {
            return Some(tok.to_string());
        }
    }
    None
}

/// Word match that does not fire on `crates/` when looking for `crate`.
fn contains_word(hay: &str, word: &str) -> bool {
    let h = hay.as_bytes();
    let w = word.as_bytes();
    if w.is_empty() || w.len() > h.len() {
        return false;
    }
    let ident = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'/' | b'-' | b'.');
    let mut i = 0;
    while i + w.len() <= h.len() {
        if &h[i..i + w.len()] == w {
            let before_ok = i == 0 || !ident(h[i - 1]);
            let after = i + w.len();
            let after_ok = after == h.len() || !ident(h[after]);
            if before_ok && after_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// AGENT-3704 K_core kind tokens. Do **not** match the substring `parameterize`
/// alone — Job A fixture "parameterize SQL helper" must stay locate_edit.
const K_CORE_KIND_TOKENS: &[&str] = &[
    "parameterized_query",
    "secure_copy",
    "secure_alloc",
    "risk_guard",
    "secure_node",
    "heal_off_by_one",
];

fn k_core_kind_from_goal(g: &str) -> Option<&'static str> {
    let lower = g.to_ascii_lowercase();
    K_CORE_KIND_TOKENS
        .iter()
        .copied()
        .find(|k| lower.contains(k))
}

fn comprehend_intent(g: &str) -> bool {
    // Natural-language Read/Nav. No path::name → explore. Known path::name
    // without edit/fix/patch → locate_known_symbol (never land, never Job A
    // edit-pack). Source FILE without ::name → comprehend_known_file (pack
    // that file; never land). Must not steal a real Mut.
    g.contains("understand")
        || g.contains("explain")
        || g.contains("how does")
        || g.contains("how do ")
        || g.contains("what is")
        || g.contains("what are")
        || g.contains("use case")
        || g.contains("use-case")
        || g.contains("usecase")
        || g.contains("benefits")
        || g.contains("summarize")
        || g.contains("describe")
        || g.contains("overview")
        || g.contains("walk through")
        || g.contains("walkthrough")
        || g.contains("tell me about")
        || g.contains("review")
        || g.contains("look at")
        || g.contains("inspect")
        || g.contains("see how")
        || g.contains("why is")
        || g.contains("why does")
        || g.contains("analyze")
        || g.contains("audit")
        || g.contains("compare")
        || g.contains("document ")
        || g.contains("read ")
        || g.starts_with("read ")
        || g == "read"
        || g.contains("show ")
        || g.starts_with("show ")
        || g == "show"
}

fn improve_intent(g: &str) -> bool {
    g.contains("improve")
        || g.contains("make better")
        || g.contains("optimize")
        || g.contains("refactor")
}

fn edit_intent(g: &str) -> bool {
    g.contains("edit")
        || g.contains("mutate")
        || g.contains("change")
        || g.contains("fix")
        || g.contains("patch")
        || g.contains("rewrite")
        || improve_intent(g)
}

fn greenfield_intent(g: &str) -> bool {
    g.contains("greenfield")
        || g.contains("fileroot")
        || g.contains("crate root")
        || g.contains("crateroot")
        || g.contains("new file")
        || g.contains("new module")
        || g.contains("create module")
        || g.contains("empty module")
        || (g.contains("create") && g.contains("file"))
}

fn non_ast_intent(g: &str) -> bool {
    g.contains("non-ast")
        || g.contains("non_ast")
        || g.contains("json patch")
        || g.contains("yaml patch")
        || g.contains("markdown splice")
        || g.contains("heading hub")
        || g.contains("media adapter")
        || g.contains("rfc6902")
        || g.contains("lockfile refuse")
}

fn mutate_template_intent(g: &str) -> bool {
    let lower = g.to_ascii_lowercase();
    // Comprehension + a kind token is Read, not Mut (else "understand
    // parameterized_query" dry-runs surgery on the SQL fixture).
    if comprehend_intent(&lower) {
        return false;
    }
    k_core_kind_from_goal(g).is_some()
        || lower.contains("mutate_via_template")
        || lower.contains("mutate via template")
        || lower.contains("k_core template")
        || lower.contains("via k_core")
}

/// Non-NAV Mut/New/Ver rails may keep selection on a known `path::name`.
/// Land-emitting / status playbooks still restore locate_edit (Job A).
fn keep_selected_on_known(id: &str) -> bool {
    matches!(
        id,
        "locate_known_symbol"
            | "comprehend_known_file"
            | "mutate_via_template"
            | "novel_splice"
            | "non_ast_adapt"
            | "greenfield_inject"
            | "verify_on_apply"
    )
}

fn resolve_known_symbol(goal: &MissionGoal) -> (Option<String>, Option<String>) {
    let mut path = goal.path.clone().filter(|p| !p.trim().is_empty());
    let mut name = goal.name.clone().filter(|n| !n.trim().is_empty());
    if path.is_none() || name.is_none() {
        let (p, n) = parse_path_name_from_goal(&goal.goal);
        if path.is_none() {
            path = p;
        }
        if name.is_none() {
            name = n;
        }
    }
    (path, name)
}

fn initiation_matches(
    p: &Playbook,
    goal: &MissionGoal,
    path: &Option<String>,
    name: &Option<String>,
) -> bool {
    let g = goal.goal.to_ascii_lowercase();
    let known = path.is_some() && name.is_some();
    let path_only = path.is_some() && name.is_none();
    let wants_edit = edit_intent(&g);
    let loc_intent = g.contains("locate")
        || g.contains("find symbol")
        || g.contains("query_ast")
        || g.contains("where is symbol");
    let has_sast = g.contains("sast")
        || g.contains("vuln")
        || g.contains("security scan")
        || (g.contains("scan") && !g.contains("heal"));
    let has_heal = g.contains("heal");
    let soak_intent = g.contains("soak")
        || g.contains("cum_hub_cov")
        || g.contains("e-infinity")
        || g.contains("e∞")
        || g.contains("einf")
        || g.contains("hub floor")
        || g.contains("force unseen")
        || g.contains("coverage schedule")
        || g.contains("scheduled coverage")
        || g.contains("unseen hub");
    match p.id {
        "locate_edit_known_symbol" => {
            known
                && (wants_edit || !loc_intent)
                && !mutate_template_intent(&g)
                && !(comprehend_intent(&g) && !wants_edit)
        }
        "locate_known_symbol" => {
            known && !wants_edit && (loc_intent || comprehend_intent(&g))
        }
        "comprehend_known_file" => {
            path_only
                && !soak_intent
                && !has_sast
                && !has_heal
                && !mutate_template_intent(&g)
                && !greenfield_intent(&g)
                && !non_ast_intent(&g)
        }
        "explore_unknown_crate" => {
            !known
                && !path_only
                && !soak_intent
                && (g.contains("explore")
                    || g.contains("unknown")
                    || g.contains("atlas")
                    || contains_word(&g, "crate")
                    || g.contains("where is")
                    || g.contains("find file")
                    || comprehend_intent(&g)
                    || improve_intent(&g))
                && !g.contains("heavy roam")
                && !g.contains("roam world.rs")
        }
        "heavy_roam_explore" => !known && (g.contains("heavy roam") || g.contains("roam world.rs")),
        "sast_known_file" => has_sast && !has_heal && !mutate_template_intent(&g),
        // `heal_off_by_one` is a K_core Mut kind; substring "heal" must not steal
        // the Ĵ=70 drain rail (or restore Job A on known path::name).
        "heal_queue_drain" => {
            has_heal && !has_sast && !g.contains("sast") && !mutate_template_intent(&g)
        }
        "heal_sast_known_file" => {
            has_heal && (g.contains("sast") || g.contains("scan")) && !mutate_template_intent(&g)
        }
        "world_navigate" => {
            !soak_intent
                && (g.contains("navigate")
                    || g.contains("travel")
                    || g.contains("probe")
                    || (g.contains("roam")
                        && !g.contains("heavy roam")
                        && !g.contains("roam world.rs"))
                    || g.contains("path to"))
        }
        "closed_loop_status" => {
            g.contains("promote")
                || g.contains("closed-loop")
                || g.contains("closed loop")
                || g.contains("list_promote")
                || g.contains("status check")
                || (g.contains("status")
                    && (g.contains("closed") || g.contains("promote") || g.contains("loop")))
        }
        "resume_null_delta" => {
            g.contains("resume")
                || g.contains("null-delta")
                || g.contains("null delta")
                || g.contains("evolve")
                || g.contains("since=h(s)")
                || g.contains("never_reland")
        }
        // AGENT-3705: New≡Inject(H_file) — Full playbook after roundtrip+evolve gates.
        "greenfield_inject" => greenfield_intent(&g),
        // AGENT-3707: NonAst media adapter — keyword match; does not steal Job A
        // (requires media-specific wording, not bare path::name edit).
        "non_ast_adapt" => non_ast_intent(&g),
        // AGENT-3708: scheduled E∞ soak — never auto-match known symbols (Job A).
        "scheduled_e_infinity_soak" => !known && soak_intent,
        // AGENT-3709: Verify-on-apply — keyword match; does not steal Job A.
        "verify_on_apply" => {
            g.contains("verify on apply")
                || g.contains("verify_on_apply")
                || g.contains("verify bundle")
                || g.contains("fail-closed verify")
                || g.contains("fail closed verify")
                || (g.contains("verify") && g.contains("apply") && !known)
        }
        // AGENT-3710: L5 — specific keywords only (not bare "promote").
        "l5_promote_human" => {
            g.contains("l5 promote")
                || g.contains("l5_promote")
                || g.contains("human_unlock_3710")
                || g.contains("promote_ready")
                || g.contains("poa merge")
                || g.contains("human merge promote")
        }
        // AGENT-3715 / Fluency: K_core Mut — kind tokens or explicit template wording.
        // Does not match Job A "edit path::name" or "parameterize SQL helper".
        "mutate_via_template" => mutate_template_intent(&g),
        // Remaining stubs never auto-match.
        _ => false,
    }
}

/// \(O(|P|)\) exact argmin of \(\hat J\) over initiation-matching playbooks.
fn select_playbook<'a>(
    goal: &MissionGoal,
    path: &Option<String>,
    name: &Option<String>,
) -> Result<(&'a Playbook, QHonesty), &'static str> {
    if let Some(forced) = goal.force_playbook.as_deref() {
        let id = forced.trim();
        return PLAYBOOKS
            .iter()
            .find(|p| p.id == id)
            .map(|p| (p, QHonesty::default()))
            .ok_or("unknown_force_playbook");
    }
    let mut matching: Vec<&'a Playbook> = Vec::new();
    // Linear scan — |P|≤32.
    for p in PLAYBOOKS {
        if p.maturity != PlaybookMaturity::Full {
            continue;
        }
        if !initiation_matches(p, goal, path, name) {
            continue;
        }
        matching.push(p);
    }
    // Fallback: known symbol always wins locate_edit even if wording is sparse.
    if matching.is_empty() && path.is_some() && name.is_some() {
        if let Some(p) = PLAYBOOKS
            .iter()
            .find(|p| p.id == "locate_edit_known_symbol")
        {
            matching.push(p);
        }
    }
    if matching.is_empty() {
        return Err("no_matching_playbook");
    }
    let pairs: Vec<(&'static str, f64)> =
        matching.iter().map(|p| (p.id, playbook_j_hat(p))).collect();
    let state =
        mission_q::state_flags_from_goal(&goal.goal, path, name, goal.force_playbook.is_some());
    let root = Path::new(".");
    let (idx, honesty) = mission_q::select_with_q_tiebreak(&pairs, &state, root);
    Ok((matching[idx], honesty))
}

fn build_steps(body: &[MissionStep]) -> Vec<MissionStep> {
    let mut out = Vec::with_capacity(body.len() + 2);
    out.push(MissionStep::Init);
    out.extend_from_slice(body);
    out.push(MissionStep::Done);
    out
}

fn emit_calls_for(
    p: &Playbook,
    path: &Option<String>,
    name: &Option<String>,
    world_id: Option<&str>,
    goal_text: &str,
) -> Vec<ToolCall> {
    let wid = world_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("mission-3702");
    match p.id {
        "locate_edit_known_symbol" => {
            let path = path
                .as_deref()
                .unwrap_or("crates/symbotree-daemon/src/allowlist.rs");
            let name = name.as_deref().unwrap_or("from_names");
            vec![
                ToolCall {
                    tool: "query_ast_node".into(),
                    arguments: json!({ "path": path, "name": name }),
                },
                ToolCall {
                    tool: "pack_context".into(),
                    arguments: json!({
                        "mode": "edit",
                        "path": path,
                        "hash": "<H_node_from_query>",
                        "node_id": "<node_id_from_query>",
                    }),
                },
            ]
        }
        "locate_known_symbol" => {
            let path = path
                .as_deref()
                .unwrap_or("crates/symbotree-daemon/src/allowlist.rs");
            let name = name.as_deref().unwrap_or("from_names");
            let mut calls = vec![ToolCall {
                tool: "query_ast_node".into(),
                arguments: json!({ "path": path, "name": name }),
            }];
            // Comprehend+known: R1 pack after locate. Loc-only stays 1-call.
            if comprehend_intent(&goal_text.to_ascii_lowercase()) {
                calls.push(ToolCall {
                    tool: "pack_context".into(),
                    arguments: json!({
                        "mode": "comprehend",
                        "path": path,
                    }),
                });
            }
            calls
        }
        "comprehend_known_file" => {
            let path = path.as_deref().unwrap_or("crates/symbotree-daemon/src/mission_compiler.rs");
            vec![ToolCall {
                tool: "pack_context".into(),
                arguments: json!({
                    "mode": "comprehend",
                    "path": path,
                }),
            }]
        }
        "explore_unknown_crate" => vec![
            ToolCall {
                tool: "pack_context".into(),
                arguments: json!({
                    "mode": "land",
                    "budget_tokens": 3600,
                    "world_id": wid,
                }),
            },
            ToolCall {
                tool: "pack_context".into(),
                arguments: json!({
                    "mode": "roam",
                    "world_id": wid,
                    "focus": ["<source_FILE_not_directory>"],
                }),
            },
        ],
        "heavy_roam_explore" => vec![
            ToolCall {
                tool: "pack_context".into(),
                arguments: json!({
                    "mode": "land",
                    "budget_tokens": 3600,
                    "world_id": wid,
                }),
            },
            ToolCall {
                tool: "pack_context".into(),
                arguments: json!({
                    "mode": "roam",
                    "world_id": wid,
                    "focus": ["crates/symbotree-daemon/src/world.rs"],
                }),
            },
        ],
        "sast_known_file" => {
            let path = path.as_deref().unwrap_or("<known_file.rs>");
            vec![ToolCall {
                tool: "run_sast_scan".into(),
                arguments: json!({ "path": path }),
            }]
        }
        "heal_queue_drain" => vec![ToolCall {
            tool: "list_heal_queue".into(),
            arguments: json!({}),
        }],
        "heal_sast_known_file" => {
            let path = path.as_deref().unwrap_or("<known_file.rs>");
            vec![
                ToolCall {
                    tool: "list_heal_queue".into(),
                    arguments: json!({}),
                },
                ToolCall {
                    tool: "run_sast_scan".into(),
                    arguments: json!({ "path": path }),
                },
            ]
        }
        "world_navigate" => vec![
            ToolCall {
                tool: "pack_context".into(),
                arguments: json!({
                    "mode": "land",
                    "budget_tokens": 3600,
                    "world_id": wid,
                }),
            },
            ToolCall {
                tool: "pack_context".into(),
                arguments: json!({
                    "mode": "roam",
                    "world_id": wid,
                    "focus": ["<source_FILE>"],
                }),
            },
            ToolCall {
                tool: "pack_context".into(),
                arguments: json!({
                    "mode": "travel",
                    "world_id": wid,
                    "from": "<from>",
                    "to": "<to>",
                    "policy": "fast",
                }),
            },
            ToolCall {
                tool: "pack_context".into(),
                arguments: json!({
                    "mode": "probe",
                    "world_id": wid,
                    "from": "<from>",
                    "to": "<to>",
                    "k": 1,
                }),
            },
        ],
        "closed_loop_status" => vec![
            ToolCall {
                tool: "list_promote_status".into(),
                arguments: json!({}),
            },
            ToolCall {
                tool: "run_closed_loop".into(),
                arguments: json!({ "dry_run": true }),
            },
        ],
        "resume_null_delta" => vec![ToolCall {
            tool: "pack_context".into(),
            arguments: json!({
                "mode": "evolve",
                "world_id": wid,
                "since": "H(S)",
            }),
        }],
        "mutate_via_template" => {
            let path = path.as_deref().unwrap_or("samples/intent/raw_sql.rs");
            let name = name.as_deref().unwrap_or("RawSQLExecution");
            let kind = k_core_kind_from_goal(goal_text).unwrap_or("parameterized_query");
            vec![
                ToolCall {
                    tool: "query_ast_node".into(),
                    arguments: json!({ "path": path, "name": name }),
                },
                ToolCall {
                    tool: "pack_context".into(),
                    arguments: json!({
                        "mode": "edit",
                        "path": path,
                        "hash": "<H_node_from_query>",
                        "node_id": "<node_id_from_query>",
                    }),
                },
                ToolCall {
                    tool: "execute_ast_surgery".into(),
                    arguments: json!({
                        "path": path,
                        "target_name": name,
                        "replacement_kind": kind,
                        "dry_run": true,
                        "note": "AGENT-3715 Fluency K_core Mut; dry_run never writes; apply only after verify_passed. Prefer this rail when kind exists — novel_splice is the slow path."
                    }),
                },
            ]
        }
        "greenfield_inject" => {
            let path = path
                .as_deref()
                .unwrap_or(".symbotree/fixtures/agent-3705/new_mod.rs");
            vec![
                ToolCall {
                    tool: "execute_ast_surgery".into(),
                    arguments: json!({
                        "path": path,
                        "target_name": "FileRoot",
                        "replacement_kind": "empty_module",
                        "dry_run": true,
                        "note": "AGENT-3705 New≡Inject(H_file); pass apply=true after dry_run"
                    }),
                },
                ToolCall {
                    tool: "query_ast_node".into(),
                    arguments: json!({
                        "path": path,
                        "name": "greenfield_anchor",
                    }),
                },
                ToolCall {
                    tool: "pack_context".into(),
                    arguments: json!({
                        "mode": "edit",
                        "path": path,
                        "hash": "<H_node_from_query>",
                        "node_id": "<node_id_from_query>",
                    }),
                },
                ToolCall {
                    tool: "pack_context".into(),
                    arguments: json!({
                        "mode": "evolve",
                        "world_id": wid,
                        "since": "H(S)",
                        "focus": [path],
                    }),
                },
            ]
        }
        "novel_splice" => {
            let path = path
                .as_deref()
                .unwrap_or("samples/intent/ast_splice_fixture.rs");
            let name = name.as_deref().unwrap_or("splice_target");
            vec![
                ToolCall {
                    tool: "query_ast_node".into(),
                    arguments: json!({ "path": path, "name": name }),
                },
                ToolCall {
                    tool: "execute_ast_surgery".into(),
                    arguments: json!({
                        "path": path,
                        "target_name": name,
                        "replacement_kind": "ast_splice_v1",
                        "dry_run": true,
                        "smt_gate": true,
                        "splice_ir": {
                            "schema": "ast_splice_v1",
                            "language": "rust",
                            "plan": "block_wrap",
                            "cst_kinds": ["block", "expr"]
                        },
                        "note": "AGENT-3706 novel rail; Prefer K_core template when kind exists (RawSQL→parameterized_query). Deny⇒rollback applied=0."
                    }),
                },
            ]
        }
        "non_ast_adapt" => {
            let path = path
                .as_deref()
                .unwrap_or("samples/intent/media_adapter_fixture.json");
            vec![ToolCall {
                tool: "execute_ast_surgery".into(),
                arguments: json!({
                    "path": path,
                    "replacement_kind": "media_adapter_v1",
                    "dry_run": true,
                    "media_patch": {
                        "schema": "media_adapter_v1",
                        "media": "json",
                        "ops": [{"op": "replace", "path": "/version", "value": 2}],
                        "schema_required": ["name", "version"]
                    },
                    "note": "AGENT-3707 NonAst rail; refuse lockfiles; prefer AST Mut for .rs/.py; no freeform dump"
                }),
            }]
        }
        "scheduled_e_infinity_soak" => {
            // Land once, then ≤7 force-unseen roam turns (total ≤8 soak turns).
            // Agents stop early when e_infinity.meets_floor or soak_aborted_overload.
            let mut calls = vec![ToolCall {
                tool: "pack_context".into(),
                arguments: json!({
                    "mode": "land",
                    "budget_tokens": 3600,
                    "world_id": wid,
                }),
            }];
            for _ in 0..7 {
                calls.push(ToolCall {
                    tool: "pack_context".into(),
                    arguments: json!({
                        "mode": "roam",
                        "world_id": wid,
                        "focus": [crate::e_infinity_cov::SOAK_FORCE_UNSEEN_FOCUS],
                        "note": "AGENT-3708: stop early if e_infinity.meets_floor or soak_aborted_overload; never fake floor"
                    }),
                });
            }
            calls
        }
        "verify_on_apply" => {
            let path = path.as_deref().unwrap_or("samples/intent/raw_sql.rs");
            let name = name.as_deref().unwrap_or("RawSQLExecution");
            vec![
                ToolCall {
                    tool: "query_ast_node".into(),
                    arguments: json!({ "path": path, "name": name }),
                },
                ToolCall {
                    tool: "execute_ast_surgery".into(),
                    arguments: json!({
                        "path": path,
                        "target_name": name,
                        "replacement_kind": "parameterized_query",
                        "dry_run": true,
                        "note": "AGENT-3709: Verify bundle before durable apply; dry_run never writes; Verify-fail/timeout ⇒ applied=0 persisted=false escape=0 (fail-closed). Pass apply=true only after verify_passed."
                    }),
                },
            ]
        }
        "l5_promote_human" => vec![
            ToolCall {
                tool: "list_promote_status".into(),
                arguments: json!({}),
            },
            ToolCall {
                tool: "run_closed_loop".into(),
                arguments: json!({
                    "dry_run": true,
                    "demo": true,
                    "note": "AGENT-3710: unlock-gated L5; dry_run never sets promote_ready; apply only after Verify + human_unlock_3710_l5; never auto-merge main"
                }),
            },
        ],
        _ => Vec::new(),
    }
}

fn calls_emit_land(calls: &[ToolCall]) -> bool {
    calls.iter().any(|c| {
        c.tool == "pack_context"
            && c.arguments
                .get("mode")
                .and_then(|m| m.as_str())
                .is_some_and(|m| m == "land")
    })
}

fn blank_goal_refuse() -> MissionReply {
    MissionReply {
        ok: false,
        ticket: MISSION_TICKET,
        playbook_id: None,
        next_calls: vec![],
        j_estimate: None,
        stop_when: None,
        recovery_hint: json!({
            "action": "provide_nonblank_goal",
            "next_call": {
                "note": "Pass a non-empty goal string and/or path+name. Do not treat opaque -32000 as the contract — refuse_code=goal_blank.",
                "tool": "mission_compiler",
            }
        }),
        refuse_if: vec!["blank_or_whitespace_goal"],
        refuse_code: Some("goal_blank"),
        mission_steps: vec![MissionStep::Init],
        mcp_tools_new: 0,
        maturity_sha256_pin: MATURITY_SHA256_PIN,
        weight_source: weight_source_pin(),
        land_emitted: false,
        known_symbol: false,
        playbook_maturity: "n/a",
        select_complexity: "O(|P|), |P|<=32",
        q: QHonesty::default(),
    }
}

/// Compile a mission: select playbook + emit next_calls / J_estimate / stop_when.
pub fn compile_mission(goal: &MissionGoal) -> MissionReply {
    if goal.goal.trim().is_empty()
        && goal
            .path
            .as_ref()
            .map(|p| p.trim().is_empty())
            .unwrap_or(true)
        && goal
            .name
            .as_ref()
            .map(|n| n.trim().is_empty())
            .unwrap_or(true)
        && goal.force_playbook.is_none()
    {
        return blank_goal_refuse();
    }

    let (path, name) = resolve_known_symbol(goal);
    let known = path.is_some() && name.is_some();

    let (selected, q_honesty) = match select_playbook(goal, &path, &name) {
        Ok(pair) => pair,
        Err("unknown_force_playbook") => {
            return MissionReply {
                ok: false,
                ticket: MISSION_TICKET,
                playbook_id: None,
                next_calls: vec![],
                j_estimate: None,
                stop_when: None,
                recovery_hint: json!({
                    "action": "use_known_playbook_id",
                    "next_call": {
                        "note": "force_playbook must be one of PLAYBOOKS ids",
                        "catalog": PLAYBOOKS.iter().map(|p| p.id).collect::<Vec<_>>(),
                    }
                }),
                refuse_if: vec!["unknown_force_playbook"],
                refuse_code: Some("unknown_force_playbook"),
                mission_steps: vec![MissionStep::Init],
                mcp_tools_new: 0,
                maturity_sha256_pin: MATURITY_SHA256_PIN,
                weight_source: weight_source_pin(),
                land_emitted: false,
                known_symbol: known,
                playbook_maturity: "n/a",
                select_complexity: "O(|P|), |P|<=32",
                q: QHonesty::default(),
            };
        }
        Err(_) => {
            return MissionReply {
                ok: false,
                ticket: MISSION_TICKET,
                playbook_id: None,
                next_calls: vec![],
                j_estimate: None,
                stop_when: None,
                recovery_hint: json!({
                    "action": "narrow_goal_or_force_playbook",
                    "next_call": {
                        "note": "Add path::name for known-symbol, explore/understand/explain/sast/navigate/status keywords, or force_playbook",
                        "tool": "mission_compiler",
                    }
                }),
                refuse_if: vec!["no_matching_playbook"],
                refuse_code: Some("no_matching_playbook"),
                mission_steps: vec![MissionStep::Init],
                mcp_tools_new: 0,
                maturity_sha256_pin: MATURITY_SHA256_PIN,
                weight_source: weight_source_pin(),
                land_emitted: false,
                known_symbol: known,
                playbook_maturity: "n/a",
                select_complexity: "O(|P|), |P|<=32",
                q: QHonesty::default(),
            };
        }
    };

    if selected.maturity == PlaybookMaturity::StubNotYet {
        return MissionReply {
            ok: false,
            ticket: MISSION_TICKET,
            playbook_id: Some(selected.id),
            next_calls: vec![],
            j_estimate: None,
            stop_when: Some(selected.stop_when),
            recovery_hint: json!({
                "action": "wait_for_owner_ticket",
                "next_call": {
                    "note": "Playbook is stub_not_yet — AGENT-3704..3709 own Mut/New/Verify atoms. Use a Full Phase-0 playbook.",
                    "playbook_id": selected.id,
                }
            }),
            refuse_if: selected.refuse_if.to_vec(),
            refuse_code: Some("playbook_stub_not_yet"),
            mission_steps: build_steps(selected.body_steps),
            mcp_tools_new: 0,
            maturity_sha256_pin: MATURITY_SHA256_PIN,
            weight_source: weight_source_pin(),
            land_emitted: false,
            known_symbol: known,
            playbook_maturity: "stub_not_yet",
            select_complexity: "O(|P|), |P|<=32",
            q: q_honesty.clone(),
        };
    }

    // HARD RULE: known (path,name) defaults to locate_edit (never NAV/land-first).
    // Loc-only / comprehend-known (`locate_known_symbol`) may keep selection;
    // force_playbook may override to a non-land playbook; land on known = hard fail.
    let forced = goal.force_playbook.is_some();
    let effective = if known && !forced {
        if keep_selected_on_known(selected.id) {
            selected
        } else {
            PLAYBOOKS
                .iter()
                .find(|p| p.id == "locate_edit_known_symbol")
                .unwrap_or(selected)
        }
    } else {
        selected
    };

    let mut steps = build_steps(effective.body_steps);
    // Strip NAV when known symbol on the default R3 path (defense in depth).
    if known
        && (effective.id == "locate_edit_known_symbol" || effective.id == "locate_known_symbol")
    {
        steps.retain(|s| *s != MissionStep::Nav);
        if effective.id == "locate_edit_known_symbol" && !steps.contains(&MissionStep::Loc) {
            steps = build_steps(&[MissionStep::Loc, MissionStep::Read]);
        }
    }

    let next_calls = emit_calls_for(
        effective,
        &path,
        &name,
        goal.world_id.as_deref(),
        &goal.goal,
    );
    let land_emitted = calls_emit_land(&next_calls);

    // Hard fail class: land on known symbol is a ΔJ ≥ +1154 regression.
    if known && land_emitted {
        let j_opt = optimal_cost(Job::LocateEditKnownSymbol).j();
        let j_land = j_opt + LAND_ON_KNOWN_DELTA_J_FLOOR;
        return MissionReply {
            ok: false,
            ticket: MISSION_TICKET,
            playbook_id: Some(effective.id),
            next_calls: vec![],
            j_estimate: Some(j_land),
            stop_when: None,
            recovery_hint: json!({
                "action": "use_r3_query_edit",
                "next_call": {
                    "tool": "query_ast_node",
                    "arguments": {
                        "path": path,
                        "name": name,
                    }
                },
                "delta_j_floor": LAND_ON_KNOWN_DELTA_J_FLOOR,
            }),
            refuse_if: vec!["land_on_known_symbol"],
            refuse_code: Some("land_on_known_symbol"),
            mission_steps: steps,
            mcp_tools_new: 0,
            maturity_sha256_pin: MATURITY_SHA256_PIN,
            weight_source: weight_source_pin(),
            land_emitted: true,
            known_symbol: true,
            playbook_maturity: "full",
            select_complexity: "O(|P|), |P|<=32",
            q: q_honesty.clone(),
        };
    }

    let j_hat = playbook_j_hat(effective);
    let j_estimate = if j_hat.is_finite() { Some(j_hat) } else { None };

    MissionReply {
        ok: true,
        ticket: MISSION_TICKET,
        playbook_id: Some(effective.id),
        next_calls,
        j_estimate,
        stop_when: Some(effective.stop_when),
        recovery_hint: json!({
            "action": "follow_next_calls_in_order",
            "note": "Consume next_calls[] sequentially; on clamped=true narrow; on context_loss=true lower threshold.",
        }),
        refuse_if: effective.refuse_if.to_vec(),
        refuse_code: None,
        mission_steps: steps,
        mcp_tools_new: 0,
        maturity_sha256_pin: MATURITY_SHA256_PIN,
        weight_source: weight_source_pin(),
        land_emitted,
        known_symbol: known,
        playbook_maturity: "full",
        select_complexity: "O(|P|), |P|<=32",
        q: q_honesty.clone(),
    }
}

// --- Unlock / MCP refuse path (tool NOT registered by default) ---------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UnlockStatus {
    Absent { reason: &'static str },
    Present { source: &'static str },
}

impl UnlockStatus {
    pub fn is_present(&self) -> bool {
        matches!(self, UnlockStatus::Present { .. })
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            UnlockStatus::Absent { .. } => "absent",
            UnlockStatus::Present { .. } => "present",
        }
    }
}

pub fn resolve_unlock(root: &Path) -> UnlockStatus {
    if std::env::var(UNLOCK_ENV)
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("granted"))
        .unwrap_or(false)
    {
        return UnlockStatus::Present { source: "env" };
    }
    let art = root.join(UNLOCK_ARTIFACT_REL);
    if art.is_file() {
        if let Ok(text) = std::fs::read_to_string(&art) {
            if text.contains(UNLOCK_ID)
                && (text.contains("\"granted\"") || text.contains("\"status\":\"granted\""))
            {
                return UnlockStatus::Present { source: "artifact" };
            }
        }
        return UnlockStatus::Absent {
            reason: "artifact_present_but_not_granted",
        };
    }
    UnlockStatus::Absent {
        reason: "unlock_absent",
    }
}

/// MCP `mission` dispatch refuse when unlock absent (tool not in catalog).
pub fn mcp_mission_refuse(root: &Path) -> Value {
    let unlock = resolve_unlock(root);
    if unlock.is_present() {
        // Unlock present still does not auto-register the tool in this ticket —
        // document that registration is a separate human change.
        return tool_refuse(
            "mission",
            "mission_mcp_not_registered",
            MISSION_TICKET,
            "Unlock present but AGENT-3702 keeps mcp_tools_new=0: use library/bin/orchestrator/skill. MCP registration is a follow-up human change under the unlock.",
            json!({
                "action": "use_library_or_bin",
                "next_call": {
                    "tool": "symbotree-mission-compiler",
                    "note": "compile_mission / bin compile — not MCP",
                }
            }),
            Map::from_iter([
                ("unlock_id".into(), json!(UNLOCK_ID)),
                ("unlock_present".into(), json!(true)),
                ("mcp_tools_new".into(), json!(0)),
            ]),
        );
    }
    tool_refuse(
        "mission",
        "mission_mcp_locked",
        MISSION_TICKET,
        "MCP tool `mission` is locked: unlock human_unlock_3702_mcp_mission absent. Use Rust library / symbotree-mission-compiler bin / Python orchestrator / Cursor skill. Do not invent an MCP tool.",
        json!({
            "action": "use_orchestrator_or_skill",
            "next_call": {
                "tool": "mission_compiler",
                "note": "compile_mission(goal) via library/bin; follow next_calls[]",
            },
            "unlock_id": UNLOCK_ID,
            "unlock_artifact": UNLOCK_ARTIFACT_REL,
            "unlock_env": UNLOCK_ENV,
        }),
        Map::from_iter([
            ("unlock_present".into(), json!(false)),
            (
                "unlock_status".into(),
                json!(match &unlock {
                    UnlockStatus::Absent { reason } => *reason,
                    UnlockStatus::Present { source } => *source,
                }),
            ),
        ]),
    )
}

/// Honesty: `mission` must not appear on autonomy-edge; default catalog has no mission tool.
pub fn mission_off_autonomy_edge() -> bool {
    !ToolAllowlist::autonomy_edge().allows("mission")
}

/// Scripted Phase-0 eval metrics (land-skip, first-call optimal, follow-rate).
#[derive(Clone, Debug, Serialize)]
pub struct ScriptedEvalReport {
    pub fixture_count: usize,
    pub land_skip_rate: f64,
    pub first_call_optimal_rate: f64,
    pub follow_rate: f64,
    pub known_symbol_j_equals_bare_query_edit: bool,
    pub bare_query_edit_j: f64,
    pub mcp_tools_new: u32,
    pub gate_pass: bool,
}

struct Fixture {
    goal: MissionGoal,
    expect_playbook: &'static str,
    expect_first_tool: &'static str,
    expect_no_land: bool,
    expect_sequence: &'static [&'static str],
}

fn phase0_fixtures() -> Vec<Fixture> {
    vec![
        Fixture {
            goal: MissionGoal {
                goal: "edit allowlist.rs::from_names".into(),
                ..Default::default()
            },
            expect_playbook: "locate_edit_known_symbol",
            expect_first_tool: "query_ast_node",
            expect_no_land: true,
            expect_sequence: &["query_ast_node", "pack_context"],
        },
        Fixture {
            goal: MissionGoal {
                goal: "edit crates/symbotree-daemon/src/allowlist.rs::from_names".into(),
                path: Some("crates/symbotree-daemon/src/allowlist.rs".into()),
                name: Some("from_names".into()),
                ..Default::default()
            },
            expect_playbook: "locate_edit_known_symbol",
            expect_first_tool: "query_ast_node",
            expect_no_land: true,
            expect_sequence: &["query_ast_node", "pack_context"],
        },
        Fixture {
            goal: MissionGoal {
                goal: "explore unknown crate atlas".into(),
                ..Default::default()
            },
            expect_playbook: "explore_unknown_crate",
            expect_first_tool: "pack_context",
            expect_no_land: false,
            expect_sequence: &["pack_context", "pack_context"],
        },
        Fixture {
            goal: MissionGoal {
                goal: "run sast scan on known file".into(),
                path: Some("samples/intent/raw_sql.c".into()),
                ..Default::default()
            },
            expect_playbook: "sast_known_file",
            expect_first_tool: "run_sast_scan",
            expect_no_land: true,
            expect_sequence: &["run_sast_scan"],
        },
        Fixture {
            goal: MissionGoal {
                goal: "drain heal queue".into(),
                ..Default::default()
            },
            expect_playbook: "heal_queue_drain",
            expect_first_tool: "list_heal_queue",
            expect_no_land: true,
            expect_sequence: &["list_heal_queue"],
        },
        Fixture {
            goal: MissionGoal {
                goal: "heal and sast known file".into(),
                path: Some("samples/intent/raw_sql.c".into()),
                ..Default::default()
            },
            expect_playbook: "heal_sast_known_file",
            expect_first_tool: "list_heal_queue",
            expect_no_land: true,
            expect_sequence: &["list_heal_queue", "run_sast_scan"],
        },
        Fixture {
            goal: MissionGoal {
                goal: "resume null-delta evolve since H(S)".into(),
                ..Default::default()
            },
            expect_playbook: "resume_null_delta",
            expect_first_tool: "pack_context",
            expect_no_land: true,
            expect_sequence: &["pack_context"],
        },
        Fixture {
            goal: MissionGoal {
                goal: "locate symbol allowlist.rs::from_names".into(),
                ..Default::default()
            },
            expect_playbook: "locate_known_symbol",
            expect_first_tool: "query_ast_node",
            expect_no_land: true,
            expect_sequence: &["query_ast_node"],
        },
        Fixture {
            goal: MissionGoal {
                goal: "navigate travel probe to continent".into(),
                ..Default::default()
            },
            expect_playbook: "world_navigate",
            expect_first_tool: "pack_context",
            expect_no_land: false,
            expect_sequence: &[
                "pack_context",
                "pack_context",
                "pack_context",
                "pack_context",
            ],
        },
        Fixture {
            goal: MissionGoal {
                goal: "closed-loop promote status".into(),
                ..Default::default()
            },
            expect_playbook: "closed_loop_status",
            expect_first_tool: "list_promote_status",
            expect_no_land: true,
            expect_sequence: &["list_promote_status", "run_closed_loop"],
        },
        Fixture {
            goal: MissionGoal {
                goal: "parameterize SQL helper".into(),
                path: Some(".symbotree/fixtures/raw_sql.c".into()),
                name: Some("execute_query".into()),
                ..Default::default()
            },
            expect_playbook: "locate_edit_known_symbol",
            expect_first_tool: "query_ast_node",
            expect_no_land: true,
            expect_sequence: &["query_ast_node", "pack_context"],
        },
        Fixture {
            goal: MissionGoal {
                goal: "mutate via template parameterized_query".into(),
                force_playbook: Some("mutate_via_template".into()),
                ..Default::default()
            },
            expect_playbook: "mutate_via_template",
            expect_first_tool: "query_ast_node",
            expect_no_land: true,
            expect_sequence: &["query_ast_node", "pack_context", "execute_ast_surgery"],
        },
        Fixture {
            goal: MissionGoal {
                goal: "How does the mission compiler SelectPlaybook work".into(),
                ..Default::default()
            },
            expect_playbook: "explore_unknown_crate",
            expect_first_tool: "pack_context",
            expect_no_land: false,
            expect_sequence: &["pack_context", "pack_context"],
        },
        Fixture {
            goal: MissionGoal {
                goal: "Understand the fluency feature including parameterized_query".into(),
                ..Default::default()
            },
            expect_playbook: "explore_unknown_crate",
            expect_first_tool: "pack_context",
            expect_no_land: false,
            expect_sequence: &["pack_context", "pack_context"],
        },
        Fixture {
            goal: MissionGoal {
                goal: "understand allowlist.rs::from_names".into(),
                ..Default::default()
            },
            expect_playbook: "locate_known_symbol",
            expect_first_tool: "query_ast_node",
            expect_no_land: true,
            expect_sequence: &["query_ast_node", "pack_context"],
        },
        Fixture {
            goal: MissionGoal {
                goal: "how does crates/symbotree-daemon/src/allowlist.rs::from_names work".into(),
                ..Default::default()
            },
            expect_playbook: "locate_known_symbol",
            expect_first_tool: "query_ast_node",
            expect_no_land: true,
            expect_sequence: &["query_ast_node", "pack_context"],
        },
        Fixture {
            goal: MissionGoal {
                goal: "Can we improve the fluency feature in symbotree".into(),
                ..Default::default()
            },
            expect_playbook: "explore_unknown_crate",
            expect_first_tool: "pack_context",
            expect_no_land: false,
            expect_sequence: &["pack_context", "pack_context"],
        },
        Fixture {
            goal: MissionGoal {
                goal: "how does crates/symbotree-daemon/src/mission_compiler.rs work".into(),
                ..Default::default()
            },
            expect_playbook: "comprehend_known_file",
            expect_first_tool: "pack_context",
            expect_no_land: true,
            expect_sequence: &["pack_context"],
        },
        Fixture {
            goal: MissionGoal {
                goal: "read allowlist.rs::from_names".into(),
                ..Default::default()
            },
            expect_playbook: "locate_known_symbol",
            expect_first_tool: "query_ast_node",
            expect_no_land: true,
            expect_sequence: &["query_ast_node", "pack_context"],
        },
    ]
}

pub fn run_scripted_eval() -> ScriptedEvalReport {
    let fixtures = phase0_fixtures();
    let mut land_skip_ok = 0usize;
    let mut land_skip_n = 0usize;
    let mut first_ok = 0usize;
    let mut first_n = 0usize;
    let mut follow_ok = 0usize;
    let mut follow_n = 0usize;

    for f in &fixtures {
        let reply = compile_mission(&f.goal);
        let known = reply.known_symbol;

        if f.expect_no_land || known {
            land_skip_n += 1;
            if !reply.land_emitted {
                land_skip_ok += 1;
            }
        }

        if !f.expect_first_tool.is_empty() {
            first_n += 1;
            let first = reply
                .next_calls
                .first()
                .map(|c| c.tool.as_str())
                .unwrap_or("");
            if reply.ok
                && first == f.expect_first_tool
                && reply.playbook_id == Some(f.expect_playbook)
            {
                first_ok += 1;
            } else if !reply.ok
                && f.expect_sequence.is_empty()
                && reply.playbook_id == Some(f.expect_playbook)
            {
                // stub force path: first-call N/A but playbook id correct — count as optimal refuse
                first_ok += 1;
            }
        }

        // Follow-rate: emitted next_calls match expected tool sequence prefix.
        if !f.expect_sequence.is_empty() && reply.ok {
            follow_n += 1;
            let got: Vec<&str> = reply.next_calls.iter().map(|c| c.tool.as_str()).collect();
            if got.len() == f.expect_sequence.len()
                && got
                    .iter()
                    .zip(f.expect_sequence.iter())
                    .all(|(a, b)| a == b)
            {
                // Job A: known-symbol *edit* must pack mode=edit.
                // Locate-only (`locate symbol`) is a 1-call sequence.
                // Comprehend+known packs mode=comprehend (never edit, never land).
                let mode_ok = if known
                    && reply.playbook_id == Some("locate_edit_known_symbol")
                {
                    reply.next_calls.get(1).is_some_and(|c| {
                        c.tool == "pack_context"
                            && c.arguments.get("mode").and_then(|m| m.as_str()) == Some("edit")
                    })
                } else if known && reply.playbook_id == Some("locate_known_symbol") {
                    let packs: Vec<&ToolCall> = reply
                        .next_calls
                        .iter()
                        .filter(|c| c.tool == "pack_context")
                        .collect();
                    packs.iter().all(|c| {
                        c.arguments.get("mode").and_then(|m| m.as_str()) == Some("comprehend")
                    })
                } else {
                    true
                };
                if mode_ok {
                    follow_ok += 1;
                }
            }
        }
    }

    let bare_j = optimal_cost(Job::LocateEditKnownSymbol).j();
    let known_reply = compile_mission(&MissionGoal {
        goal: "edit allowlist.rs::from_names".into(),
        ..Default::default()
    });
    let known_symbol_j_equals =
        known_reply.ok && known_reply.j_estimate == Some(bare_j) && !known_reply.land_emitted;

    let land_skip_rate = if land_skip_n == 0 {
        1.0
    } else {
        land_skip_ok as f64 / land_skip_n as f64
    };
    let first_call_optimal_rate = if first_n == 0 {
        1.0
    } else {
        first_ok as f64 / first_n as f64
    };
    let follow_rate = if follow_n == 0 {
        1.0
    } else {
        follow_ok as f64 / follow_n as f64
    };

    let gate_pass = land_skip_rate >= 1.0
        && first_call_optimal_rate >= 0.95
        && follow_rate >= 0.95
        && known_symbol_j_equals;

    ScriptedEvalReport {
        fixture_count: fixtures.len(),
        land_skip_rate,
        first_call_optimal_rate,
        follow_rate,
        known_symbol_j_equals_bare_query_edit: known_symbol_j_equals,
        bare_query_edit_j: bare_j,
        mcp_tools_new: 0,
        gate_pass,
    }
}

pub fn ci_gate_report(root: &Path) -> Value {
    let unlock = resolve_unlock(root);
    let eval = run_scripted_eval();
    let harness = harness_optimal_beats_naive();
    let blank = compile_mission(&MissionGoal {
        goal: "   ".into(),
        ..Default::default()
    });
    let force = compile_mission(&MissionGoal {
        goal: "anything".into(),
        force_playbook: Some("closed_loop_status".into()),
        ..Default::default()
    });
    let harness_ok = harness.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
    json!({
        "ticket": MISSION_TICKET,
        "epic": MISSION_EPIC,
        "compiler_origin": MISSION_COMPILER_ORIGIN,
        "ok": eval.gate_pass
            && harness_ok
            && blank.refuse_code == Some("goal_blank")
            && force.ok
            && force.playbook_id == Some("closed_loop_status")
            && mission_off_autonomy_edge()
            && !unlock.is_present(), // CI default: unlock absent
        "scripted_eval": eval,
        "harness_optimal_beats_naive": harness,
        "blank_goal_refuse_code": blank.refuse_code,
        "force_playbook_ok": force.ok,
        "force_playbook_id": force.playbook_id,
        "mcp_mission_refuse": mcp_mission_refuse(root),
        "mcp_tools_new": 0,
        "mission_on_edge": false,
        "mission_off_autonomy_edge": mission_off_autonomy_edge(),
        "unlock_id": UNLOCK_ID,
        "unlock_present": unlock.is_present(),
        "maturity_sha256_pin": MATURITY_SHA256_PIN,
        "weight_source": weight_source_pin(),
        "j_model": { "alpha": ALPHA, "beta": BETA, "gamma": GAMMA },
        "playbook_count": PLAYBOOKS.len(),
        "max_playbooks": MAX_PLAYBOOKS,
        "land_on_known_delta_j_floor": LAND_ON_KNOWN_DELTA_J_FLOOR,
        "stress_test": {
            "when_mission_worse_than_bare_query_edit": "If compiler prepended land/roam/comprehend on known (path,name) — ΔJ ≥ +1154 vs J_opt=220",
            "proof": "compile_mission(allowlist.rs::from_names).j_estimate == optimal_cost(LocateEditKnownSymbol).j() == 220; land_emitted=false",
            "median_gaming_vs_known_symbol": "Expanded DAG can keep suite median Γ≥2 while known-symbol land-prepend (ΔJ≥+1154) still fails harness known Γ≥6 / J≤J_naive/3 independently",
        },
    })
}

/// ΔJ if a buggy compiler emitted land before known-symbol edit.
pub fn land_on_known_regression_delta_j() -> f64 {
    // Compare land-first naive (Job A tables) vs R3 opt.
    let naive = crate::agent_tool_paths::naive_cost(Job::LocateEditKnownSymbol).j();
    let opt = optimal_cost(Job::LocateEditKnownSymbol).j();
    naive - opt
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_tool_paths::PathCost;
    use crate::mcp::mcp_tools;

    #[test]
    fn catalog_size_within_bound() {
        assert!(PLAYBOOKS.len() <= MAX_PLAYBOOKS);
        assert!(PLAYBOOKS.len() >= 5);
    }

    #[test]
    fn known_symbol_golden_allowlist_from_names() {
        let reply = compile_mission(&MissionGoal {
            goal: "edit allowlist.rs::from_names".into(),
            ..Default::default()
        });
        assert!(reply.ok);
        assert_eq!(reply.playbook_id, Some("locate_edit_known_symbol"));
        assert!(!reply.land_emitted);
        assert!(!reply.mission_steps.contains(&MissionStep::Nav));
        assert_eq!(reply.next_calls.len(), 2);
        assert_eq!(reply.next_calls[0].tool, "query_ast_node");
        assert_eq!(
            reply.next_calls[0]
                .arguments
                .get("name")
                .and_then(|v| v.as_str()),
            Some("from_names")
        );
        assert_eq!(reply.next_calls[1].tool, "pack_context");
        assert_eq!(
            reply.next_calls[1]
                .arguments
                .get("mode")
                .and_then(|v| v.as_str()),
            Some("edit")
        );
        assert_eq!(
            reply.j_estimate,
            Some(optimal_cost(Job::LocateEditKnownSymbol).j())
        );
        assert_eq!(reply.j_estimate, Some(220.0));
        assert_eq!(reply.mcp_tools_new, 0);
    }

    #[test]
    fn known_symbol_never_lands_even_if_explore_wording() {
        let reply = compile_mission(&MissionGoal {
            goal: "explore then edit allowlist.rs::from_names".into(),
            ..Default::default()
        });
        assert!(reply.ok);
        assert_eq!(reply.playbook_id, Some("locate_edit_known_symbol"));
        assert!(!reply.land_emitted);
        assert_eq!(reply.next_calls[0].tool, "query_ast_node");
    }

    #[test]
    fn blank_goal_structured_refuse() {
        let reply = compile_mission(&MissionGoal {
            goal: "  \t  ".into(),
            ..Default::default()
        });
        assert!(!reply.ok);
        assert_eq!(reply.refuse_code, Some("goal_blank"));
        assert!(reply.next_calls.is_empty());
    }

    #[test]
    fn force_playbook_override() {
        // Known symbol + force to a non-land playbook: override wins (still no land).
        let reply = compile_mission(&MissionGoal {
            goal: "edit allowlist.rs::from_names".into(),
            force_playbook: Some("closed_loop_status".into()),
            ..Default::default()
        });
        assert!(reply.ok);
        assert_eq!(reply.playbook_id, Some("closed_loop_status"));
        assert!(!reply.land_emitted);
        assert_eq!(reply.next_calls[0].tool, "list_promote_status");

        let reply2 = compile_mission(&MissionGoal {
            goal: "check status please".into(),
            force_playbook: Some("closed_loop_status".into()),
            ..Default::default()
        });
        assert!(reply2.ok);
        assert_eq!(reply2.playbook_id, Some("closed_loop_status"));
        assert_eq!(reply2.next_calls[0].tool, "list_promote_status");

        // Known symbol + force explore ⇒ would land ⇒ hard fail class.
        let bad = compile_mission(&MissionGoal {
            goal: "edit allowlist.rs::from_names".into(),
            force_playbook: Some("explore_unknown_crate".into()),
            ..Default::default()
        });
        assert!(!bad.ok);
        assert_eq!(bad.refuse_code, Some("land_on_known_symbol"));
        assert!(bad.land_emitted);
    }

    #[test]
    fn mutate_via_template_full_after_3715() {
        let reply = compile_mission(&MissionGoal {
            goal: "mutate via template parameterized_query".into(),
            force_playbook: Some("mutate_via_template".into()),
            ..Default::default()
        });
        assert!(reply.ok, "{:?}", reply.refuse_code);
        assert_eq!(reply.playbook_id, Some("mutate_via_template"));
        assert_eq!(reply.playbook_maturity, "full");
        assert_eq!(reply.j_estimate, Some(270.0));
        assert_eq!(reply.next_calls.len(), 3);
        assert_eq!(reply.next_calls[0].tool, "query_ast_node");
        assert_eq!(reply.next_calls[1].tool, "pack_context");
        assert_eq!(reply.next_calls[2].tool, "execute_ast_surgery");
        assert_eq!(
            reply.next_calls[2].arguments["replacement_kind"],
            "parameterized_query"
        );
        assert_eq!(reply.next_calls[2].arguments["dry_run"], true);
        assert!(!reply.land_emitted);
        assert_eq!(reply.mcp_tools_new, 0);

        // Auto-select on K_core kind without force_playbook.
        let auto = compile_mission(&MissionGoal {
            goal: "apply parameterized_query template".into(),
            ..Default::default()
        });
        assert!(auto.ok, "{:?}", auto.refuse_code);
        assert_eq!(auto.playbook_id, Some("mutate_via_template"));

        // Known path::name + kind keeps Mut (does not restore Job A).
        let known_mut = compile_mission(&MissionGoal {
            goal: "parameterized_query on samples/intent/raw_sql.rs::RawSQLExecution".into(),
            ..Default::default()
        });
        assert_eq!(known_mut.playbook_id, Some("mutate_via_template"));
        assert!(!known_mut.land_emitted);

        // Job A: bare edit path::name still locate_edit (Ĵ=220).
        let known = compile_mission(&MissionGoal {
            goal: "edit allowlist.rs::from_names".into(),
            ..Default::default()
        });
        assert_eq!(known.playbook_id, Some("locate_edit_known_symbol"));
        assert_eq!(known.j_estimate, Some(220.0));

        // "parameterize SQL helper" fixture must not steal to Mut.
        let sql_helper = compile_mission(&MissionGoal {
            goal: "parameterize SQL helper".into(),
            path: Some(".symbotree/fixtures/raw_sql.c".into()),
            name: Some("execute_query".into()),
            ..Default::default()
        });
        assert_eq!(sql_helper.playbook_id, Some("locate_edit_known_symbol"));

        // heal_off_by_one is Mut, not heal_queue_drain (Ĵ=70) or Job A restore.
        let heal_kind = compile_mission(&MissionGoal {
            goal: "apply heal_off_by_one template".into(),
            ..Default::default()
        });
        assert_eq!(heal_kind.playbook_id, Some("mutate_via_template"));
        let heal_known = compile_mission(&MissionGoal {
            goal: "heal_off_by_one on samples/intent/off_by_one.rs::loop_bound".into(),
            ..Default::default()
        });
        assert_eq!(heal_known.playbook_id, Some("mutate_via_template"));
        assert!(!heal_known.land_emitted);
        assert_eq!(
            heal_known.next_calls[2].arguments["replacement_kind"],
            "heal_off_by_one"
        );

        // Comprehension goals (no path::name) → explore, not no_matching_playbook.
        let how = compile_mission(&MissionGoal {
            goal: "How does the mission compiler SelectPlaybook and emit next_calls".into(),
            ..Default::default()
        });
        assert!(how.ok, "{:?}", how.refuse_code);
        assert_eq!(how.playbook_id, Some("explore_unknown_crate"));
        assert!(how.land_emitted);

        // Kind token inside an understand/explain goal must not steal Mut.
        let kind_in_docs = compile_mission(&MissionGoal {
            goal: "Understand the fluency feature including parameterized_query rails".into(),
            ..Default::default()
        });
        assert_eq!(kind_in_docs.playbook_id, Some("explore_unknown_crate"));
        assert!(kind_in_docs.land_emitted);

        // Known path::name + understand is Loc (query → pack comprehend), not Job A.
        let known_docs = compile_mission(&MissionGoal {
            goal: "understand allowlist.rs::from_names".into(),
            ..Default::default()
        });
        assert_eq!(known_docs.playbook_id, Some("locate_known_symbol"));
        assert!(!known_docs.land_emitted);
        assert_eq!(known_docs.j_estimate, Some(130.0));
        assert_eq!(known_docs.next_calls.len(), 2);
        assert_eq!(known_docs.next_calls[0].tool, "query_ast_node");
        assert_eq!(known_docs.next_calls[1].tool, "pack_context");
        assert_eq!(
            known_docs.next_calls[1]
                .arguments
                .get("mode")
                .and_then(|v| v.as_str()),
            Some("comprehend")
        );
        // Edit wording still wins Job A over comprehend.
        let edit_docs = compile_mission(&MissionGoal {
            goal: "edit and understand allowlist.rs::from_names".into(),
            ..Default::default()
        });
        assert_eq!(edit_docs.playbook_id, Some("locate_edit_known_symbol"));
        assert_eq!(edit_docs.j_estimate, Some(220.0));

        // Product-ask "improve fluency" (this session) explores, not refuse.
        let improve = compile_mission(&MissionGoal {
            goal: "Can we improve the fluency feature in symbotree".into(),
            ..Default::default()
        });
        assert!(improve.ok, "{:?}", improve.refuse_code);
        assert_eq!(improve.playbook_id, Some("explore_unknown_crate"));
        assert!(improve.land_emitted);

        // Source FILE without ::name packs that file (never land on crates/).
        let file_how = compile_mission(&MissionGoal {
            goal: "how does crates/symbotree-daemon/src/mission_compiler.rs work".into(),
            ..Default::default()
        });
        assert_eq!(file_how.playbook_id, Some("comprehend_known_file"));
        assert!(!file_how.land_emitted);
        assert_eq!(file_how.j_estimate, Some(80.0));
        assert_eq!(file_how.next_calls.len(), 1);
        assert_eq!(file_how.next_calls[0].tool, "pack_context");
        assert_eq!(
            file_how.next_calls[0]
                .arguments
                .get("mode")
                .and_then(|v| v.as_str()),
            Some("comprehend")
        );
        assert_eq!(
            file_how.next_calls[0]
                .arguments
                .get("path")
                .and_then(|v| v.as_str()),
            Some("crates/symbotree-daemon/src/mission_compiler.rs")
        );

        // Read verbs on known path::name are Loc+comprehend, not Job A edit-pack.
        let read_known = compile_mission(&MissionGoal {
            goal: "read allowlist.rs::from_names".into(),
            ..Default::default()
        });
        assert_eq!(read_known.playbook_id, Some("locate_known_symbol"));
        assert_eq!(read_known.j_estimate, Some(130.0));
        assert!(!read_known.land_emitted);
        assert_eq!(
            read_known.next_calls[1]
                .arguments
                .get("mode")
                .and_then(|v| v.as_str()),
            Some("comprehend")
        );

        // improve + path::name is Job A (edit), not explore/comprehend.
        let improve_known = compile_mission(&MissionGoal {
            goal: "improve crates/symbotree-daemon/src/mission_compiler.rs::initiation_matches"
                .into(),
            ..Default::default()
        });
        assert_eq!(improve_known.playbook_id, Some("locate_edit_known_symbol"));
        assert_eq!(improve_known.j_estimate, Some(220.0));

        // Compare/walk-through + kind token is Read, not Mut.
        let compare = compile_mission(&MissionGoal {
            goal: "compare locate_edit and mutate_via_template".into(),
            ..Default::default()
        });
        assert_eq!(compare.playbook_id, Some("explore_unknown_crate"));

        // Path-only + exact kind still Mut (does not steal to comprehend_known_file).
        let mut_file = compile_mission(&MissionGoal {
            goal: "parameterized_query on samples/intent/raw_sql.rs".into(),
            ..Default::default()
        });
        assert_eq!(mut_file.playbook_id, Some("mutate_via_template"));
        assert!(!mut_file.land_emitted);
    }

    #[test]
    fn novel_splice_full_after_3706() {
        let reply = compile_mission(&MissionGoal {
            goal: "splice please".into(),
            force_playbook: Some("novel_splice".into()),
            ..Default::default()
        });
        assert!(reply.ok, "{:?}", reply.refuse_code);
        assert_eq!(reply.playbook_id, Some("novel_splice"));
        assert_eq!(reply.playbook_maturity, "full");
        assert_eq!(reply.next_calls[0].tool, "query_ast_node");
        assert!(reply
            .next_calls
            .iter()
            .any(|c| c.tool == "execute_ast_surgery"));
        assert!(!reply.land_emitted);
        assert_eq!(reply.mcp_tools_new, 0);
    }

    #[test]
    fn non_ast_adapt_full_after_3707() {
        let goal = MissionGoal {
            goal: "json patch media adapter".into(),
            path: None,
            name: None,
            world_id: None,
            force_playbook: Some("non_ast_adapt".into()),
        };
        let reply = compile_mission(&goal);
        assert!(reply.ok, "{:?}", reply.refuse_code);
        assert_eq!(reply.playbook_id, Some("non_ast_adapt"));
        assert_eq!(reply.playbook_maturity, "full");
        assert!(
            reply
                .next_calls
                .iter()
                .any(|c| c.tool == "execute_ast_surgery"),
            "{:?}",
            reply.next_calls
        );
        assert!(
            reply
                .next_calls
                .iter()
                .any(|c| c.arguments.get("media_patch").is_some()),
            "next_calls must carry media_patch: {:?}",
            reply.next_calls
        );
        assert!(!reply.land_emitted);
        assert_eq!(reply.mcp_tools_new, 0);
    }

    #[test]
    fn scheduled_e_infinity_soak_full_after_3708() {
        let reply = compile_mission(&MissionGoal {
            goal: "scheduled coverage soak to cum_hub_cov floor".into(),
            force_playbook: Some("scheduled_e_infinity_soak".into()),
            world_id: Some("mission-3708".into()),
            ..Default::default()
        });
        assert!(reply.ok, "{:?}", reply.refuse_code);
        assert_eq!(reply.playbook_id, Some("scheduled_e_infinity_soak"));
        assert_eq!(reply.playbook_maturity, "full");
        assert!(reply.land_emitted);
        assert_eq!(reply.mcp_tools_new, 0);
        let roam_force = reply
            .next_calls
            .iter()
            .filter(|c| {
                c.tool == "pack_context"
                    && c.arguments.get("mode").and_then(|m| m.as_str()) == Some("roam")
            })
            .count();
        assert_eq!(roam_force, 7, "land + 7 force-unseen roams = ≤8 turns");
        assert!(reply.next_calls.iter().any(|c| {
            c.arguments
                .get("focus")
                .and_then(|f| f.as_array())
                .is_some_and(|a| {
                    a.iter()
                        .any(|v| v.as_str() == Some(crate::e_infinity_cov::SOAK_FORCE_UNSEEN_FOCUS))
                })
        }));
        // Known-symbol must not auto-select soak (Job A prefer locate_edit).
        let known = compile_mission(&MissionGoal {
            goal: "edit allowlist.rs::from_names".into(),
            ..Default::default()
        });
        assert_eq!(known.playbook_id, Some("locate_edit_known_symbol"));
        assert!(!known.land_emitted);
    }

    #[test]
    fn verify_on_apply_full_after_3709() {
        let reply = compile_mission(&MissionGoal {
            goal: "verify bundle fail-closed on apply".into(),
            force_playbook: Some("verify_on_apply".into()),
            ..Default::default()
        });
        assert!(reply.ok, "{:?}", reply.refuse_code);
        assert_eq!(reply.playbook_id, Some("verify_on_apply"));
        assert_eq!(reply.playbook_maturity, "full");
        assert!(reply
            .next_calls
            .iter()
            .any(|c| c.tool == "execute_ast_surgery"));
        assert!(!reply.land_emitted);
        assert_eq!(reply.mcp_tools_new, 0);
        // Job A still preferred over Ver for known symbols.
        let known = compile_mission(&MissionGoal {
            goal: "edit allowlist.rs::from_names".into(),
            ..Default::default()
        });
        assert_eq!(known.playbook_id, Some("locate_edit_known_symbol"));
    }

    #[test]
    fn l5_promote_human_full_after_3710() {
        let reply = compile_mission(&MissionGoal {
            goal: "l5 promote human unlock".into(),
            force_playbook: Some("l5_promote_human".into()),
            ..Default::default()
        });
        assert!(reply.ok, "{:?}", reply.refuse_code);
        assert_eq!(reply.playbook_id, Some("l5_promote_human"));
        assert_eq!(reply.playbook_maturity, "full");
        assert_eq!(reply.j_estimate, Some(175.0));
        assert_eq!(reply.next_calls[0].tool, "list_promote_status");
        assert_eq!(reply.next_calls[1].tool, "run_closed_loop");
        assert_eq!(reply.mcp_tools_new, 0);
        // Job A still preferred for known symbols; bare "promote" stays closed_loop_status.
        let known = compile_mission(&MissionGoal {
            goal: "edit allowlist.rs::from_names".into(),
            ..Default::default()
        });
        assert_eq!(known.playbook_id, Some("locate_edit_known_symbol"));
        let status = compile_mission(&MissionGoal {
            goal: "closed-loop promote status".into(),
            ..Default::default()
        });
        assert_eq!(status.playbook_id, Some("closed_loop_status"));
    }

    #[test]
    fn land_on_known_is_hard_fail_class() {
        let delta = land_on_known_regression_delta_j();
        assert!(
            delta >= LAND_ON_KNOWN_DELTA_J_FLOOR,
            "delta={delta} floor={}",
            LAND_ON_KNOWN_DELTA_J_FLOOR
        );
    }

    #[test]
    fn mcp_mission_not_in_catalog_and_refuse_path() {
        let names: Vec<_> = mcp_tools().into_iter().map(|t| t.name).collect();
        assert!(!names.iter().any(|n| n == "mission"));
        assert!(mission_off_autonomy_edge());
        let refuse = mcp_mission_refuse(Path::new("."));
        assert_eq!(refuse["ok"], false);
        assert_eq!(refuse["refuse_code"], "mission_mcp_locked");
        assert_eq!(refuse["mcp_tools_new"], 0);
    }

    #[test]
    fn scripted_eval_meets_acceptance() {
        let report = run_scripted_eval();
        assert!(
            report.gate_pass,
            "land_skip={} first={} follow={} j_eq={}",
            report.land_skip_rate,
            report.first_call_optimal_rate,
            report.follow_rate,
            report.known_symbol_j_equals_bare_query_edit
        );
        assert_eq!(report.land_skip_rate, 1.0);
        assert!(report.first_call_optimal_rate >= 0.95);
        assert!(report.follow_rate >= 0.95);
        assert_eq!(report.mcp_tools_new, 0);
        assert_eq!(report.bare_query_edit_j, 220.0);
    }

    #[test]
    fn j_weights_frozen() {
        assert_eq!(ALPHA, 1.0);
        assert_eq!(BETA, 50.0);
        assert_eq!(GAMMA, 200.0);
        let c = PathCost {
            t: 120.0,
            s: 2.0,
            e: 0.0,
        };
        assert_eq!(c.j(), 220.0);
    }

    #[test]
    fn select_is_linear_in_catalog() {
        // Documented complexity: one pass over PLAYBOOKS.
        assert_eq!(
            compile_mission(&MissionGoal {
                goal: "edit a.rs::b".into(),
                ..Default::default()
            })
            .select_complexity,
            "O(|P|), |P|<=32"
        );
    }
}
