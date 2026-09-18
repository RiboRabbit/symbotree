//! AGENT-3703 — Mission compiler playbook DAG + J harness (Phase 47 / AGENT-3700).
//!
//! Extends AGENT-3702 `SelectPlaybook(g)` (`|P|≤32`, exact argmin on \(\hat J\))
//! with Nav/Loc/Mut/New/SAST/Heal/Resume initiation shapes. `greenfield_inject`
//! is Full (AGENT-3705). `novel_splice` is Full after AGENT-3706 Admit@k suite.
//! `mutate_via_template` is Full after AGENT-3715 (Fluency K_core Mut rail).
//! AGENT-3717 continuation: `--last-reply` binds query→edit, narrows clamp,
//! lowers threshold on `context_loss`, and refuses same-payload retry.
//! MCP tool `mission` stays unregistered (`mcp_tools_new=0`). AGENT-3721 adds
//! `prompt_ir` on ok compile replies, Phase 3 `council_design` (Ĵ=90),
//! and Phase 4 Council→Ponytail continuation (no auto-Mut).
//! AGENT-3722 adds a first-party `face` envelope on compile JSON (derived;
//! select and \(|P|\) unchanged). AGENT-3741 appends a phase-boundary compact
//! hint on continuation Face when last-reply token meters are hot (advisory;
//! no host compact; `next_calls` unchanged). AGENT-3742 commits a PLAYBOOKS
//! `{id, fingerprint}` sidecar of canonical `next_calls[0]` matchers (CI fail
//! on drift; not a 21st playbook; not an input to select / Ĵ). AGENT-3743 parks
//! observation JSONL + ecc2-shaped eval beside this catalog; observations never
//! mutate `PLAYBOOKS` or `select_playbook`. Select remains argmin \(\hat J\).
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
use std::path::{Path, PathBuf};
use symbotree_stream::ApproxCl100kTokenizer;

pub const MISSION_TICKET: &str = "AGENT-3703";
pub const MISSION_EPIC: &str = "AGENT-3700";
/// Prior ticket that shipped the compiler façade (reply shape frozen).
pub const MISSION_COMPILER_ORIGIN: &str = "AGENT-3702";
pub const UNLOCK_ID: &str = "human_unlock_3702_mcp_mission";
pub const UNLOCK_ENV: &str = "SYMBOTREE_HUMAN_UNLOCK_3702_MCP_MISSION";
pub const UNLOCK_ARTIFACT_REL: &str = ".symbotree/human_unlock_3702_mcp_mission.json";
pub const MAX_PLAYBOOKS: usize = 32;
/// Live catalog length. AGENT-3743 eval asserts this stays 20; observations cannot write it.
pub fn playbook_catalog_len() -> usize {
    PLAYBOOKS.len()
}
/// Land-first tax vs R3 on known symbol (ADR stress-test class): \(\Delta J\ge +1154\).
pub const LAND_ON_KNOWN_DELTA_J_FLOOR: f64 = 1154.0;
/// AGENT-3732: measured land `budget_tokens` that still leaves ≥1 hub after
/// schema headroom. Advertising 3600 (LIVE-0004 H+M) yielded 0 hubs; the
/// operable floor was ≥3656 (2200 headroom + 1-hub body). Compiler land
/// emit must not stay at 3600.
pub const LAND_HUB_FLOOR_TOKENS: u64 = 3656;
/// CTXPACK-1802 R1b: first packed reply also carries ~1941 schema-prefix tokens.
/// A one-file session is cheaper as raw-read below this `approx_cl100k` floor
/// (measured break-even 2281 tokens / ~8 KB; documented ~2300).
pub const R1B_RAW_TOKEN_FLOOR: usize = 2300;
/// `comprehend_known_file` Ĵ when emitting pack (T≈30 S=1 E=0). Select stays here.
pub const COMPREHEND_PACK_J: f64 = 80.0;
/// `comprehend_known_file` Ĵ when R1b cheap-first (T≈30 S=0 E=0).
pub const COMPREHEND_R1B_J: f64 = 30.0;
pub const MATURITY_SHA256_PIN: &str =
    "5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2";
pub const MATURITY_CONTENT_HASH_PIN: &str =
    "57319b315ba20d4fe6f2178dae4e0cbab68f4ce60e3ae92dbd416dc23de5a740";
/// AGENT-3717: remaining Read after Loc is bound; E=0 vs same-payload retry E=1.
pub const CONTINUATION_J_HAT: f64 = 20.0;
pub const CONTINUATION_TICKET: &str = "AGENT-3717";
/// AGENT-3741: frozen compact-hint bound (daemon default pack budget). Do not SGD.
pub const PHASE_BOUNDARY_COMPACT_TOKEN_BOUND: u64 = 8000;
/// WORLD-4010 §3.10 mapping. Advisory English; Fluency does not compact the host.
pub const PHASE_BOUNDARY_COMPACT_HINT: &str =
    "compact: phase boundary; reuse digest_id; do not re-land.";
/// AGENT-3742: committed PLAYBOOKS first-call matcher sidecar (ECC hooks.metadata analog).
pub const PLAYBOOKS_FINGERPRINT_TICKET: &str = "AGENT-3742";
/// Repo-relative path of the 3742 sidecar (CI lock; regen via `--update-fingerprints`).
pub const PLAYBOOKS_FINGERPRINT_SIDECAR_REL: &str =
    "docs/project-files/16-agent-fluency/AGENT-3742-playbooks-fingerprint.json";
/// Goal-specific fills that must not churn the 3742 matcher fingerprint.
const MATCHER_STRIP: &[&str] = &[
    "note",
    "path",
    "paths",
    "hash",
    "node_id",
    "world_id",
    "from",
    "to",
    "focus",
    "since",
    "media_patch",
    "splice_ir",
    "target_name",
];
/// Presence-only keys: fingerprint "required", not the filled value.
const MATCHER_NAME_REQUIRED: &[&str] = &["name"];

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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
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
    /// AGENT-3717: last MCP / compiler JSON reply. When set, emit one unique next call.
    pub last_reply: Option<Value>,
    /// AGENT-3717: the tool call that produced `last_reply` (optional fingerprint).
    pub last_call: Option<ToolCall>,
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
    /// AGENT-3717: true when `last_reply` selected a unique continuation call.
    pub continued: bool,
    /// AGENT-3717/3718: bind_edit | bind_surgery | narrow_clamp | lower_threshold
    /// | recovery_hint | named_miss | advance | same_payload_retry | done | none
    pub continuation_kind: Option<&'static str>,
    /// AGENT-3721 Phase 2: Prompt-IR (select still argmin Ĵ over matches).
    pub prompt_ir: Option<Value>,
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
            "checklist": self.mission_steps,
            "checklist_note": "Tick mission_steps in order (TodoWrite analogue). Do not spray parallel tools.",
            "mcp_tools_new": self.mcp_tools_new,
            "meaning_refused": false,
            "live_K_agent_cursor_swarm": false,
            "eval_kind": null,
            "hess_ok": null,
            "nli_ok": null,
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
            "continued": self.continued,
            "continuation_kind": self.continuation_kind,
            "continuation_ticket": if self.continued {
                Some(CONTINUATION_TICKET)
            } else {
                None
            },
            "prompt_ir": self.prompt_ir,
            "face": self.face_envelope(),
        })
    }

    /// AGENT-3722: first-party Face. Derived from existing reply fields.
    /// Never a playbook id, never a `next_calls` row, never vendor prose.
    pub fn face_envelope(&self) -> Value {
        let shape = face_shape(self.prompt_ir.as_ref());
        let next_move_plain = face_next_move_with_hint(&self.next_calls, &self.recovery_hint);
        let why_this_j = match (self.playbook_id, self.j_estimate) {
            (Some(id), Some(j)) => {
                format!("{id} Ĵ={j}. Follow next_calls; do not invent a parallel graph.")
            }
            (Some(id), None) => {
                format!("{id}. Follow next_calls; do not invent a parallel graph.")
            }
            _ => "Follow next_calls or stop. Do not invent a parallel graph.".into(),
        };
        let recovery_plain = face_recovery_plain(&self.recovery_hint);
        let upgrade_path = self
            .recovery_hint
            .get("upgrade_path")
            .and_then(Value::as_str)
            .map(str::to_string);
        let next_move_markup = match shape {
            "xml_shaped" => Some(format!("<next_call>{next_move_plain}</next_call>")),
            "skill_first" => Some(
                "cargo run -p symbotree-daemon --bin symbotree-mission-compiler -- compile --goal \"…\""
                    .to_string(),
            ),
            _ => None,
        };
        json!({
            "name": "Fluency",
            "role": "compiler_colleague",
            "next_move_plain": next_move_plain,
            "why_this_j": why_this_j,
            "recovery_plain": recovery_plain,
            "shape": shape,
            "upgrade_path": upgrade_path,
            "next_move_markup": next_move_markup,
            "lower": face_lower(
                self.playbook_id,
                &self.next_calls,
                &self.mission_steps,
                self.land_emitted,
                self.prompt_ir.as_ref(),
            ),
        })
    }
}

/// Progressive-disclosure hint when land won only because the goal named no lexicon FILE.
const FACE_CHEAPER_IF_EXPLORE: &str = "Name a lexicon FILE (fluency, pack_context, world, allowlist, daemon, closed_loop) to pack at Ĵ=80-90 instead of land.";

/// HTN lowering already encoded by playbooks: method = playbook, primitives = next_calls.
/// ToT / GoT / self-consistency-k / parallel spray stay refused (they explode S).
fn face_lower(
    playbook_id: Option<&str>,
    next_calls: &[ToolCall],
    mission_steps: &[MissionStep],
    land_emitted: bool,
    prompt_ir: Option<&Value>,
) -> Value {
    let method = playbook_id.unwrap_or("none");
    let primitives: Vec<&str> = next_calls.iter().map(|c| c.tool.as_str()).collect();
    let lexicon = prompt_ir
        .and_then(|v| v.get("lexicon_term"))
        .and_then(Value::as_str);
    let cheaper_if = if land_emitted
        && lexicon.is_none()
        && matches!(method, "explore_unknown_crate" | "heavy_roam_explore")
    {
        Value::String(FACE_CHEAPER_IF_EXPLORE.to_string())
    } else {
        Value::Null
    };
    json!({
        "technique": "htn",
        "method": method,
        "primitives": primitives,
        "compound": mission_steps,
        "cheaper_if": cheaper_if,
    })
}

fn face_shape(prompt_ir: Option<&Value>) -> &'static str {
    let signals = prompt_ir.and_then(|v| v.get("signals"));
    let xml = signals
        .and_then(|s| s.get("xml_tools"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let skill = signals
        .and_then(|s| s.get("skill"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if xml {
        "xml_shaped"
    } else if skill {
        "skill_first"
    } else {
        "plain"
    }
}

fn face_next_move_with_hint(calls: &[ToolCall], hint: &Value) -> String {
    if hint.get("action").and_then(Value::as_str) == Some("r1b_cheap_first") {
        let path = hint
            .get("path")
            .and_then(Value::as_str)
            .unwrap_or("the source FILE");
        return format!(
            "Raw-read {path} (CTXPACK-1802 R1b: cheaper than pack+schema prefix). Do not call pack_context."
        );
    }
    let mut s = face_next_move(calls);
    if hint.get("phase_boundary_compact").and_then(Value::as_bool) == Some(true) {
        s.push(' ');
        s.push_str(PHASE_BOUNDARY_COMPACT_HINT);
    }
    s
}

fn face_next_move(calls: &[ToolCall]) -> String {
    let Some(c) = calls.first() else {
        return "Stop. No next tool call.".to_string();
    };
    let tool = c.tool.as_str();
    let mode = c.arguments.get("mode").and_then(Value::as_str);
    let path = c.arguments.get("path").and_then(Value::as_str);
    let name = c.arguments.get("name").and_then(Value::as_str);
    let mut s = format!("Call {tool}");
    if let Some(m) = mode {
        s.push_str(&format!(" mode={m}"));
    }
    if let Some(p) = path {
        s.push_str(&format!(" path={p}"));
    }
    if let Some(n) = name {
        s.push_str(&format!(" name={n}"));
    }
    s.push('.');
    if tool == "pack_context" && mode != Some("edit") {
        s.push_str(" Do not land. Do not surgery.");
    }
    if calls.len() > 1 {
        s.push_str(" Then follow remaining next_calls in order.");
    }
    s
}

fn face_recovery_plain(hint: &Value) -> String {
    if let Some(note) = hint.get("note").and_then(Value::as_str) {
        if !note.is_empty() {
            return note.to_string();
        }
    }
    match hint.get("action").and_then(Value::as_str) {
        Some("stop") => "Stop. Playbook next_calls are exhausted.".into(),
        Some(action) => format!("Recovery action: {action}."),
        None => "Follow refuse_if and recovery_hint. Do not retry the same payload.".into(),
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
    // Must not steal world_navigate / heavy_roam when the goal names a .rs file
    // (Ĵ=80 would otherwise beat Ĵ=2270 / Ĵ=2057).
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
    // AGENT-3721 Phase 3 / Council: Design-mode pack. Ĵ=90 sits between
    // comprehend (80) and ponytail (240). Never lands when lexicon/FILE bound.
    // Never emit execute_ast_surgery. Does not steal Job A / Mut / Ponytail / Read.
    Playbook {
        id: "council_design",
        job: None,
        maturity: PlaybookMaturity::Full,
        body_steps: &[MissionStep::Read],
        stop_when: "pack_context mode=comprehend on bound FILE; query only if ::name; never land; never surgery; upgrade path = ponytail_implement / Job A after a new implement/edit goal",
        refuse_if: &[
            "pack_context mode=land when lexicon or FILE bound",
            "pack_context mode=roam",
            "execute_ast_surgery",
            "steal Job A edit path::name",
            "steal Mut K_core kind",
            "steal Ponytail implement/yagni",
            "steal Read comprehend/understand",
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
            "land budget_tokens<3656",
            "roam focus=directory",
            "roam <source_FILE_not_directory>",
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
            "land budget_tokens<3656",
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
            "land budget_tokens<3656",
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
    // AGENT-3719 / Ponytail: reuse-first implement rail. Ĵ=240 sits between
    // Job A (220) and Mut (270). Never lands; never surgery-first.
    // Match is disjoint from Job A / Mut / explore product-asks / Read.
    Playbook {
        id: "ponytail_implement",
        job: None,
        maturity: PlaybookMaturity::Full,
        body_steps: &[MissionStep::Loc, MissionStep::Read],
        stop_when: "reuse query→pack comprehend; never land; never surgery-first; upgrade path = Job A / mutate_via_template after the ladder",
        refuse_if: &[
            "pack_context mode=land",
            "pack_context mode=roam",
            "execute_ast_surgery before reuse query+comprehend",
            "steal Job A edit path::name",
            "steal Mut K_core kind",
            "steal explore product-ask / Read comprehend",
        ],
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
            "land budget_tokens<3656",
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
        None if p.id == "comprehend_known_file" => COMPREHEND_PACK_J, // T≈30 S=1; reply Ĵ may drop to R1b
        // AGENT-3721 Phase 3: Design pack above Read (80), below Ponytail (240).
        None if p.id == "council_design" => 90.0,
        // AGENT-3719: T≈40 S=2 E=0 plus implementation-band margin so Job A
        // (220) and Mut (270) stay ordered if match sets ever overlap.
        None if p.id == "ponytail_implement" => 240.0,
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
    (
        parse_source_path_from_goal(trimmed),
        search_name_from_goal(trimmed),
    )
}

/// Code file in the goal without `::name` (R1 pack that FILE; never land).
const SOURCE_EXTS: &[&str] = &[
    ".rs", ".c", ".h", ".cc", ".cpp", ".cxx", ".hpp", ".py", ".js", ".ts", ".jsx", ".tsx", ".java",
    ".go",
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
    lexicon_path_from_goal(goal)
}

fn fluency_repo_root() -> Option<PathBuf> {
    let mut starts = vec![PathBuf::from(env!("CARGO_MANIFEST_DIR"))];
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    for start in starts {
        let mut cur = start;
        loop {
            if cur.join("agents").join("tickets.yaml").is_file() {
                return Some(cur);
            }
            if !cur.pop() {
                break;
            }
        }
    }
    None
}

fn explicit_source_file_count(goal: &str) -> usize {
    let mut seen = Vec::new();
    for raw in goal.split_whitespace() {
        let tok = raw.trim_matches(|c: char| ".,:;!?()[]{}'\"`".contains(c));
        if is_source_path_token(tok) && !seen.iter().any(|s| s == tok) {
            seen.push(tok.to_string());
        }
    }
    seen.len()
}

fn approx_cl100k_file_tokens(rel: &str) -> Option<usize> {
    let root = fluency_repo_root()?;
    let text = std::fs::read_to_string(root.join(rel)).ok()?;
    Some(ApproxCl100kTokenizer.count(&text))
}

/// CTXPACK-1802 R1b: one source FILE under ~2300 approx_cl100k, no second
/// file in the goal. Unsure (unreadable path) or large → pack.
fn r1b_cheap_first_applies(path: &str, goal: &str) -> bool {
    if explicit_source_file_count(goal) >= 2 {
        return false;
    }
    match approx_cl100k_file_tokens(path) {
        Some(n) => n < R1B_RAW_TOKEN_FLOOR,
        None => false,
    }
}

/// AGENT-3721 Phase 1: product-term → source FILE (Read bind; never invent `::name`).
/// Explicit `.rs`/source tokens still win. Word-boundary via [`contains_word`] so
/// `16-agent-fluency/FLUENCY.md` does not bind. First hit wins (`fluency` before
/// `pack_context`). `|L|≤64`.
const PRODUCT_TERM_LEXICON: &[(&str, &str)] = &[
    ("fluency", "crates/symbotree-daemon/src/mission_compiler.rs"),
    (
        "playbook",
        "crates/symbotree-daemon/src/mission_compiler.rs",
    ),
    ("pack_context", "crates/symbotree-daemon/src/platform.rs"),
    ("ctxpack", "crates/symbotree-daemon/src/platform.rs"),
    ("allowlist", "crates/symbotree-daemon/src/allowlist.rs"),
    ("world", "crates/symbotree-daemon/src/world.rs"),
    ("heal", "crates/symbotree-daemon/src/platform.rs"),
    ("sast", "crates/symbotree-daemon/src/platform.rs"),
    ("surgery", "crates/symbotree-daemon/src/platform.rs"),
    ("soak", "crates/symbotree-daemon/src/e_infinity_cov.rs"),
    ("daemon", "crates/symbotree-daemon/src/lib.rs"),
    ("closed_loop", "crates/symbotree-bootstrap/src/lib.rs"),
    ("toolset", "crates/symbotree-toolset/src/lib.rs"),
];
const _: () = assert!(PRODUCT_TERM_LEXICON.len() <= 64);

fn lexicon_hit_from_goal(goal: &str) -> Option<(&'static str, &'static str)> {
    let g = goal.to_ascii_lowercase();
    for (term, path) in PRODUCT_TERM_LEXICON {
        if contains_word(&g, term) {
            return Some((*term, *path));
        }
    }
    None
}

fn lexicon_path_from_goal(goal: &str) -> Option<String> {
    lexicon_hit_from_goal(goal).map(|(_, p)| p.to_string())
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
        // "how should we" is Design (council_design), not Read.
        || (g.starts_with("how ") && !g.contains("how should we"))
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
        || (g.contains("review")
            && !g.contains("security-review")
            && !g.contains("code-review")
            && !g.contains("/security-review")
            && !g.contains("/code-review"))
        || g.contains("compact")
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

/// AGENT-3731: adjacent negation of implement is not Ponytail-strong.
fn negated_implement(g: &str) -> bool {
    g.contains("do not implement")
        || g.contains("never implement")
        || g.contains("don't implement")
        || g.contains("dont implement")
}

fn ponytail_strong(g: &str) -> bool {
    (contains_word(g, "implement") && !negated_implement(g))
        || g.contains("yagni")
        || g.contains("shortest diff")
        || g.contains("shortest working diff")
        || g.contains("lazy senior")
        || g.contains("/simplify")
}

fn ponytail_intent(g: &str) -> bool {
    // Strong tokens (implement / yagni / /simplify) win over Read wording so
    // "implement … security-review" stays Ponytail (AGENT-3721 Phase 4).
    // Bare "ponytail" mention + benefits/review stays Read.
    let soft = g.contains("ponytail");
    (ponytail_strong(g) || (soft && !comprehend_intent(g) && !improve_intent(g)))
        && !mutate_template_intent(g)
        && !greenfield_intent(g)
        && !non_ast_intent(g)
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

fn heavy_roam_intent(g: &str) -> bool {
    g.contains("heavy roam") || g.contains("roam world.rs")
}

fn world_navigate_intent(g: &str) -> bool {
    g.contains("navigate")
        || g.contains("travel")
        || g.contains("probe")
        || (g.contains("roam") && !heavy_roam_intent(g))
        || g.contains("path to")
}

/// AGENT-3740: connect/trace/between with two names (WORLD-4010 §3.4).
/// Continent `world_navigate` stays land→roam; this signal reuses that rail's
/// travel emission as query×2 then `mode=travel`. Never grep. Never a 33rd playbook.
const GRAPH_PATH_STOP: &[&str] = &[
    "how",
    "does",
    "do",
    "did",
    "the",
    "a",
    "an",
    "to",
    "from",
    "and",
    "between",
    "connect",
    "connects",
    "connected",
    "connecting",
    "connection",
    "trace",
    "traces",
    "traced",
    "tracing",
    "path",
    "reach",
    "reaches",
    "reached",
    "reaching",
    "in",
    "of",
    "for",
    "with",
    "into",
    "onto",
    "via",
    "than",
    "or",
    "as",
    "on",
    "at",
    "by",
    "not",
    "is",
    "are",
    "was",
    "were",
    "be",
    "this",
    "that",
    "these",
    "those",
    "please",
    "show",
    "me",
    "us",
    "what",
    "which",
    "where",
    "when",
    "why",
    "can",
    "could",
    "would",
    "should",
    "we",
    "i",
    "you",
    "it",
];

#[derive(Clone, Debug, PartialEq, Eq)]
struct GraphEndpoint {
    path: Option<String>,
    name: String,
}

impl GraphEndpoint {
    fn travel_token(&self) -> String {
        match &self.path {
            Some(p) => format!("{p}::{}", self.name),
            None => self.name.clone(),
        }
    }
}

fn graph_path_link_intent(g: &str) -> bool {
    g.contains("connect")
        || g.contains("trace")
        || g.contains("between")
        || g.contains("path from")
        || g.contains("reach")
}

fn graph_path_steal_guard(g: &str) -> bool {
    if mutate_template_intent(g) || ponytail_intent(g) {
        return true;
    }
    if design_intent(g) && !comprehend_intent(g) {
        return true;
    }
    if search_name_from_goal(g).is_some() {
        return true;
    }
    let (path, name) = parse_path_name_from_goal(g);
    path.is_some() && name.is_some() && edit_intent(g) && !comprehend_intent(g)
}

fn graph_path_token(seed: &str) -> Option<GraphEndpoint> {
    let tok = seed.trim_matches(|c: char| ".,;!?()[]{}'\"`".contains(c));
    if tok.is_empty() {
        return None;
    }
    if let Some((p, n)) = tok.split_once("::") {
        let name = n.trim_matches(|c: char| ".,;!?()[]{}'\"`".contains(c));
        if !p.is_empty() && !name.is_empty() {
            return Some(GraphEndpoint {
                path: Some(p.to_string()),
                name: name.to_string(),
            });
        }
    }
    if !tok.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    let first = tok.chars().next()?;
    if !first.is_ascii_alphabetic() && first != '_' {
        return None;
    }
    let lower = tok.to_ascii_lowercase();
    if GRAPH_PATH_STOP.contains(&lower.as_str()) {
        return None;
    }
    Some(GraphEndpoint {
        path: None,
        name: tok.to_string(),
    })
}

fn graph_path_endpoints(goal: &str) -> Option<(GraphEndpoint, GraphEndpoint)> {
    let mut found: Vec<GraphEndpoint> = Vec::new();
    for seed in goal.split_whitespace() {
        if let Some(ep) = graph_path_token(seed) {
            if !found.iter().any(|e| e == &ep) {
                found.push(ep);
            }
        }
    }
    if found.len() >= 2 {
        Some((found[0].clone(), found[1].clone()))
    } else {
        None
    }
}

fn graph_path_intent(g: &str) -> bool {
    let l = g.to_ascii_lowercase();
    graph_path_link_intent(&l) && !graph_path_steal_guard(&l) && graph_path_endpoints(g).is_some()
}

fn serde_skip_false(v: &bool) -> bool {
    !*v
}

fn loc_intent(g: &str) -> bool {
    g.contains("locate")
        || g.contains("find symbol")
        || g.contains("query_ast")
        || g.contains("where is symbol")
        || g.contains("search the repo")
        || g.contains("search repo")
        || g.contains("search for")
        || g.contains("codebase search")
        || g.contains("read-only search")
        || g.contains("readonly search")
}

fn search_name_from_goal(goal: &str) -> Option<String> {
    let lower = goal.to_ascii_lowercase();
    for prefix in ["search the repo for ", "search repo for ", "search for "] {
        if let Some(idx) = lower.find(prefix) {
            let rest = goal[idx + prefix.len()..].trim();
            let tok = rest.split_whitespace().next()?;
            let cleaned: String = tok
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if !cleaned.is_empty() {
                return Some(cleaned);
            }
        }
    }
    None
}

fn sast_intent(g: &str) -> bool {
    g.contains("sast")
        || g.contains("vuln")
        || g.contains("security scan")
        || g.contains("security-review")
        || g.contains("security review")
        || g.contains("/security-review")
        || g.contains("code-review")
        || g.contains("/code-review")
        || (g.contains("scan") && !g.contains("heal"))
}

fn heal_intent(g: &str) -> bool {
    g.contains("heal")
}

fn soak_intent(g: &str) -> bool {
    g.contains("soak")
        || g.contains("cum_hub_cov")
        || g.contains("e-infinity")
        || g.contains("e∞")
        || g.contains("einf")
        || g.contains("hub floor")
        || g.contains("force unseen")
        || g.contains("coverage schedule")
        || g.contains("scheduled coverage")
        || g.contains("unseen hub")
}

fn explore_words(g: &str) -> bool {
    g.contains("explore")
        || g.contains("unknown")
        || g.contains("atlas")
        || contains_word(g, "crate")
        || g.contains("where is")
        || g.contains("find file")
}

fn closed_loop_intent(g: &str) -> bool {
    g.contains("promote")
        || g.contains("closed-loop")
        || g.contains("closed loop")
        || g.contains("list_promote")
        || g.contains("status check")
        || (g.contains("status")
            && (g.contains("closed") || g.contains("promote") || g.contains("loop")))
}

fn resume_intent(g: &str) -> bool {
    g.contains("resume")
        || g.contains("null-delta")
        || g.contains("null delta")
        || g.contains("evolve")
        || g.contains("since=h(s)")
        || g.contains("never_reland")
}

fn verify_apply_intent(g: &str, known: bool) -> bool {
    if ponytail_strong(g) || mutate_template_intent(g) {
        return false;
    }
    g.contains("verify on apply")
        || g.contains("verify_on_apply")
        || g.contains("verify bundle")
        || g.contains("fail-closed verify")
        || g.contains("fail closed verify")
        || (g.contains("verify") && g.contains("apply") && !known)
        || (contains_word(g, "verify") && !edit_intent(g) && !comprehend_intent(g))
}

fn l5_intent(g: &str) -> bool {
    g.contains("l5 promote")
        || g.contains("l5_promote")
        || g.contains("human_unlock_3710")
        || g.contains("promote_ready")
        || g.contains("poa merge")
        || g.contains("human merge promote")
}

fn design_intent(g: &str) -> bool {
    g.contains("how should we")
        || contains_word(g, "architect")
        || contains_word(g, "design")
        || g.contains("/plan")
        || (contains_word(g, "plan") && !ponytail_strong(g))
}

fn prompt_signals(g: &str) -> PromptSignals {
    PromptSignals {
        plan: contains_word(g, "plan") || g.contains("planning"),
        verify: g.contains("verify") || g.contains("verification"),
        memory: contains_word(g, "memory"),
        refuse: g.contains("refuse") || g.contains("refusal"),
        skill: contains_word(g, "skill"),
        loop_bit: contains_word(g, "loop") || g.contains("autonomous-loop"),
        xml_tools: g.contains("xml") || g.contains("antml") || g.contains("<tool"),
        graph_path: graph_path_intent(g),
    }
}

/// AGENT-3721 Phase 2: one feature record. Select remains \(O(|P|)\) argmin of \(\hat J\).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PromptSignals {
    pub plan: bool,
    pub verify: bool,
    pub memory: bool,
    pub refuse: bool,
    pub skill: bool,
    #[serde(rename = "loop")]
    pub loop_bit: bool,
    pub xml_tools: bool,
    /// AGENT-3740: two names + connect/trace/between. Omitted when false so
    /// AGENT-3721 golden rows stay byte-stable.
    #[serde(default, skip_serializing_if = "serde_skip_false")]
    pub graph_path: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PromptIR {
    pub mode: &'static str,
    pub path: Option<String>,
    pub name: Option<String>,
    pub lexicon_term: Option<&'static str>,
    pub kind: Option<&'static str>,
    pub comprehend: bool,
    pub improve: bool,
    pub ponytail: bool,
    pub edit: bool,
    pub mutate: bool,
    pub greenfield: bool,
    pub non_ast: bool,
    pub design: bool,
    pub loc: bool,
    pub sast: bool,
    pub scan: bool,
    pub heal: bool,
    pub soak: bool,
    pub heavy_roam: bool,
    pub world_navigate: bool,
    pub closed_loop: bool,
    pub resume: bool,
    pub verify_apply: bool,
    pub l5: bool,
    pub explore_words: bool,
    pub signals: PromptSignals,
}

impl PromptIR {
    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }

    pub fn known(&self) -> bool {
        self.path.is_some() && self.name.is_some()
    }

    pub fn path_only(&self) -> bool {
        self.path.is_some() && self.name.is_none()
    }
}

fn prompt_mode(ir: &PromptIR) -> &'static str {
    if ir.mutate {
        "Mut"
    } else if ir.greenfield {
        "New"
    } else if ir.non_ast {
        "NonAst"
    } else if ir.l5 {
        "Prom"
    } else if ir.verify_apply {
        "Ver"
    } else if ir.ponytail {
        "Implement"
    } else if ir.signals.graph_path {
        "Explore"
    } else if ir.design && !ir.edit {
        "Design"
    } else if ir.comprehend && (ir.path.is_some() || ir.name.is_some() || ir.lexicon_term.is_some())
    {
        "Read"
    } else if ir.comprehend || ir.improve || ir.explore_words {
        "Explore"
    } else if ir.loc || ir.sast || ir.heal {
        "Read"
    } else if ir.closed_loop || ir.resume {
        "Ver"
    } else {
        "Explore"
    }
}

/// Compile Prompt-IR from a goal and already-resolved path/name (Phase 1 lexicon included).
pub fn compile_prompt_ir(
    goal_text: &str,
    path: &Option<String>,
    name: &Option<String>,
) -> PromptIR {
    let g = goal_text.to_ascii_lowercase();
    let known = path.is_some() && name.is_some();
    let lexicon_term = lexicon_hit_from_goal(goal_text).map(|(t, _)| t);
    let mut ir = PromptIR {
        mode: "Explore",
        path: path.clone(),
        name: name.clone(),
        lexicon_term,
        kind: k_core_kind_from_goal(goal_text),
        comprehend: comprehend_intent(&g),
        improve: improve_intent(&g),
        ponytail: ponytail_intent(&g),
        edit: edit_intent(&g),
        mutate: mutate_template_intent(&g),
        greenfield: greenfield_intent(&g),
        non_ast: non_ast_intent(&g),
        design: design_intent(&g),
        loc: loc_intent(&g),
        sast: sast_intent(&g),
        scan: g.contains("sast") || g.contains("scan"),
        heal: heal_intent(&g),
        soak: soak_intent(&g),
        heavy_roam: heavy_roam_intent(&g),
        world_navigate: world_navigate_intent(&g),
        closed_loop: closed_loop_intent(&g),
        resume: resume_intent(&g),
        verify_apply: verify_apply_intent(&g, known),
        l5: l5_intent(&g),
        explore_words: explore_words(&g),
        signals: prompt_signals(&g),
    };
    ir.mode = prompt_mode(&ir);
    ir
}

/// Non-NAV Mut/New/Ver rails may keep selection on a known `path::name`.
/// Land-emitting / status playbooks still restore locate_edit (Job A).
fn keep_selected_on_known(id: &str, goal: &str) -> bool {
    matches!(
        id,
        "locate_known_symbol"
            | "comprehend_known_file"
            | "council_design"
            | "ponytail_implement"
            | "mutate_via_template"
            | "novel_splice"
            | "non_ast_adapt"
            | "greenfield_inject"
            | "verify_on_apply"
    ) || (id == "world_navigate" && graph_path_intent(goal))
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
    if name.is_none() {
        name = search_name_from_goal(&goal.goal);
    }
    (path, name)
}

fn initiation_matches(p: &Playbook, ir: &PromptIR) -> bool {
    let known = ir.known();
    let path_only = ir.path_only();
    match p.id {
        "locate_edit_known_symbol" => {
            known
                && (ir.edit || (!ir.loc && !ir.ponytail))
                && !ir.mutate
                && !(ir.comprehend && !ir.edit)
                && !ir.signals.graph_path
        }
        "locate_known_symbol" => {
            (known || (ir.loc && ir.name.is_some()))
                && !ir.edit
                && (ir.loc || ir.comprehend)
                && !ir.signals.graph_path
        }
        "comprehend_known_file" => {
            path_only
                && !ir.soak
                && !ir.sast
                && !ir.heal
                && !ir.mutate
                && !ir.greenfield
                && !ir.non_ast
                && !ir.heavy_roam
                && !ir.world_navigate
                && !ir.ponytail
                && !ir.signals.graph_path
                // Pure Design (no Read/product-ask) is council_design, Ĵ=90.
                && !(ir.design && !ir.comprehend && !ir.improve)
        }
        "council_design" => {
            ir.design
                && !ir.comprehend
                && !ir.ponytail
                && !ir.mutate
                && !ir.improve
                && !ir.greenfield
                && !ir.non_ast
                && !ir.sast
                && !ir.heal
                && !ir.soak
                && !ir.heavy_roam
                && !ir.world_navigate
                && !ir.l5
                && !ir.verify_apply
                && !(known && ir.edit)
                && (path_only || known)
        }
        "explore_unknown_crate" => {
            !known
                && !path_only
                && !ir.soak
                && (ir.explore_words
                    || ir.comprehend
                    || ir.improve
                    || (ir.design && !ir.ponytail && !ir.mutate))
                && !ir.heavy_roam
                && !ir.signals.graph_path
        }
        "heavy_roam_explore" => !known && ir.heavy_roam,
        "sast_known_file" => ir.sast && !ir.heal && !ir.mutate && !ir.ponytail,
        // `heal_off_by_one` is a K_core Mut kind; substring "heal" must not steal
        // the Ĵ=70 drain rail (or restore Job A on known path::name).
        "heal_queue_drain" => ir.heal && !ir.sast && !ir.mutate,
        "heal_sast_known_file" => ir.heal && ir.scan && !ir.mutate,
        "world_navigate" => !ir.soak && (ir.world_navigate || ir.signals.graph_path),
        "closed_loop_status" => ir.closed_loop,
        "resume_null_delta" => ir.resume,
        "greenfield_inject" => ir.greenfield,
        "non_ast_adapt" => ir.non_ast,
        "scheduled_e_infinity_soak" => !known && ir.soak,
        "verify_on_apply" => ir.verify_apply && !ir.ponytail && !ir.mutate,
        "l5_promote_human" => ir.l5,
        "ponytail_implement" => ir.ponytail && !(known && ir.edit),
        "mutate_via_template" => ir.mutate,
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
    let ir = compile_prompt_ir(&goal.goal, path, name);
    let mut matching: Vec<&'a Playbook> = Vec::new();
    // Linear scan — |P|≤32.
    for p in PLAYBOOKS {
        if p.maturity != PlaybookMaturity::Full {
            continue;
        }
        if !initiation_matches(p, &ir) {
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
    let flags =
        mission_q::state_flags_from_goal(&goal.goal, path, name, goal.force_playbook.is_some());
    let state = mission_q::QState {
        flags,
        ir_lexicon: ir.lexicon_term.is_some(),
        ir_design: ir.design,
        ir_ponytail: ir.ponytail,
        ir_comprehend: ir.comprehend,
    };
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

fn land_pack_call(wid: &str) -> ToolCall {
    ToolCall {
        tool: "pack_context".into(),
        arguments: json!({
            "mode": "land",
            "budget_tokens": LAND_HUB_FLOOR_TOKENS,
            "world_id": wid,
        }),
    }
}

fn roam_pack_call(wid: &str, focus: &str) -> ToolCall {
    ToolCall {
        tool: "pack_context".into(),
        arguments: json!({
            "mode": "roam",
            "world_id": wid,
            "focus": [focus],
        }),
    }
}

fn emit_calls_for(
    p: &Playbook,
    path: &Option<String>,
    name: &Option<String>,
    world_id: Option<&str>,
    goal_text: &str,
    r1b_cheap_first: bool,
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
            let name = name.as_deref().unwrap_or("from_names");
            let mut qargs = json!({ "name": name });
            let pack_path = if let Some(p) = path.as_deref() {
                qargs["path"] = json!(p);
                p
            } else {
                "crates/symbotree-daemon/src/allowlist.rs"
            };
            let mut calls = vec![ToolCall {
                tool: "query_ast_node".into(),
                arguments: qargs,
            }];
            // Comprehend+known: R1 pack after locate. Name-only search stays 1-call.
            if comprehend_intent(&goal_text.to_ascii_lowercase()) && path.is_some() {
                calls.push(ToolCall {
                    tool: "pack_context".into(),
                    arguments: json!({
                        "mode": "comprehend",
                        "path": pack_path,
                    }),
                });
            }
            calls
        }
        "comprehend_known_file" => {
            let path = path
                .as_deref()
                .unwrap_or("crates/symbotree-daemon/src/mission_compiler.rs");
            if r1b_cheap_first {
                Vec::new()
            } else {
                vec![ToolCall {
                    tool: "pack_context".into(),
                    arguments: json!({
                        "mode": "comprehend",
                        "path": path,
                    }),
                }]
            }
        }
        "council_design" => {
            // Design pack: comprehend the bound FILE. Query only when ::name
            // is already known. Never land. Never execute_ast_surgery.
            let path = path
                .as_deref()
                .unwrap_or("crates/symbotree-daemon/src/mission_compiler.rs");
            let mut calls = Vec::new();
            if let Some(name) = name.as_deref().filter(|n| !n.is_empty()) {
                calls.push(ToolCall {
                    tool: "query_ast_node".into(),
                    arguments: json!({ "path": path, "name": name }),
                });
            }
            calls.push(ToolCall {
                tool: "pack_context".into(),
                arguments: json!({
                    "mode": "comprehend",
                    "path": path,
                    "note": "AGENT-3721 council_design: Design pack; never land; never execute_ast_surgery. Upgrade path = ponytail_implement / Job A after a new implement/edit goal."
                }),
            });
            calls
        }
        "explore_unknown_crate" => {
            // AGENT-3732: never land-then-roam the WORLD-4005 PEG
            // `<source_FILE_not_directory>`. Bound FILE → comprehend; unbound
            // → land at the measured hub floor only (roam binds from hubs[0]).
            if let Some(p) = path
                .as_deref()
                .filter(|s| is_source_path_token(s))
                .filter(|_| name.as_deref().is_none_or(|n| n.is_empty()))
            {
                vec![ToolCall {
                    tool: "pack_context".into(),
                    arguments: json!({
                        "mode": "comprehend",
                        "path": p,
                    }),
                }]
            } else {
                vec![land_pack_call(wid)]
            }
        }
        "heavy_roam_explore" => vec![
            land_pack_call(wid),
            roam_pack_call(wid, "crates/symbotree-daemon/src/world.rs"),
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
        "world_navigate" => {
            // AGENT-3740: two-name connect/trace reuses this rail without land.
            if graph_path_intent(goal_text) {
                if let Some((from, to)) = graph_path_endpoints(goal_text) {
                    let q = |ep: &GraphEndpoint| {
                        let mut qargs = json!({ "name": ep.name });
                        if let Some(p) = ep.path.as_deref() {
                            qargs["path"] = json!(p);
                        }
                        ToolCall {
                            tool: "query_ast_node".into(),
                            arguments: qargs,
                        }
                    };
                    return vec![
                        q(&from),
                        q(&to),
                        ToolCall {
                            tool: "pack_context".into(),
                            arguments: json!({
                                "mode": "travel",
                                "from": from.travel_token(),
                                "to": to.travel_token(),
                                "policy": "fast",
                            }),
                        },
                    ];
                }
            }
            vec![
                land_pack_call(wid),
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
            ]
        }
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
        "ponytail_implement" => {
            // Ponytail ladder rung 2 (does it already exist?): query + comprehend.
            // Surgery is the upgrade path after reuse — never emit it first.
            let path = path
                .as_deref()
                .unwrap_or("crates/symbotree-daemon/src/mission_compiler.rs");
            let name = name.as_deref().unwrap_or("compile_mission");
            vec![
                ToolCall {
                    tool: "query_ast_node".into(),
                    arguments: json!({ "path": path, "name": name }),
                },
                ToolCall {
                    tool: "pack_context".into(),
                    arguments: json!({
                        "mode": "comprehend",
                        "path": path,
                        "note": "AGENT-3719 Ponytail: reuse check before Mut; never land; never surgery-first. Upgrade path = Job A / mutate_via_template after the ladder."
                    }),
                },
            ]
        }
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
                    arguments: surgery_apply_arguments(
                        name,
                        kind,
                        "AGENT-3715 / KERNEL-4204 Fluency K_core Mut; dry_run never writes; apply only after verify_passed. Address by node_id/hash — never path.",
                    ),
                },
                ToolCall {
                    tool: "query_ast_node".into(),
                    arguments: json!({ "path": path, "name": name }),
                },
                ToolCall {
                    tool: "execute_ast_surgery".into(),
                    arguments: surgery_apply_arguments(
                        name,
                        kind,
                        "AGENT-3709 / KERNEL-4204: Verify bundle after Mut dry_run; Verify-fail/timeout ⇒ applied=0. Pass apply=true only after verify_passed. Pathless apply.",
                    ),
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
                    arguments: surgery_apply_arguments(
                        "FileRoot",
                        "empty_module",
                        "AGENT-3705 / KERNEL-4204 New≡Inject(H_file); observe notes the file; apply by node_id/hash — never path. Pass apply=true after dry_run",
                    ),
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
                    arguments: {
                        let mut args = surgery_apply_arguments(
                            name,
                            "ast_splice_v1",
                            "AGENT-3706 / KERNEL-4204 novel rail; Prefer K_core template when kind exists (RawSQL→parameterized_query). Deny⇒rollback applied=0. Pathless apply.",
                        );
                        args["smt_gate"] = json!(true);
                        args["splice_ir"] = json!({
                            "schema": "ast_splice_v1",
                            "language": "rust",
                            "plan": "block_wrap",
                            "cst_kinds": ["block", "expr"]
                        });
                        args
                    },
                },
            ]
        }
        "non_ast_adapt" => {
            vec![ToolCall {
                tool: "execute_ast_surgery".into(),
                arguments: {
                    let mut args = surgery_apply_arguments(
                        "FileRoot",
                        "media_adapter_v1",
                        "AGENT-3707 / KERNEL-4204 NonAst rail; refuse lockfiles; prefer AST Mut for .rs/.py; no freeform dump. Pathless apply.",
                    );
                    args["media_patch"] = json!({
                        "schema": "media_adapter_v1",
                        "media": "json",
                        "ops": [{"op": "replace", "path": "/version", "value": 2}],
                        "schema_required": ["name", "version"]
                    });
                    args
                },
            }]
        }
        "scheduled_e_infinity_soak" => {
            // Land once, then ≤7 force-unseen roam turns (total ≤8 soak turns).
            // Agents stop early when e_infinity.meets_floor or soak_aborted_overload.
            let mut calls = vec![land_pack_call(wid)];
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
                    arguments: surgery_apply_arguments(
                        name,
                        "parameterized_query",
                        "AGENT-3709 / KERNEL-4204: Verify bundle before durable apply; dry_run never writes; Verify-fail/timeout ⇒ applied=0 persisted=false escape=0 (fail-closed). Pass apply=true only after verify_passed. Pathless apply.",
                    ),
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
        continued: false,
        continuation_kind: None,
        prompt_ir: None,
    }
}

fn last_was_r1b_cheap_first(last: &Value) -> bool {
    last.get("recovery_hint")
        .and_then(|h| h.get("action"))
        .and_then(Value::as_str)
        == Some("r1b_cheap_first")
}

fn last_reply_present(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Object(m) if m.is_empty() => false,
        Value::String(s) if s.trim().is_empty() => false,
        _ => true,
    }
}

fn json_bool(v: &Value, k: &str) -> bool {
    v.get(k).and_then(|x| x.as_bool()).unwrap_or(false)
}

fn is_placeholder(v: &Value) -> bool {
    v.as_str()
        .is_some_and(|s| s.starts_with('<') && s.ends_with('>'))
}

fn is_world_nav_mode(mode: Option<&str>) -> bool {
    matches!(
        mode,
        Some("land" | "roam" | "travel" | "probe" | "quest" | "evolve" | "merge")
    )
}

/// CTXPACK-4301/4304 monotone integers already on pack/query replies. Fail-closed: missing key is None.
fn json_u64_meter(v: &Value, key: &str) -> Option<u64> {
    let n = v.get(key)?;
    if n.is_null() {
        return None;
    }
    if let Some(u) = n.as_u64() {
        return Some(u);
    }
    n.as_i64().and_then(|i| u64::try_from(i).ok())
}

fn last_reply_meter_max(last: &Value) -> Option<u64> {
    let from = |obj: &Value| -> Option<u64> {
        match (
            json_u64_meter(obj, "tokens_per_goal"),
            json_u64_meter(obj, "would_have_raw_tokens"),
        ) {
            (None, None) => None,
            (a, b) => Some(a.unwrap_or(0).max(b.unwrap_or(0))),
        }
    };
    from(last).or_else(|| last.get("get_session").and_then(from))
}

fn last_reply_hot_meters(last: &Value) -> bool {
    last_reply_meter_max(last).is_some_and(|n| n >= PHASE_BOUNDARY_COMPACT_TOKEN_BOUND)
}

fn remaining_world_nav(calls: &[ToolCall]) -> bool {
    calls.iter().any(|c| is_world_nav_mode(call_mode(c)))
}

/// AGENT-3741: phase cut, not every hop. World-nav with remaining next_calls never hints (R5).
fn is_phase_boundary_compact(kind: &str, calls: &[ToolCall], last_call: Option<&ToolCall>) -> bool {
    if remaining_world_nav(calls) {
        return false;
    }
    match kind {
        "done" | "named_miss" | "same_payload_retry" | "narrow_clamp" => true,
        _ if calls.is_empty() => true,
        "advance" => {
            last_call.is_some_and(|prev| is_world_nav_mode(call_mode(prev)))
                && calls
                    .first()
                    .is_some_and(|n| !is_world_nav_mode(call_mode(n)))
        }
        _ => false,
    }
}

fn maybe_attach_phase_boundary_compact(
    mut hint: Value,
    kind: &str,
    calls: &[ToolCall],
    last: &Value,
    last_call: Option<&ToolCall>,
) -> Value {
    if !is_phase_boundary_compact(kind, calls, last_call) || !last_reply_hot_meters(last) {
        return hint;
    }
    let Some(obj) = hint.as_object_mut() else {
        return hint;
    };
    obj.insert("phase_boundary_compact".into(), Value::Bool(true));
    let note = obj
        .get("note")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let appended = if note.is_empty() {
        PHASE_BOUNDARY_COMPACT_HINT.to_string()
    } else {
        format!("{note} {PHASE_BOUNDARY_COMPACT_HINT}")
    };
    obj.insert("note".into(), Value::String(appended));
    hint
}

fn source_file_token(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() || (t.starts_with('<') && t.ends_with('>')) {
        return None;
    }
    if t == crate::e_infinity_cov::SOAK_FORCE_UNSEEN_FOCUS {
        return None;
    }
    if is_source_path_token(t) {
        Some(t.to_string())
    } else {
        None
    }
}

/// Land/roam MCP replies flatten fields (no nested `arguments`). Pick a FILE hub.
fn hub_file_from_reply(last: &Value) -> Option<String> {
    let from = |v: &Value| v.as_str().and_then(source_file_token);
    if let Some(s) = last.pointer("/hubs/0/path").and_then(from) {
        return Some(s);
    }
    if let Some(ids) = last
        .pointer("/e_infinity/unique_hub_ids")
        .and_then(Value::as_array)
    {
        for id in ids {
            if let Some(s) = from(id) {
                return Some(s);
            }
        }
    }
    if let Some(s) = last.pointer("/patch/0/path").and_then(from) {
        return Some(s);
    }
    last.pointer("/focus/0").and_then(from)
}

fn focus_is_soak(args: &Value) -> bool {
    args.get("focus")
        .and_then(|f| f.get(0))
        .and_then(|v| v.as_str())
        == Some(crate::e_infinity_cov::SOAK_FORCE_UNSEEN_FOCUS)
}

fn comprehend_hub_file(path: &str, last: &Value, goal: &MissionGoal) -> ToolCall {
    let mut args = json!({ "mode": "comprehend", "path": path });
    let wid = last
        .get("world_id")
        .and_then(|w| w.as_str())
        .or(goal.world_id.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(w) = wid {
        args["world_id"] = json!(w);
    }
    ToolCall {
        tool: "pack_context".into(),
        arguments: args,
    }
}

fn continuation_world_id(last: &Value, goal: &MissionGoal) -> String {
    last.get("world_id")
        .and_then(|w| w.as_str())
        .or(goal.world_id.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("mission-3702")
        .to_string()
}

fn roam_hub_file(path: &str, last: &Value, goal: &MissionGoal) -> ToolCall {
    roam_pack_call(&continuation_world_id(last, goal), path)
}

/// Roam whose focus is still a PEG / empty / not a source FILE.
fn roam_focus_unbound(call: &ToolCall) -> bool {
    if call_mode(call) != Some("roam") {
        return false;
    }
    if focus_is_soak(&call.arguments) {
        return false;
    }
    let Some(focus) = call.arguments.get("focus") else {
        return true;
    };
    let Some(arr) = focus.as_array() else {
        return true;
    };
    arr.is_empty()
        || arr
            .iter()
            .all(|v| v.as_str().and_then(source_file_token).is_none())
}

fn land_zero_hubs_hint() -> Value {
    json!({
        "action": "name_source_FILE_or_raise_land_budget",
        "note": "AGENT-3732: land yielded 0 hubs; never roam <source_FILE_not_directory>. Bind a source FILE or recompile land with budget_tokens >= 3656.",
        "budget_tokens": LAND_HUB_FLOOR_TOKENS,
    })
}

/// LIVE-0005 named zero-match is `ok=true` + `not_found=true` (not a refuse).
/// AGENT-3718: that honesty is a continuation, not an unbound edit-pack.
fn is_named_miss(last: &Value) -> bool {
    if json_bool(last, "not_found") {
        return true;
    }
    last.get("match_count").and_then(|v| v.as_u64()) == Some(0) && last.get("name").is_some()
}

fn graph_path_query_ambiguous(last: &Value) -> bool {
    let n = last
        .get("match_count")
        .and_then(|v| v.as_u64())
        .or_else(|| {
            last.get("matches")
                .and_then(|m| m.as_array())
                .map(|a| a.len() as u64)
        });
    n.is_some_and(|c| c > 1)
}

fn named_miss_comprehend(last: &Value) -> Option<ToolCall> {
    let path = last
        .get("path")
        .and_then(|p| p.as_str())
        .filter(|s| !s.is_empty())?;
    Some(ToolCall {
        tool: "pack_context".into(),
        arguments: json!({
            "mode": "comprehend",
            "path": path,
        }),
    })
}

fn edit_unbound(call: &ToolCall) -> bool {
    if call_mode(call) != Some("edit") {
        return false;
    }
    let hash_unbound = call
        .arguments
        .get("hash")
        .map(is_placeholder)
        .unwrap_or(true);
    let nid_unbound = match call.arguments.get("node_id") {
        None => true,
        Some(v) if is_placeholder(v) => true,
        Some(_) => false,
    };
    hash_unbound || nid_unbound
}

fn extract_hash_node(last: &Value) -> (Option<String>, Option<i64>) {
    let from_match = last
        .get("matches")
        .and_then(|m| m.as_array())
        .and_then(|a| a.first());
    let hash = last
        .get("hash")
        .and_then(|h| h.as_str())
        .filter(|s| !s.is_empty() && !s.starts_with('<'))
        .map(str::to_string)
        .or_else(|| {
            from_match
                .and_then(|m| m.get("hash"))
                .and_then(|h| h.as_str())
                .map(str::to_string)
        });
    let node_id = last.get("node_id").and_then(|n| n.as_i64()).or_else(|| {
        from_match
            .and_then(|m| m.get("node_id"))
            .and_then(|n| n.as_i64())
    });
    (hash, node_id)
}

/// KERNEL-4204: Fluency planned apply is pathless. Observe may still carry path.
fn strip_apply_path(args: &mut Value) {
    if let Some(obj) = args.as_object_mut() {
        obj.remove("path");
        obj.remove("paths");
    }
}

/// Planned `execute_ast_surgery` args: `node_id`+`hash`, never filesystem path.
fn surgery_apply_arguments(
    target_name: impl Into<String>,
    replacement_kind: impl Into<String>,
    note: impl Into<String>,
) -> Value {
    json!({
        "target_name": target_name.into(),
        "replacement_kind": replacement_kind.into(),
        "dry_run": true,
        "node_id": "<node_id_from_query>",
        "hash": "<H_node_from_query>",
        "note": note.into(),
    })
}

fn bind_placeholders(call: &ToolCall, last: &Value) -> ToolCall {
    let (hash, node_id) = extract_hash_node(last);
    let mut args = call.arguments.clone();
    if call.tool == "execute_ast_surgery" {
        strip_apply_path(&mut args);
    }
    if let Some(h) = hash {
        if args.get("hash").is_none() || args.get("hash").is_some_and(is_placeholder) {
            args["hash"] = json!(h);
        }
    }
    if let Some(nid) = node_id {
        if args.get("node_id").is_none() || args.get("node_id").is_some_and(is_placeholder) {
            args["node_id"] = json!(nid);
        }
    }
    // AGENT-3720: bind a discovered hub file into a still-placeholder `focus`
    // (e.g. `world_navigate`'s roam step ships `focus: ["<source_FILE>"]`).
    // Never overwrite an already-concrete focus and never touch the soak token.
    if !focus_is_soak(&args) {
        if let Some(file) = hub_file_from_reply(last) {
            let needs = match args.get("focus") {
                None => call_mode(call) == Some("roam"),
                Some(focus) => focus
                    .as_array()
                    .is_some_and(|a| a.is_empty() || a.iter().any(is_placeholder)),
            };
            if needs {
                args["focus"] = json!([file]);
            }
        }
    }
    ToolCall {
        tool: call.tool.clone(),
        arguments: args,
    }
}

fn call_fingerprint(call: &ToolCall) -> String {
    let mut args = call.arguments.clone();
    if let Some(obj) = args.as_object_mut() {
        obj.remove("note");
    }
    format!("{}:{args}", call.tool)
}

/// Canonical first-call matcher: strip goal-specific fills, keep tool + mode /
/// name-required. Reuses [`call_fingerprint`] (no second algebra).
fn matcher_call(call: &ToolCall) -> ToolCall {
    let mut arguments = Value::Object(Map::new());
    if let Some(obj) = call.arguments.as_object() {
        let mut keys: Vec<&String> = obj.keys().collect();
        keys.sort();
        let out = arguments.as_object_mut().expect("object");
        for k in keys {
            if MATCHER_STRIP.contains(&k.as_str()) {
                continue;
            }
            if MATCHER_NAME_REQUIRED.contains(&k.as_str()) {
                out.insert(k.clone(), json!(true));
            } else {
                out.insert(k.clone(), obj[k].clone());
            }
        }
    }
    ToolCall {
        tool: call.tool.clone(),
        arguments,
    }
}

/// AGENT-3742: fingerprint of a `next_calls[0]` matcher (stable across path/name fills).
pub fn matcher_fingerprint(call: &ToolCall) -> String {
    call_fingerprint(&matcher_call(call))
}

fn playbook_canonical_first_call(p: &Playbook) -> Option<ToolCall> {
    emit_calls_for(p, &None, &None, None, "", false)
        .into_iter()
        .next()
}

fn mcp_tool_descriptor_fingerprint(tool: &crate::mcp::McpTool) -> String {
    let mut props: Vec<String> = tool
        .input_schema
        .get("properties")
        .and_then(|p| p.as_object())
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default();
    props.sort();
    format!("{}:{}", tool.name, Value::from(props))
}

/// AGENT-3742 sidecar JSON (`playbooks` + optional soak `mcp_tools`). Not a playbook.
pub fn playbook_fingerprint_sidecar() -> Value {
    let playbooks: Vec<Value> = PLAYBOOKS
        .iter()
        .map(|p| {
            let fingerprint = playbook_canonical_first_call(p)
                .map(|c| matcher_fingerprint(&c))
                .unwrap_or_default();
            json!({ "id": p.id, "fingerprint": fingerprint })
        })
        .collect();
    let mcp_tools: Vec<Value> = crate::mcp::mcp_tools()
        .into_iter()
        .map(|t| {
            json!({
                "name": t.name,
                "fingerprint": mcp_tool_descriptor_fingerprint(&t)
            })
        })
        .collect();
    json!({
        "ticket": PLAYBOOKS_FINGERPRINT_TICKET,
        "research": "WORLD-4010 §3.12 / §7 hooks.metadata.json",
        "algebra": "call_fingerprint after matcher canonicalize (strip path/hash/node_id/world_id/from/to/focus/since/note/media_patch/splice_ir/target_name; name is required-bool)",
        "catalog_size": PLAYBOOKS.len(),
        "playbooks": playbooks,
        "mcp_tools": mcp_tools
    })
}

/// True when committed sidecar `playbooks` map equals live `PLAYBOOKS` first-call matchers.
pub fn playbook_fingerprints_match_sidecar(sidecar: &Value) -> bool {
    let Some(rows) = sidecar.get("playbooks").and_then(|v| v.as_array()) else {
        return false;
    };
    if rows.len() != PLAYBOOKS.len() {
        return false;
    }
    let mut committed = std::collections::BTreeMap::<String, String>::new();
    for row in rows {
        let Some(id) = row.get("id").and_then(|v| v.as_str()) else {
            return false;
        };
        let Some(fp) = row.get("fingerprint").and_then(|v| v.as_str()) else {
            return false;
        };
        if committed.insert(id.to_string(), fp.to_string()).is_some() {
            return false;
        }
    }
    PLAYBOOKS.iter().all(|p| {
        playbook_canonical_first_call(p)
            .map(|c| matcher_fingerprint(&c))
            .as_deref()
            == committed.get(p.id).map(String::as_str)
    })
}

fn call_mode(call: &ToolCall) -> Option<&str> {
    call.arguments.get("mode").and_then(|m| m.as_str())
}

fn infer_last_call(goal: &MissionGoal, last: &Value) -> Option<ToolCall> {
    if let Some(c) = goal.last_call.as_ref() {
        if !c.tool.trim().is_empty() {
            return Some(c.clone());
        }
    }
    if let Some(tool) = last.get("tool").and_then(|t| t.as_str()) {
        if tool != "mission_compiler" && !tool.is_empty() {
            let nested = last.get("arguments").cloned().unwrap_or_else(|| json!({}));
            let nested_empty = nested.as_object().map(|o| o.is_empty()).unwrap_or(true);
            // AGENT-3720 root-cause fix: real MCP pack_context/query_ast_node
            // replies flatten mode/path/focus at the top level (no nested
            // `arguments`). Treating `tool` alone as proof of a
            // fully-described call threw away every real field
            // (mode/path/threshold/focus/hash/node_id) and reconstructed an
            // empty ToolCall{arguments:{}}, which made `planned_index` /
            // `call_fingerprint` / `narrow_clamp` / `lower_threshold` reason
            // about the wrong step (or emit a call missing its own mode).
            // Only trust the bare `tool`+`arguments` shape when there is
            // nothing flattened to rebuild from.
            let can_rebuild = last.get("mode").is_some()
                || last.get("path").is_some()
                || last.get("paths").is_some()
                || last.get("focus").is_some();
            if !nested_empty || !can_rebuild {
                return Some(ToolCall {
                    tool: tool.into(),
                    arguments: nested,
                });
            }
        }
    }
    if last.get("matches").is_some()
        || (last.get("hash").is_some() && last.get("mode").and_then(|m| m.as_str()) != Some("edit"))
    {
        let mut args = json!({});
        if let Some(p) = last.get("path") {
            args["path"] = p.clone();
        }
        if let Some(n) = last.get("name") {
            args["name"] = n.clone();
        }
        return Some(ToolCall {
            tool: "query_ast_node".into(),
            arguments: args,
        });
    }
    if let Some(mode) = last.get("mode").and_then(|m| m.as_str()) {
        let mut args = json!({ "mode": mode });
        for k in [
            "path",
            "paths",
            "threshold",
            "world_id",
            "focus",
            "hash",
            "node_id",
            "budget_tokens",
        ] {
            if let Some(v) = last.get(k) {
                args[k] = v.clone();
            }
        }
        return Some(ToolCall {
            tool: "pack_context".into(),
            arguments: args,
        });
    }
    None
}

fn lower_threshold(call: &ToolCall) -> Option<ToolCall> {
    if call.tool != "pack_context" {
        return None;
    }
    let mut args = call.arguments.clone();
    let thr = args
        .get("threshold")
        .and_then(Value::as_f64)
        .unwrap_or(80.0);
    let next = if thr > 60.0 {
        60.0
    } else if thr > 40.0 {
        40.0
    } else {
        return None;
    };
    args["threshold"] = json!(next);
    Some(ToolCall {
        tool: call.tool.clone(),
        arguments: args,
    })
}

fn narrow_clamp(call: &ToolCall) -> Option<ToolCall> {
    if call.tool != "pack_context" {
        return None;
    }
    let mut args = call.arguments.clone();
    if let Some(paths) = args.get("paths").and_then(Value::as_array).cloned() {
        if paths.len() > 1 {
            args["paths"] = json!([paths[0].clone()]);
            if let Some(obj) = args.as_object_mut() {
                obj.remove("path");
            }
            return Some(ToolCall {
                tool: call.tool.clone(),
                arguments: args,
            });
        }
    }
    let thr = args
        .get("threshold")
        .and_then(Value::as_f64)
        .unwrap_or(80.0);
    if thr < 95.0 {
        args["threshold"] = json!(95.0);
        return Some(ToolCall {
            tool: call.tool.clone(),
            arguments: args,
        });
    }
    None
}

/// AGENT-3721 Phase 4: last pack was Council (note / playbook_id / Design IR).
/// Used to hand off to ponytail on a *new* implement goal without treating the
/// Council comprehend as ponytail exhaustion (which would silently `done`).
fn is_council_pack(last_call: Option<&ToolCall>, last: &Value) -> bool {
    let note_has_council = |v: &Value| {
        v.get("note")
            .and_then(|n| n.as_str())
            .is_some_and(|n| n.contains("council_design"))
    };
    if last_call.is_some_and(|c| note_has_council(&c.arguments)) {
        return true;
    }
    if last.get("playbook_id").and_then(|p| p.as_str()) == Some("council_design") {
        return true;
    }
    if last
        .get("prompt_ir")
        .and_then(|p| p.get("mode"))
        .and_then(|m| m.as_str())
        == Some("Design")
    {
        return true;
    }
    note_has_council(last) || last.get("arguments").is_some_and(note_has_council)
}

fn recovery_hint_call(last: &Value) -> Option<ToolCall> {
    let nc = last.get("recovery_hint")?.get("next_call")?;
    let tool = nc.get("tool")?.as_str()?;
    if tool.is_empty() || tool == "mission_compiler" {
        return None;
    }
    let mut args = nc.get("arguments").cloned().unwrap_or_else(|| json!({}));
    // KERNEL-4204: recovery may still echo a planned path; apply wire is pathless.
    if tool == "execute_ast_surgery" {
        strip_apply_path(&mut args);
        if args.get("node_id").is_none() {
            args["node_id"] = json!("<node_id_from_query>");
        }
        if args.get("hash").is_none() {
            args["hash"] = json!("<H_node_from_query>");
        }
    }
    Some(ToolCall {
        tool: tool.into(),
        arguments: args,
    })
}

fn planned_index(planned: &[ToolCall], last: &ToolCall) -> Option<usize> {
    // AGENT-3740: two query_ast_node steps share a tool and have no mode.
    // Match on `name` first so a reply that fills `path` still advances.
    if last.tool == "query_ast_node" {
        if let Some(name) = last
            .arguments
            .get("name")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
        {
            if let Some(i) = planned.iter().position(|c| {
                c.tool == "query_ast_node"
                    && c.arguments.get("name").and_then(|v| v.as_str()) == Some(name)
            }) {
                return Some(i);
            }
        }
    }
    if let Some(i) = planned
        .iter()
        .position(|c| call_fingerprint(c) == call_fingerprint(last))
    {
        return Some(i);
    }
    let mode = call_mode(last);
    planned
        .iter()
        .position(|c| c.tool == last.tool && (mode.is_none() || call_mode(c) == mode))
}

#[allow(clippy::too_many_arguments)]
fn continuation_reply(
    playbook_id: Option<&'static str>,
    next_calls: Vec<ToolCall>,
    known: bool,
    q: QHonesty,
    kind: &'static str,
    ok: bool,
    refuse_code: Option<&'static str>,
    recovery_hint: Value,
    stop_when: Option<&'static str>,
    steps: Vec<MissionStep>,
    maturity: &'static str,
) -> MissionReply {
    let land_emitted = calls_emit_land(&next_calls);
    let j_estimate = match kind {
        "same_payload_retry" | "done" | "continuation_unavailable" => Some(0.0),
        _ => Some(CONTINUATION_J_HAT),
    };
    MissionReply {
        ok,
        ticket: MISSION_TICKET,
        playbook_id,
        next_calls,
        j_estimate,
        stop_when,
        recovery_hint,
        refuse_if: vec!["same_payload_retry", "land_on_known_symbol"],
        refuse_code,
        mission_steps: steps,
        mcp_tools_new: 0,
        maturity_sha256_pin: MATURITY_SHA256_PIN,
        weight_source: weight_source_pin(),
        land_emitted,
        known_symbol: known,
        playbook_maturity: maturity,
        select_complexity: "O(|P|), |P|<=32",
        q,
        continued: true,
        continuation_kind: Some(kind),
        prompt_ir: None,
    }
}

/// AGENT-3717: unique next call from last MCP honesty fields (refuse-as-playbook).
fn compile_continuation(goal: &MissionGoal, last: &Value) -> MissionReply {
    let (path, name) = resolve_known_symbol(goal);
    let known = path.is_some() && name.is_some();
    let selected = select_playbook(goal, &path, &name).ok();
    let (playbook, q) = match selected {
        Some((p, qh)) => (Some(p), qh),
        None => (None, QHonesty::default()),
    };
    let effective = if known {
        match playbook {
            Some(p)
                if keep_selected_on_known(p.id, &goal.goal) || p.id == "locate_known_symbol" =>
            {
                Some(p)
            }
            Some(_) | None => PLAYBOOKS
                .iter()
                .find(|p| p.id == "locate_edit_known_symbol"),
        }
    } else {
        playbook
    };
    let planned = effective
        .map(|p| emit_calls_for(p, &path, &name, goal.world_id.as_deref(), &goal.goal, false))
        .unwrap_or_default();
    let steps = effective
        .map(|p| build_steps(p.body_steps))
        .unwrap_or_else(|| vec![MissionStep::Init]);
    let maturity = if effective.is_some() { "full" } else { "n/a" };
    let pid = effective.map(|p| p.id);
    let stop = effective.map(|p| p.stop_when);
    let last_call = infer_last_call(goal, last);

    let finish = |calls: Vec<ToolCall>,
                  kind: &'static str,
                  ok: bool,
                  refuse: Option<&'static str>,
                  hint: Value| {
        let hint =
            maybe_attach_phase_boundary_compact(hint, kind, &calls, last, last_call.as_ref());
        let mut reply = continuation_reply(
            pid,
            calls,
            known,
            q.clone(),
            kind,
            ok,
            refuse,
            hint,
            stop,
            steps.clone(),
            maturity,
        );
        if known && reply.land_emitted {
            reply.ok = false;
            reply.refuse_code = Some("land_on_known_symbol");
            reply.next_calls = vec![];
            reply.j_estimate =
                Some(optimal_cost(Job::LocateEditKnownSymbol).j() + LAND_ON_KNOWN_DELTA_J_FLOOR);
            reply.recovery_hint = json!({
                "action": "use_r3_query_edit",
                "next_call": { "tool": "query_ast_node", "arguments": { "path": path, "name": name } },
                "delta_j_floor": LAND_ON_KNOWN_DELTA_J_FLOOR,
            });
        }
        reply
    };

    let same_or_emit = |proposed: ToolCall, kind: &'static str, hint: Value| {
        if let Some(prev) = last_call.as_ref() {
            if call_fingerprint(prev) == call_fingerprint(&proposed) {
                return finish(
                    vec![],
                    "same_payload_retry",
                    false,
                    Some("same_payload_retry"),
                    json!({
                        "action": "do_not_retry_same_payload",
                        "note": "AGENT-3717: clamped/context_loss/refuse must change the call; never re-request the same payload.",
                        "last_fingerprint": call_fingerprint(prev),
                    }),
                );
            }
        }
        finish(vec![proposed], kind, true, None, hint)
    };

    // AGENT-3733: prior compile said raw-read. A follow-up last-reply means
    // the session continues — pack (schema prefix now amortized).
    if last_was_r1b_cheap_first(last) {
        if let Some(first) = planned.first() {
            return same_or_emit(
                first.clone(),
                "advance",
                json!({
                    "action": "follow_next_calls_in_order",
                    "note": "CTXPACK-1802 R1b follow-up: session continues → pack_context mode=comprehend. Do not advertise raw-read again.",
                }),
            );
        }
    }

    if json_bool(last, "context_loss") {
        if let Some(prev) = last_call.as_ref() {
            if let Some(next) = lower_threshold(prev) {
                return same_or_emit(
                    next,
                    "lower_threshold",
                    json!({
                        "action": "follow_next_calls_in_order",
                        "note": "AGENT-3717 R4b: context_loss=true → lower threshold; never reason from the lossy stream.",
                    }),
                );
            }
        }
        return finish(
            vec![],
            "same_payload_retry",
            false,
            Some("same_payload_retry"),
            json!({
                "action": "do_not_retry_same_payload",
                "note": "context_loss=true at threshold floor 40; do not re-request or reason from the stream.",
            }),
        );
    }

    if json_bool(last, "clamped") {
        let last_mode = last.get("mode").and_then(|m| m.as_str());
        let prev_mode = last_call.as_ref().and_then(call_mode);
        // AGENT-3720: land/roam/travel/probe/quest/evolve/merge ship `focus` +
        // `budget_tokens`, never `paths`/`threshold` — narrow_clamp's trim is a
        // silent no-op on them (it would just tack a meaningless threshold=95
        // onto a land/roam call and re-emit the same oversized shape). Fall
        // through to the ordinary advance/continuation path instead.
        if !is_world_nav_mode(last_mode) && !is_world_nav_mode(prev_mode) {
            if let Some(prev) = last_call.as_ref() {
                if let Some(next) = narrow_clamp(prev) {
                    return same_or_emit(
                        next,
                        "narrow_clamp",
                        json!({
                            "action": "follow_next_calls_in_order",
                            "note": "AGENT-3717 R5: clamped=true → fewer paths or threshold>=95; never the same payload.",
                        }),
                    );
                }
            }
            return finish(
                vec![],
                "same_payload_retry",
                false,
                Some("same_payload_retry"),
                json!({
                    "action": "do_not_retry_same_payload",
                    "note": "clamped=true with no remaining narrow (single path, threshold>=95). Use query_ast_node(name)→edit, do not re-request.",
                }),
            );
        }
    }

    let looks_like_edit =
        last.get("bytes").is_some() || last.get("mode").and_then(|m| m.as_str()) == Some("edit");
    if looks_like_edit {
        if let Some(surg) = planned.iter().find(|c| c.tool == "execute_ast_surgery") {
            return same_or_emit(
                bind_placeholders(surg, last),
                "bind_surgery",
                json!({
                    "action": "follow_next_calls_in_order",
                    "note": "AGENT-3717 / KERNEL-4204: edit bytes in hand → execute_ast_surgery dry_run with node_id/hash; never path. Apply only after verify.",
                }),
            );
        }
    }

    let (hash, node_id) = extract_hash_node(last);
    if hash.is_some() && node_id.is_some() {
        if let Some(edit) = planned
            .iter()
            .find(|c| c.tool == "pack_context" && call_mode(c) == Some("edit"))
        {
            return same_or_emit(
                bind_placeholders(edit, last),
                "bind_edit",
                json!({
                    "action": "follow_next_calls_in_order",
                    "note": "AGENT-3717: query hash+node_id bound into pack_context mode=edit. Do not land.",
                }),
            );
        }
    }

    if is_named_miss(last) {
        if let Some(next) = named_miss_comprehend(last) {
            return same_or_emit(
                next,
                "named_miss",
                json!({
                    "action": "retry_with_correct_name_or_comprehend",
                    "note": "AGENT-3718: LIVE-0005 named miss (ok=true not_found=true) is not an edit bind. Comprehend the file; never emit <H_node_from_query> placeholders.",
                }),
            );
        }
    }

    if graph_path_intent(&goal.goal) && (is_named_miss(last) || graph_path_query_ambiguous(last)) {
        if let Some(next) = named_miss_comprehend(last) {
            return same_or_emit(
                next,
                "named_miss",
                json!({
                    "action": "retry_with_correct_name_or_comprehend",
                    "note": "AGENT-3740 / AGENT-3718: 0 or N>1 hits → named_miss comprehend; never a dangling INFERRED hop.",
                }),
            );
        }
        return finish(
            vec![],
            "named_miss",
            false,
            Some("named_miss"),
            json!({
                "action": "retry_with_correct_name_or_comprehend",
                "note": "AGENT-3740 / AGENT-3718: unresolved or AMBIGUOUS connect/trace name; never emit travel placeholders or INFERRED identity.",
            }),
        );
    }

    if last.get("ok") == Some(&json!(false)) {
        if let Some(next) = recovery_hint_call(last) {
            return same_or_emit(
                next,
                "recovery_hint",
                json!({
                    "action": "follow_next_calls_in_order",
                    "note": "AGENT-3717: structured refuse is the next playbook — emit recovery_hint.next_call.",
                    "from_refuse_code": last.get("refuse_code"),
                }),
            );
        }
    }

    // AGENT-3721 Phase 4: new implement/yagni goal after a Council pack starts
    // ponytail's reuse query. Never surgery. Same design goal does not take
    // this branch (pid stays council_design → done below).
    if pid == Some("ponytail_implement") && is_council_pack(last_call.as_ref(), last) {
        if let Some(first) = planned.first() {
            return same_or_emit(
                first.clone(),
                "advance",
                json!({
                    "action": "follow_next_calls_in_order",
                    "note": "AGENT-3721 Phase 4: Council pack complete → ponytail reuse query. Never surgery-first. Same-payload retry still refused.",
                    "upgrade_path": "ponytail_implement",
                }),
            );
        }
    }

    if let Some(prev) = last_call.as_ref() {
        if let Some(idx) = planned_index(&planned, prev) {
            if idx + 1 >= planned.len() {
                // AGENT-3732: explore ships land only. After land, roam the
                // hub FILE — never the PEG. 0 hubs → refuse, do not roam
                // `<source_FILE_not_directory>`.
                if call_mode(prev) == Some("land") {
                    if let Some(file) = hub_file_from_reply(last) {
                        return same_or_emit(
                            roam_hub_file(&file, last, goal),
                            "advance",
                            json!({
                                "action": "follow_next_calls_in_order",
                                "note": "AGENT-3732: land hub identified → pack_context mode=roam on source FILE. Never roam a directory PEG.",
                            }),
                        );
                    }
                    if let Some(p) = path.as_deref().filter(|s| is_source_path_token(s)) {
                        return same_or_emit(
                            comprehend_hub_file(p, last, goal),
                            "advance",
                            json!({
                                "action": "follow_next_calls_in_order",
                                "note": "AGENT-3732: land yielded 0 hubs; skip PEG roam and comprehend the bound FILE.",
                            }),
                        );
                    }
                    return finish(
                        vec![],
                        "continuation_unavailable",
                        false,
                        Some("continuation_unavailable"),
                        land_zero_hubs_hint(),
                    );
                }
                // AGENT-3720: `Nav, Loc, Read` playbooks (explore_unknown_crate /
                // heavy_roam_explore / world_navigate) can only ship land+roam
                // statically in next_calls[] — the Read they promise depends on
                // which hub roam actually surfaces. Complete it instead of
                // silently stopping one step short of body_steps.
                if call_mode(prev) == Some("roam") {
                    if let Some(file) = hub_file_from_reply(last).or_else(|| {
                        prev.arguments
                            .get("focus")
                            .and_then(|f| f.get(0))
                            .and_then(|v| v.as_str())
                            .and_then(source_file_token)
                    }) {
                        return same_or_emit(
                            comprehend_hub_file(&file, last, goal),
                            "advance",
                            json!({
                                "action": "follow_next_calls_in_order",
                                "note": "AGENT-3718: roam hub identified → pack_context mode=comprehend (READ). Do not re-land.",
                            }),
                        );
                    }
                }
                let hint = if pid == Some("council_design") {
                    json!({
                        "action": "stop",
                        "note": "AGENT-3721 Phase 4: council_design pack complete; do not auto-implement. Compile a new implement/yagni goal for ponytail_implement. Never emit execute_ast_surgery from this last-reply.",
                        "upgrade_path": "ponytail_implement",
                        "upgrade_when": "new goal with implement/yagni (not this design goal)",
                    })
                } else {
                    json!({
                        "action": "stop",
                        "note": "AGENT-3717: playbook next_calls exhausted; stop_when reached.",
                    })
                };
                return finish(vec![], "done", true, None, hint);
            }
            let mut next = planned[idx + 1].clone();
            // AGENT-3720: bind hash/node_id/focus placeholders for every mode,
            // not just `edit` — `world_navigate`'s roam step ships
            // `focus: ["<source_FILE>"]` and needs the same treatment.
            next = bind_placeholders(&next, last);
            if roam_focus_unbound(&next) {
                if let Some(p) = path.as_deref().filter(|s| is_source_path_token(s)) {
                    return same_or_emit(
                        comprehend_hub_file(p, last, goal),
                        "advance",
                        json!({
                            "action": "follow_next_calls_in_order",
                            "note": "AGENT-3732: roam focus still a PEG; comprehend the bound FILE instead.",
                        }),
                    );
                }
                return finish(
                    vec![],
                    "continuation_unavailable",
                    false,
                    Some("continuation_unavailable"),
                    land_zero_hubs_hint(),
                );
            }
            if call_mode(&next) == Some("edit") {
                if edit_unbound(&next) {
                    if let Some(miss) = named_miss_comprehend(last) {
                        return same_or_emit(
                            miss,
                            "named_miss",
                            json!({
                                "action": "retry_with_correct_name_or_comprehend",
                                "note": "AGENT-3718: planned edit still has unbound hash/node_id; comprehend the file instead of emitting placeholders.",
                            }),
                        );
                    }
                    return finish(
                        vec![],
                        "named_miss",
                        false,
                        Some("named_miss"),
                        json!({
                            "action": "retry_with_correct_name_or_land_roam",
                            "note": "AGENT-3718: cannot bind edit without hash+node_id and no path to comprehend.",
                        }),
                    );
                }
                return same_or_emit(
                    next,
                    "bind_edit",
                    json!({
                        "action": "follow_next_calls_in_order",
                        "note": "AGENT-3717: advanced to bound pack_context mode=edit.",
                    }),
                );
            }
            return same_or_emit(
                next,
                "advance",
                json!({
                    "action": "follow_next_calls_in_order",
                    "note": "AGENT-3718: advanced to the next unique playbook call (not an edit bind).",
                }),
            );
        }
    }

    // AGENT-3732: explore emits land only, so a later roam reply is not in
    // static next_calls[]. Complete READ from the hub FILE rather than
    // stopping as continuation_unavailable.
    if let Some(prev) = last_call.as_ref() {
        if call_mode(prev) == Some("roam") {
            if let Some(file) = hub_file_from_reply(last).or_else(|| {
                prev.arguments
                    .get("focus")
                    .and_then(|f| f.get(0))
                    .and_then(|v| v.as_str())
                    .and_then(source_file_token)
            }) {
                return same_or_emit(
                    comprehend_hub_file(&file, last, goal),
                    "advance",
                    json!({
                        "action": "follow_next_calls_in_order",
                        "note": "AGENT-3718: roam hub identified → pack_context mode=comprehend (READ). Do not re-land.",
                    }),
                );
            }
        }
        if call_mode(prev) == Some("land") {
            if let Some(file) = hub_file_from_reply(last) {
                return same_or_emit(
                    roam_hub_file(&file, last, goal),
                    "advance",
                    json!({
                        "action": "follow_next_calls_in_order",
                        "note": "AGENT-3732: land hub identified → pack_context mode=roam on source FILE. Never roam a directory PEG.",
                    }),
                );
            }
            return finish(
                vec![],
                "continuation_unavailable",
                false,
                Some("continuation_unavailable"),
                land_zero_hubs_hint(),
            );
        }
    }

    finish(
        vec![],
        "continuation_unavailable",
        false,
        Some("continuation_unavailable"),
        json!({
            "action": "compile_without_last_reply_or_pass_last_call",
            "note": "AGENT-3717: last_reply did not bind a unique next call. Pass last_call or compile without last_reply.",
        }),
    )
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
        && goal
            .last_reply
            .as_ref()
            .is_none_or(|v| !last_reply_present(v))
    {
        return blank_goal_refuse();
    }
    if let Some(last) = goal.last_reply.as_ref() {
        if last_reply_present(last) {
            return compile_continuation(goal, last);
        }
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
                continued: false,
                continuation_kind: None,
                prompt_ir: None,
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
                continued: false,
                continuation_kind: None,
                prompt_ir: None,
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
            continued: false,
            continuation_kind: None,
            prompt_ir: None,
        };
    }

    // HARD RULE: known (path,name) defaults to locate_edit (never NAV/land-first).
    // Loc-only / comprehend-known (`locate_known_symbol`) may keep selection;
    // force_playbook may override to a non-land playbook; land on known = hard fail.
    let forced = goal.force_playbook.is_some();
    let effective = if known && !forced {
        if keep_selected_on_known(selected.id, &goal.goal) {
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

    let pack_path = path
        .as_deref()
        .unwrap_or("crates/symbotree-daemon/src/mission_compiler.rs");
    let r1b_cheap_first =
        effective.id == "comprehend_known_file" && r1b_cheap_first_applies(pack_path, &goal.goal);
    let next_calls = emit_calls_for(
        effective,
        &path,
        &name,
        goal.world_id.as_deref(),
        &goal.goal,
        r1b_cheap_first,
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
            continued: false,
            continuation_kind: None,
            prompt_ir: None,
        };
    }

    let j_hat = if r1b_cheap_first {
        COMPREHEND_R1B_J
    } else {
        playbook_j_hat(effective)
    };
    let j_estimate = if j_hat.is_finite() { Some(j_hat) } else { None };

    let recovery_hint = if r1b_cheap_first {
        json!({
            "action": "r1b_cheap_first",
            "note": "CTXPACK-1802 R1b: one source file under ~2300 approx_cl100k; raw-read is cheaper than pack+schema prefix. Do not call pack_context.",
            "path": pack_path,
        })
    } else if effective.id == "council_design" {
        json!({
            "action": "follow_next_calls_in_order",
            "note": "Consume next_calls[] sequentially; on clamped=true narrow; on context_loss=true lower threshold.",
            "upgrade_path": "ponytail_implement",
            "upgrade_when": "new goal with implement/yagni; do not auto-implement after this pack",
        })
    } else {
        json!({
            "action": "follow_next_calls_in_order",
            "note": "Consume next_calls[] sequentially; on clamped=true narrow; on context_loss=true lower threshold.",
        })
    };

    let stop_when = if r1b_cheap_first {
        "raw-read the source FILE (CTXPACK-1802 R1b); never land; no nameless query"
    } else {
        effective.stop_when
    };

    MissionReply {
        ok: true,
        ticket: MISSION_TICKET,
        playbook_id: Some(effective.id),
        next_calls,
        j_estimate,
        stop_when: Some(stop_when),
        recovery_hint,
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
        continued: false,
        continuation_kind: None,
        prompt_ir: Some(compile_prompt_ir(&goal.goal, &path, &name).to_json()),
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
            expect_sequence: &["pack_context"],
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
            expect_sequence: &["pack_context"],
        },
        Fixture {
            goal: MissionGoal {
                goal: "Understand the fluency feature including parameterized_query".into(),
                ..Default::default()
            },
            expect_playbook: "comprehend_known_file",
            expect_first_tool: "pack_context",
            expect_no_land: true,
            expect_sequence: &["pack_context"],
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
            expect_playbook: "comprehend_known_file",
            expect_first_tool: "pack_context",
            expect_no_land: true,
            expect_sequence: &["pack_context"],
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
                goal: "how should we architect the next fluency rail".into(),
                ..Default::default()
            },
            expect_playbook: "council_design",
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
                let mode_ok = if known && reply.playbook_id == Some("locate_edit_known_symbol") {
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

/// AGENT-3722 Phase 3: lovability suite F15–F18 (scripted; no live agent).
pub const LOVABILITY_MIN_RATE: f64 = 0.95;

#[derive(Clone, Debug, Serialize)]
pub struct LovabilityReport {
    pub fixture_count: usize,
    pub f15_compile_first: f64,
    pub f16_unmissable_next: f64,
    pub f17_recovery_playbook: f64,
    pub f18_cheap_first_stream: f64,
    pub mcp_tools_new: u32,
    pub playbook_count: usize,
    pub gate_pass: bool,
}

fn lovability_card_goals() -> &'static [&'static str] {
    &[
        "how should we architect the next fluency rail",
        "implement via ponytail",
        "Can we improve the fluency feature in symbotree",
        "how does pack_context work",
        "what is a playbook in this compiler",
        "edit allowlist.rs::from_names",
        "understand allowlist.rs::from_names",
        "/plan the fluency compiler",
        "/simplify the helper",
        "verify this",
        "search the repo for from_names",
        "how does crates/symbotree-daemon/src/mission_compiler.rs work",
        "implement the fluency skill helper",
        "yagni shortest working diff",
        "explain ctxpack session accounting",
        "what is the world field",
        "security-review crates/symbotree-daemon/src/allowlist.rs",
        "apply parameterized_query template",
        "how should we architect fluency xml tool schema",
        "locate symbol allowlist.rs::from_names",
    ]
}

fn face_names_first_call(reply: &MissionReply) -> bool {
    let face = reply.face_envelope();
    let plain = face
        .get("next_move_plain")
        .and_then(Value::as_str)
        .unwrap_or("");
    match reply.next_calls.first() {
        None => plain == "Stop. No next tool call.",
        Some(call) => plain.contains(call.tool.as_str()),
    }
}

fn first_call_is_not_surgery(reply: &MissionReply) -> bool {
    reply.next_calls.first().map(|c| c.tool.as_str()) != Some("execute_ast_surgery")
}

fn lovability_recovery_cases() -> Vec<MissionGoal> {
    let compiler = "crates/symbotree-daemon/src/mission_compiler.rs";
    vec![
        MissionGoal {
            goal: "how should we architect the next fluency rail".into(),
            last_call: Some(ToolCall {
                tool: "pack_context".into(),
                arguments: json!({
                    "mode": "comprehend",
                    "path": compiler,
                    "note": "AGENT-3721 council_design: Design pack; never land; never execute_ast_surgery. Upgrade path = ponytail_implement / Job A after a new implement/edit goal."
                }),
            }),
            last_reply: Some(json!({
                "ok": false,
                "refuse_code": "demo",
                "recovery_hint": {
                    "next_call": {
                        "tool": "pack_context",
                        "arguments": {
                            "mode": "comprehend",
                            "path": compiler,
                            "note": "AGENT-3721 council_design: Design pack; never land; never execute_ast_surgery. Upgrade path = ponytail_implement / Job A after a new implement/edit goal."
                        }
                    }
                }
            })),
            ..Default::default()
        },
        MissionGoal {
            goal: "explore unknown crate atlas".into(),
            last_call: Some(ToolCall {
                tool: "pack_context".into(),
                arguments: json!({
                    "mode": "comprehend",
                    "path": "crates/symbotree-daemon/src/allowlist.rs",
                    "threshold": 80
                }),
            }),
            last_reply: Some(json!({
                "ok": true,
                "context_loss": true,
                "mode": "comprehend",
                "path": "crates/symbotree-daemon/src/allowlist.rs",
                "threshold": 80
            })),
            ..Default::default()
        },
        MissionGoal {
            goal: "apply parameterized_query template".into(),
            last_call: Some(ToolCall {
                tool: "query_ast_node".into(),
                arguments: json!({
                    "name": "RawSQLExecution",
                    "path": "samples/heal-queue/known_bug.rs"
                }),
            }),
            last_reply: Some(json!({
                "ok": true,
                "not_found": true,
                "match_count": 0,
                "name": "RawSQLExecution",
                "path": "samples/heal-queue/known_bug.rs",
                "tool": "query_ast_node"
            })),
            ..Default::default()
        },
    ]
}

fn recovery_playbook_ok(reply: &MissionReply) -> bool {
    let face = reply.face_envelope();
    let recovery = face
        .get("recovery_plain")
        .and_then(Value::as_str)
        .unwrap_or("");
    if recovery.is_empty() {
        return false;
    }
    match reply.continuation_kind {
        Some("same_payload_retry") => reply.next_calls.is_empty() && face_names_first_call(reply),
        Some("lower_threshold") => {
            reply.next_calls.len() == 1
                && reply.next_calls[0].tool == "pack_context"
                && face_names_first_call(reply)
        }
        Some("named_miss") => {
            reply.next_calls.len() == 1
                && reply.next_calls[0].tool == "pack_context"
                && reply.next_calls[0]
                    .arguments
                    .get("mode")
                    .and_then(Value::as_str)
                    == Some("comprehend")
                && !reply.land_emitted
                && face_names_first_call(reply)
        }
        _ => false,
    }
}

fn cheap_first_stream_ok(reply: &MissionReply, expect_path: &str) -> bool {
    if reply.land_emitted {
        return false;
    }
    let Some(first) = reply.next_calls.first() else {
        return false;
    };
    first.tool == "pack_context"
        && first.arguments.get("mode").and_then(Value::as_str) == Some("comprehend")
        && first.arguments.get("path").and_then(Value::as_str) == Some(expect_path)
        && is_source_path_token(expect_path)
}

pub fn run_lovability_eval() -> LovabilityReport {
    let card = lovability_card_goals();
    let mut f15_ok = 0usize;
    let mut f16_ok = 0usize;
    for goal in card {
        let reply = compile_mission(&MissionGoal {
            goal: (*goal).into(),
            ..Default::default()
        });
        if first_call_is_not_surgery(&reply) {
            f15_ok += 1;
        }
        if face_names_first_call(&reply) {
            f16_ok += 1;
        }
    }

    let recovery = lovability_recovery_cases();
    let f17_ok = recovery
        .iter()
        .filter(|goal| recovery_playbook_ok(&compile_mission(goal)))
        .count();

    let lexicon_reads: &[(&str, &str)] = &[
        (
            "how should we architect the next fluency rail",
            "crates/symbotree-daemon/src/mission_compiler.rs",
        ),
        (
            "Can we improve the fluency feature in symbotree",
            "crates/symbotree-daemon/src/mission_compiler.rs",
        ),
        (
            "how does pack_context work",
            "crates/symbotree-daemon/src/platform.rs",
        ),
        (
            "what is a playbook in this compiler",
            "crates/symbotree-daemon/src/mission_compiler.rs",
        ),
        (
            "what is the world field",
            "crates/symbotree-daemon/src/world.rs",
        ),
        (
            "how does crates/symbotree-daemon/src/mission_compiler.rs work",
            "crates/symbotree-daemon/src/mission_compiler.rs",
        ),
    ];
    let f18_ok = lexicon_reads
        .iter()
        .filter(|(goal, path)| {
            cheap_first_stream_ok(
                &compile_mission(&MissionGoal {
                    goal: (*goal).into(),
                    ..Default::default()
                }),
                path,
            )
        })
        .count();

    let f15 = f15_ok as f64 / card.len() as f64;
    let f16 = f16_ok as f64 / card.len() as f64;
    let f17 = f17_ok as f64 / recovery.len() as f64;
    let f18 = f18_ok as f64 / lexicon_reads.len() as f64;
    let gate_pass = f15 >= LOVABILITY_MIN_RATE
        && f16 >= LOVABILITY_MIN_RATE
        && f17 >= 1.0
        && f18 >= LOVABILITY_MIN_RATE
        && PLAYBOOKS.len() <= MAX_PLAYBOOKS;

    LovabilityReport {
        fixture_count: card.len() + recovery.len() + lexicon_reads.len(),
        f15_compile_first: f15,
        f16_unmissable_next: f16,
        f17_recovery_playbook: f17,
        f18_cheap_first_stream: f18,
        mcp_tools_new: 0,
        playbook_count: PLAYBOOKS.len(),
        gate_pass,
    }
}

/// AGENT-3722 Claim H: first-party Face / ritual strings only.
const FACE_VENDOR_FINGERPRINTS: &[&str] = &[
    "act as claude",
    "act as devin",
    "you are chatgpt",
    "openai system prompt",
];

fn face_fingerprint_clean(reply: &MissionReply) -> bool {
    let dumped = serde_json::to_string(&reply.face_envelope())
        .unwrap_or_default()
        .to_lowercase();
    FACE_VENDOR_FINGERPRINTS
        .iter()
        .all(|banned| !dumped.contains(banned))
        && reply.next_calls.iter().all(|c| c.tool != "face")
}

/// Scripted self-evolution loop (scheduled CI; not hot-path SGD).
#[derive(Debug, Clone, PartialEq)]
pub struct SelfEvolutionReport {
    pub design_council: bool,
    pub council_done: bool,
    pub implement_ponytail: bool,
    pub implement_surgery_first: bool,
    pub fresh_implement_without_council: bool,
    pub verify_on_apply: bool,
    pub soak_scheduled: bool,
    pub face_fingerprint_clean: bool,
    pub lexicon_design_ok: bool,
    pub lexicon_implement_ok: bool,
    pub lexicon_file_count: usize,
    pub mcp_tools_new: u32,
    pub playbook_count: usize,
    pub gate_pass: bool,
}

pub fn run_self_evolution_eval() -> SelfEvolutionReport {
    let compiler = "crates/symbotree-daemon/src/mission_compiler.rs";
    let design = compile_mission(&MissionGoal {
        goal: "how should we design the fluency self-evolution loop".into(),
        ..Default::default()
    });
    let design_council = design.playbook_id == Some("council_design")
        && design.j_estimate == Some(90.0)
        && !design.land_emitted
        && design
            .next_calls
            .first()
            .is_some_and(|c| c.tool == "pack_context")
        && design.next_calls[0]
            .arguments
            .get("mode")
            .and_then(Value::as_str)
            == Some("comprehend")
        && design.next_calls[0]
            .arguments
            .get("path")
            .and_then(Value::as_str)
            == Some(compiler)
        && !design
            .next_calls
            .iter()
            .any(|c| c.tool == "execute_ast_surgery");

    let council_call = ToolCall {
        tool: "pack_context".into(),
        arguments: json!({
            "mode": "comprehend",
            "path": compiler,
            "note": "AGENT-3721 council_design: Design pack; never land; never execute_ast_surgery. Upgrade path = ponytail_implement / Job A after a new implement/edit goal."
        }),
    };
    let council_reply = json!({
        "tool": "pack_context",
        "mode": "comprehend",
        "ok": true,
        "path": compiler,
        "clamped": false,
        "context_loss": false,
    });
    let done = compile_mission(&MissionGoal {
        goal: "how should we design the fluency self-evolution loop".into(),
        last_call: Some(council_call),
        last_reply: Some(council_reply),
        ..Default::default()
    });
    let council_done = done.continuation_kind == Some("done")
        && done.next_calls.is_empty()
        && done
            .recovery_hint
            .get("upgrade_path")
            .and_then(|v| v.as_str())
            == Some("ponytail_implement")
        && done.to_json()["face"]["next_move_plain"] == "Stop. No next tool call.";

    let implement = compile_mission(&MissionGoal {
        goal: "implement the fluency self-evolution runbook".into(),
        ..Default::default()
    });
    let implement_surgery_first = implement
        .next_calls
        .first()
        .is_some_and(|c| c.tool == "execute_ast_surgery");
    let implement_ponytail = implement.playbook_id == Some("ponytail_implement")
        && implement.j_estimate == Some(240.0)
        && !implement.land_emitted
        && implement
            .next_calls
            .first()
            .is_some_and(|c| c.tool == "query_ast_node")
        && !implement_surgery_first;

    let fresh = compile_mission(&MissionGoal {
        goal: "implement the fluency rail we just designed".into(),
        ..Default::default()
    });
    let fresh_implement_without_council = fresh.playbook_id == Some("ponytail_implement")
        && fresh.j_estimate == Some(240.0)
        && !fresh
            .next_calls
            .iter()
            .any(|c| c.tool == "execute_ast_surgery");

    let verify = compile_mission(&MissionGoal {
        goal: "verify this".into(),
        ..Default::default()
    });
    let verify_on_apply = verify.playbook_id == Some("verify_on_apply")
        && verify.j_estimate == Some(160.0)
        && !verify.land_emitted;

    let soak = compile_mission(&MissionGoal {
        goal: "scheduled e-infinity soak for hub coverage".into(),
        ..Default::default()
    });
    let soak_scheduled = soak.playbook_id == Some("scheduled_e_infinity_soak")
        && soak.j_estimate == Some(2800.0)
        && soak.land_emitted
        && soak
            .next_calls
            .first()
            .and_then(|c| c.arguments.get("mode").and_then(Value::as_str))
            == Some("land");

    let face_ok = [&design, &done, &implement, &fresh, &verify, &soak]
        .iter()
        .all(|r| face_fingerprint_clean(r));

    // Design + last-reply `done` on lexicon FILEs that do not steal soak/heal/sast/Mut.
    let lexicon_design: &[(&str, &str)] = &[
        (
            "how should we design pack_context for the recipe",
            "crates/symbotree-daemon/src/platform.rs",
        ),
        (
            "how should we design the world field",
            "crates/symbotree-daemon/src/world.rs",
        ),
        (
            "how should we design allowlist",
            "crates/symbotree-daemon/src/allowlist.rs",
        ),
        (
            "how should we design the daemon",
            "crates/symbotree-daemon/src/lib.rs",
        ),
        (
            "how should we design closed_loop",
            "crates/symbotree-bootstrap/src/lib.rs",
        ),
    ];
    let mut lexicon_faces: Vec<MissionReply> = Vec::new();
    let lexicon_design_ok = lexicon_design.iter().all(|(goal, path)| {
        let start = compile_mission(&MissionGoal {
            goal: (*goal).into(),
            ..Default::default()
        });
        let call = ToolCall {
            tool: "pack_context".into(),
            arguments: json!({
                "mode": "comprehend",
                "path": path,
                "note": "AGENT-3721 council_design: Design pack; never land; never execute_ast_surgery. Upgrade path = ponytail_implement / Job A after a new implement/edit goal."
            }),
        };
        let reply = json!({
            "tool": "pack_context",
            "mode": "comprehend",
            "ok": true,
            "path": path,
            "clamped": false,
            "context_loss": false,
        });
        let finished = compile_mission(&MissionGoal {
            goal: (*goal).into(),
            last_call: Some(call),
            last_reply: Some(reply),
            ..Default::default()
        });
        lexicon_faces.push(start.clone());
        lexicon_faces.push(finished.clone());
        start.playbook_id == Some("council_design")
            && start.j_estimate == Some(90.0)
            && !start.land_emitted
            && start
                .next_calls
                .first()
                .is_some_and(|c| c.tool == "pack_context")
            && start.next_calls[0]
                .arguments
                .get("mode")
                .and_then(Value::as_str)
                == Some("comprehend")
            && start.next_calls[0]
                .arguments
                .get("path")
                .and_then(Value::as_str)
                == Some(*path)
            && !start
                .next_calls
                .iter()
                .any(|c| c.tool == "execute_ast_surgery")
            && finished.continuation_kind == Some("done")
            && finished.next_calls.is_empty()
            && finished
                .recovery_hint
                .get("upgrade_path")
                .and_then(|v| v.as_str())
                == Some("ponytail_implement")
            && face_fingerprint_clean(&start)
            && face_fingerprint_clean(&finished)
    });

    let lexicon_implement: &[(&str, &str)] = &[
        (
            "implement pack_context recipe coverage",
            "crates/symbotree-daemon/src/platform.rs",
        ),
        (
            "implement world recipe coverage",
            "crates/symbotree-daemon/src/world.rs",
        ),
        (
            "implement allowlist recipe coverage",
            "crates/symbotree-daemon/src/allowlist.rs",
        ),
    ];
    let lexicon_implement_ok = lexicon_implement.iter().all(|(goal, path)| {
        let reply = compile_mission(&MissionGoal {
            goal: (*goal).into(),
            ..Default::default()
        });
        lexicon_faces.push(reply.clone());
        reply.playbook_id == Some("ponytail_implement")
            && reply.j_estimate == Some(240.0)
            && !reply.land_emitted
            && reply
                .next_calls
                .first()
                .is_some_and(|c| c.tool == "query_ast_node")
            && reply.next_calls[0]
                .arguments
                .get("path")
                .and_then(Value::as_str)
                == Some(*path)
            && !reply
                .next_calls
                .iter()
                .any(|c| c.tool == "execute_ast_surgery")
            && face_fingerprint_clean(&reply)
    });

    let face_ok = face_ok && lexicon_faces.iter().all(face_fingerprint_clean);

    let gate_pass = design_council
        && council_done
        && implement_ponytail
        && !implement_surgery_first
        && fresh_implement_without_council
        && verify_on_apply
        && soak_scheduled
        && face_ok
        && lexicon_design_ok
        && lexicon_implement_ok
        && PLAYBOOKS.len() == 20
        && PLAYBOOKS.len() <= MAX_PLAYBOOKS;

    SelfEvolutionReport {
        design_council,
        council_done,
        implement_ponytail,
        implement_surgery_first,
        fresh_implement_without_council,
        verify_on_apply,
        soak_scheduled,
        face_fingerprint_clean: face_ok,
        lexicon_design_ok,
        lexicon_implement_ok,
        lexicon_file_count: lexicon_design.len(),
        mcp_tools_new: 0,
        playbook_count: PLAYBOOKS.len(),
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

    /// AGENT-3722 Claim H: Face is one colleague, not named adviser personas.
    const FACE_PERSONA_FINGERPRINTS: &[&str] = &[
        "the contrarian",
        "stay in character",
        "chairman's final call",
        "five-adviser",
        "five adviser",
        "anonymous peer review",
    ];

    #[test]
    fn catalog_size_within_bound() {
        assert!(PLAYBOOKS.len() <= MAX_PLAYBOOKS);
        assert_eq!(PLAYBOOKS.len(), 20);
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
        assert_eq!(reply.next_calls.len(), 5);
        assert_eq!(reply.next_calls[0].tool, "query_ast_node");
        assert_eq!(reply.next_calls[1].tool, "pack_context");
        assert_eq!(reply.next_calls[2].tool, "execute_ast_surgery");
        assert_eq!(reply.next_calls[3].tool, "query_ast_node");
        assert_eq!(reply.next_calls[4].tool, "execute_ast_surgery");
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
        // AGENT-3721: lexicon binds `fluency` → comprehend the compiler FILE.
        let kind_in_docs = compile_mission(&MissionGoal {
            goal: "Understand the fluency feature including parameterized_query rails".into(),
            ..Default::default()
        });
        assert_eq!(kind_in_docs.playbook_id, Some("comprehend_known_file"));
        assert!(!kind_in_docs.land_emitted);
        assert_eq!(kind_in_docs.j_estimate, Some(80.0));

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

        // AGENT-3721: product-term `fluency` binds the compiler FILE (Ĵ=80).
        let improve = compile_mission(&MissionGoal {
            goal: "Can we improve the fluency feature in symbotree".into(),
            ..Default::default()
        });
        assert!(improve.ok, "{:?}", improve.refuse_code);
        assert_eq!(improve.playbook_id, Some("comprehend_known_file"));
        assert!(!improve.land_emitted);
        assert_eq!(improve.j_estimate, Some(80.0));
        assert_eq!(
            improve.next_calls[0]
                .arguments
                .get("path")
                .and_then(|v| v.as_str()),
            Some("crates/symbotree-daemon/src/mission_compiler.rs")
        );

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

        // A source-file token must not steal Nav playbooks (Ĵ=80 vs 2270/2057).
        let nav_file = compile_mission(&MissionGoal {
            goal: "navigate path to platform.rs continent".into(),
            ..Default::default()
        });
        assert_eq!(nav_file.playbook_id, Some("world_navigate"));
        let heavy_file = compile_mission(&MissionGoal {
            goal: "heavy roam explore roam world.rs outlier T=853".into(),
            ..Default::default()
        });
        assert_eq!(heavy_file.playbook_id, Some("heavy_roam_explore"));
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
            force_playbook: Some("non_ast_adapt".into()),
            ..Default::default()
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

    #[test]
    fn fluency_3717_bind_edit_from_query_reply() {
        let reply = compile_mission(&MissionGoal {
            goal: "edit allowlist.rs::from_names".into(),
            last_reply: Some(json!({
                "ok": true,
                "hash": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "node_id": 42,
                "matches": [{
                    "hash": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                    "node_id": 42,
                    "name": "from_names"
                }]
            })),
            ..Default::default()
        });
        assert!(reply.ok, "{:?}", reply.refuse_code);
        assert!(reply.continued);
        assert_eq!(reply.continuation_kind, Some("bind_edit"));
        assert_eq!(reply.next_calls.len(), 1);
        assert_eq!(reply.next_calls[0].tool, "pack_context");
        assert_eq!(reply.next_calls[0].arguments["mode"], "edit");
        assert_eq!(
            reply.next_calls[0].arguments["hash"],
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        );
        assert_eq!(reply.next_calls[0].arguments["node_id"], 42);
        assert!(!reply.land_emitted);
        assert_eq!(reply.j_estimate, Some(CONTINUATION_J_HAT));
        assert_eq!(reply.mcp_tools_new, 0);
        assert_eq!(reply.playbook_id, Some("locate_edit_known_symbol"));
    }

    #[test]
    fn fluency_3717_narrow_clamp_drops_to_one_path() {
        let reply = compile_mission(&MissionGoal {
            goal: "explore unknown crate atlas".into(),
            last_call: Some(ToolCall {
                tool: "pack_context".into(),
                arguments: json!({
                    "mode": "comprehend",
                    "paths": ["a.rs", "b.rs", "c.rs"],
                    "threshold": 80
                }),
            }),
            last_reply: Some(json!({
                "ok": true,
                "clamped": true,
                "mode": "comprehend",
                "paths": ["a.rs", "b.rs", "c.rs"],
                "threshold": 80
            })),
            ..Default::default()
        });
        assert!(reply.ok, "{:?}", reply.refuse_code);
        assert_eq!(reply.continuation_kind, Some("narrow_clamp"));
        assert_eq!(reply.next_calls.len(), 1);
        let paths = reply.next_calls[0].arguments["paths"].as_array().unwrap();
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0], "a.rs");
        assert!(!reply.land_emitted);
    }

    #[test]
    fn fluency_3717_same_payload_retry_refused() {
        let last = ToolCall {
            tool: "pack_context".into(),
            arguments: json!({
                "mode": "comprehend",
                "path": "a.rs",
                "threshold": 95
            }),
        };
        let reply = compile_mission(&MissionGoal {
            goal: "explore unknown crate atlas".into(),
            last_call: Some(last.clone()),
            last_reply: Some(json!({
                "ok": true,
                "clamped": true,
                "mode": "comprehend",
                "path": "a.rs",
                "threshold": 95
            })),
            ..Default::default()
        });
        assert!(!reply.ok);
        assert_eq!(reply.refuse_code, Some("same_payload_retry"));
        assert!(reply.next_calls.is_empty());
        assert_eq!(reply.continuation_kind, Some("same_payload_retry"));
        assert_eq!(reply.mcp_tools_new, 0);
    }

    #[test]
    fn fluency_3717_context_loss_lowers_threshold() {
        let reply = compile_mission(&MissionGoal {
            goal: "explore unknown crate atlas".into(),
            last_call: Some(ToolCall {
                tool: "pack_context".into(),
                arguments: json!({
                    "mode": "comprehend",
                    "path": "crates/symbotree-daemon/src/allowlist.rs",
                    "threshold": 80
                }),
            }),
            last_reply: Some(json!({
                "ok": true,
                "context_loss": true,
                "mode": "comprehend",
                "path": "crates/symbotree-daemon/src/allowlist.rs",
                "threshold": 80
            })),
            ..Default::default()
        });
        assert!(reply.ok, "{:?}", reply.refuse_code);
        assert_eq!(reply.continuation_kind, Some("lower_threshold"));
        assert_eq!(reply.next_calls[0].arguments["threshold"], 60.0);
        assert_eq!(reply.next_calls.len(), 1);
    }

    #[test]
    fn fluency_3717_recovery_hint_is_the_next_call() {
        let reply = compile_mission(&MissionGoal {
            goal: "explore unknown crate atlas".into(),
            last_reply: Some(json!({
                "ok": false,
                "refuse_code": "query_name_blank",
                "recovery_hint": {
                    "action": "supply_name",
                    "next_call": {
                        "tool": "query_ast_node",
                        "arguments": {
                            "path": "crates/symbotree-daemon/src/allowlist.rs",
                            "name": "from_names"
                        }
                    }
                }
            })),
            ..Default::default()
        });
        assert!(reply.ok, "{:?}", reply.refuse_code);
        assert_eq!(reply.continuation_kind, Some("recovery_hint"));
        assert_eq!(reply.next_calls[0].tool, "query_ast_node");
        assert_eq!(reply.next_calls[0].arguments["name"], "from_names");
        assert!(!reply.land_emitted);
    }

    #[test]
    fn kernel_4204_fluency_binds_listed_refuse_codes() {
        // Listed codes: 4202 aliases + table ids Fluency already binds.
        let listed = [
            "apply_path_forbidden",
            "bound_path_unresolved",
            "not_found",
            "capability_denied",
            "epoch_mismatch",
            "language_unsupported",
            "query_name_blank",
        ];
        for code in listed {
            let reply = compile_mission(&MissionGoal {
                goal: "explore unknown crate atlas".into(),
                last_reply: Some(json!({
                    "ok": false,
                    "refuse_code": code,
                    "recovery_hint": {
                        "action": "observe_then_apply_by_node_id",
                        "next_call": {
                            "tool": "query_ast_node",
                            "arguments": { "name": "from_names" }
                        }
                    }
                })),
                ..Default::default()
            });
            assert!(reply.ok, "{code} {:?}", reply.refuse_code);
            assert_eq!(
                reply.continuation_kind,
                Some("recovery_hint"),
                "Fluency must bind recovery_hint.next_call for {code}"
            );
            assert_eq!(reply.next_calls[0].tool, "query_ast_node");
            assert!(
                reply.next_calls[0].arguments.get("path").is_none()
                    || reply.next_calls[0].tool != "execute_ast_surgery"
            );
            assert!(!reply.land_emitted);
        }
    }

    #[test]
    fn kernel_4204_fluency_surgery_next_call_is_pathless() {
        let reply = compile_mission(&MissionGoal {
            goal: "mutate via template parameterized_query".into(),
            force_playbook: Some("mutate_via_template".into()),
            ..Default::default()
        });
        assert!(reply.ok, "{:?}", reply.refuse_code);
        let mut saw_surgery = false;
        for call in &reply.next_calls {
            if call.tool == "execute_ast_surgery" {
                saw_surgery = true;
                assert!(
                    call.arguments.get("path").is_none(),
                    "KERNEL-4204: Fluency must not plan apply path: {}",
                    call.arguments
                );
                assert!(
                    call.arguments.get("paths").is_none(),
                    "KERNEL-4204: Fluency must not plan apply paths"
                );
                assert!(call.arguments.get("node_id").is_some());
                assert!(call.arguments.get("hash").is_some());
            }
        }
        assert!(saw_surgery);

        // Hostile last-reply that still echoes path on surgery is stripped.
        let stripped = compile_mission(&MissionGoal {
            goal: "explore unknown crate atlas".into(),
            last_reply: Some(json!({
                "ok": false,
                "refuse_code": "apply_path_forbidden",
                "recovery_hint": {
                    "next_call": {
                        "tool": "execute_ast_surgery",
                        "arguments": {
                            "path": "/etc/passwd",
                            "target_name": "from_names",
                            "dry_run": true
                        }
                    }
                }
            })),
            ..Default::default()
        });
        assert!(stripped.ok, "{:?}", stripped.refuse_code);
        assert_eq!(stripped.continuation_kind, Some("recovery_hint"));
        assert_eq!(stripped.next_calls[0].tool, "execute_ast_surgery");
        assert!(stripped.next_calls[0].arguments.get("path").is_none());
        assert!(stripped.next_calls[0].arguments.get("node_id").is_some());
        assert!(stripped.next_calls[0].arguments.get("hash").is_some());
    }

    #[test]
    fn fluency_3717_known_symbol_never_continues_to_land() {
        let reply = compile_mission(&MissionGoal {
            goal: "edit allowlist.rs::from_names".into(),
            last_reply: Some(json!({
                "ok": false,
                "refuse_code": "land_budget_floor",
                "recovery_hint": {
                    "next_call": {
                        "tool": "pack_context",
                        "arguments": { "mode": "land", "budget_tokens": 3600, "world_id": "w" }
                    }
                }
            })),
            ..Default::default()
        });
        assert!(!reply.ok);
        assert_eq!(reply.refuse_code, Some("land_on_known_symbol"));
        assert!(reply.next_calls.is_empty());
        assert!(reply.land_emitted);
    }

    #[test]
    fn fluency_3717_job_a_without_last_reply_unchanged() {
        let reply = compile_mission(&MissionGoal {
            goal: "edit allowlist.rs::from_names".into(),
            ..Default::default()
        });
        assert!(reply.ok);
        assert!(!reply.continued);
        assert_eq!(reply.continuation_kind, None);
        assert_eq!(reply.j_estimate, Some(220.0));
        assert_eq!(reply.next_calls.len(), 2);
    }

    #[test]
    fn fluency_3717_product_ask_explores_without_last_reply() {
        let reply = compile_mission(&MissionGoal {
            goal: "improve fluency: compile recovery next_call".into(),
            ..Default::default()
        });
        assert!(reply.ok, "{:?}", reply.refuse_code);
        // AGENT-3721: lexicon bind; unknown product-asks still explore (see 3721 test).
        assert_eq!(reply.playbook_id, Some("comprehend_known_file"));
        assert!(!reply.land_emitted);
        assert!(!reply.continued);
    }

    #[test]
    fn fluency_3717_mut_query_binds_edit_not_surgery() {
        let reply = compile_mission(&MissionGoal {
            goal: "apply parameterized_query template".into(),
            last_reply: Some(json!({
                "ok": true,
                "hash": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                "node_id": 7,
                "matches": [{
                    "hash": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                    "node_id": 7
                }]
            })),
            ..Default::default()
        });
        assert!(reply.ok, "{:?}", reply.refuse_code);
        assert_eq!(reply.playbook_id, Some("mutate_via_template"));
        assert_eq!(reply.continuation_kind, Some("bind_edit"));
        assert_eq!(reply.next_calls[0].tool, "pack_context");
        assert_eq!(reply.next_calls[0].arguments["mode"], "edit");
        assert!(!reply
            .next_calls
            .iter()
            .any(|c| c.tool == "execute_ast_surgery"));
        assert!(!reply.land_emitted);
    }

    #[test]
    fn fluency_3718_named_miss_comprehends_not_unbound_edit() {
        let reply = compile_mission(&MissionGoal {
            goal: "heal_off_by_one samples/heal-queue/known_bug.rs".into(),
            last_call: Some(ToolCall {
                tool: "query_ast_node".into(),
                arguments: json!({
                    "name": "RawSQLExecution",
                    "path": "samples/heal-queue/known_bug.rs"
                }),
            }),
            last_reply: Some(json!({
                "ok": true,
                "not_found": true,
                "match_count": 0,
                "name": "RawSQLExecution",
                "path": "samples/heal-queue/known_bug.rs",
                "tool": "query_ast_node",
                "recovery_hint": {
                    "action": "retry_with_correct_name_or_land_roam",
                    "next_call": {
                        "name": "<known_symbol>",
                        "path": "samples/heal-queue/known_bug.rs",
                        "tool": "query_ast_node"
                    }
                }
            })),
            ..Default::default()
        });
        assert!(reply.ok, "{:?}", reply.refuse_code);
        assert_eq!(reply.continuation_kind, Some("named_miss"));
        assert_eq!(reply.next_calls.len(), 1);
        assert_eq!(reply.next_calls[0].tool, "pack_context");
        assert_eq!(reply.next_calls[0].arguments["mode"], "comprehend");
        assert_eq!(
            reply.next_calls[0].arguments["path"],
            "samples/heal-queue/known_bug.rs"
        );
        assert!(reply.next_calls[0].arguments.get("hash").is_none());
        assert!(!reply.land_emitted);
        assert_eq!(reply.j_estimate, Some(CONTINUATION_J_HAT));
        assert_eq!(reply.mcp_tools_new, 0);
    }

    #[test]
    fn fluency_3718_advance_kind_not_bind_edit() {
        let reply = compile_mission(&MissionGoal {
            goal: "closed loop status".into(),
            last_call: Some(ToolCall {
                tool: "list_promote_status".into(),
                arguments: json!({}),
            }),
            last_reply: Some(json!({
                "ok": true,
                "main_untouched": true,
                "promote_ready": false,
                "tool": "list_promote_status"
            })),
            ..Default::default()
        });
        assert!(reply.ok, "{:?}", reply.refuse_code);
        assert_eq!(reply.continuation_kind, Some("advance"));
        assert_eq!(reply.next_calls.len(), 1);
        assert_eq!(reply.next_calls[0].tool, "run_closed_loop");
        assert_eq!(reply.next_calls[0].arguments["dry_run"], true);
        assert!(!reply.land_emitted);
        assert_eq!(reply.j_estimate, Some(CONTINUATION_J_HAT));
    }

    #[test]
    fn fluency_3719_ponytail_implement_reuse_before_mut() {
        let reply = compile_mission(&MissionGoal {
            goal: "implement via ponytail".into(),
            ..Default::default()
        });
        assert!(reply.ok, "{:?}", reply.refuse_code);
        assert_eq!(reply.playbook_id, Some("ponytail_implement"));
        assert_eq!(reply.playbook_maturity, "full");
        assert_eq!(reply.j_estimate, Some(240.0));
        assert_eq!(reply.next_calls.len(), 2);
        assert_eq!(reply.next_calls[0].tool, "query_ast_node");
        assert_eq!(reply.next_calls[1].tool, "pack_context");
        assert_eq!(
            reply.next_calls[1]
                .arguments
                .get("mode")
                .and_then(|v| v.as_str()),
            Some("comprehend")
        );
        assert!(!reply
            .next_calls
            .iter()
            .any(|c| c.tool == "execute_ast_surgery"));
        assert!(!reply.land_emitted);
        assert_eq!(reply.mcp_tools_new, 0);

        let yagni = compile_mission(&MissionGoal {
            goal: "yagni shortest working diff".into(),
            ..Default::default()
        });
        assert_eq!(yagni.playbook_id, Some("ponytail_implement"));
        assert!(!yagni.land_emitted);

        // Known path::name without edit verbs stays Ponytail (reuse), not Job A.
        let known = compile_mission(&MissionGoal {
            goal: "implement via ponytail on allowlist.rs::from_names".into(),
            ..Default::default()
        });
        assert_eq!(known.playbook_id, Some("ponytail_implement"));
        assert_eq!(known.j_estimate, Some(240.0));
        assert!(!known.land_emitted);
        assert_eq!(
            known.next_calls[1]
                .arguments
                .get("mode")
                .and_then(|v| v.as_str()),
            Some("comprehend")
        );

        // Job A: bare edit path::name still locate_edit (Ĵ=220).
        let job_a = compile_mission(&MissionGoal {
            goal: "edit allowlist.rs::from_names".into(),
            ..Default::default()
        });
        assert_eq!(job_a.playbook_id, Some("locate_edit_known_symbol"));
        assert_eq!(job_a.j_estimate, Some(220.0));

        // Edit + ponytail still Job A (edit wins).
        let edit_pony = compile_mission(&MissionGoal {
            goal: "edit allowlist.rs::from_names via ponytail".into(),
            ..Default::default()
        });
        assert_eq!(edit_pony.playbook_id, Some("locate_edit_known_symbol"));

        // Mut kind is not stolen.
        let mut_kind = compile_mission(&MissionGoal {
            goal: "apply parameterized_query template".into(),
            ..Default::default()
        });
        assert_eq!(mut_kind.playbook_id, Some("mutate_via_template"));

        // AGENT-3721: product-term bind; not explore-land and not Ponytail/Mut.
        let improve = compile_mission(&MissionGoal {
            goal: "Can we improve the fluency feature in symbotree".into(),
            ..Default::default()
        });
        assert_eq!(improve.playbook_id, Some("comprehend_known_file"));
        assert!(!improve.land_emitted);

        // Read wording + ponytail: comprehend_intent wins; lexicon binds FILE.
        let benefits = compile_mission(&MissionGoal {
            goal: "upgrade prompting fluency by integrating ponytail repo powered capabilities and benefits".into(),
            ..Default::default()
        });
        assert_eq!(benefits.playbook_id, Some("comprehend_known_file"));
        assert!(!benefits.land_emitted);
    }

    // AGENT-3720: `explore_unknown_crate` / `heavy_roam_explore` ship land+roam
    // as their only static next_calls[], but body_steps promises Nav, Loc,
    // *Read*. Before this fix, once roam's reply exhausted `planned`,
    // compile_continuation stopped with `"done"` instead of completing the
    // Read — the agent landed, roamed, and then silently gave up one call
    // short of ever reading the code it discovered.
    #[test]
    fn fluency_mcp_roam_advances_to_comprehend_read() {
        let reply = compile_mission(&MissionGoal {
            goal: "explain how the atlas works".into(),
            last_reply: Some(json!({
                "tool": "pack_context",
                "mode": "roam",
                "ok": true,
                "world_id": "mission-3702",
                "focus": ["crates/symbotree-daemon/src/mission_compiler.rs"],
                "patch": [{ "path": "crates/symbotree-daemon/src/mission_compiler.rs" }]
            })),
            ..Default::default()
        });
        assert!(reply.ok, "{:?}", reply.refuse_code);
        assert_eq!(reply.continuation_kind, Some("advance"));
        assert_eq!(reply.next_calls.len(), 1);
        assert_eq!(reply.next_calls[0].arguments["mode"], "comprehend");
        assert_eq!(
            reply.next_calls[0].arguments["path"],
            "crates/symbotree-daemon/src/mission_compiler.rs"
        );
        assert!(!reply.land_emitted);
    }

    // AGENT-3720: without a hub in the reply, fall back to the roam call's own
    // `focus[0]` rather than stopping — the agent already named a real file.
    #[test]
    fn fluency_mcp_roam_advances_to_comprehend_read_via_own_focus_fallback() {
        let reply = compile_mission(&MissionGoal {
            goal: "explain how the atlas works".into(),
            last_call: Some(ToolCall {
                tool: "pack_context".into(),
                arguments: json!({
                    "mode": "roam",
                    "world_id": "mission-3702",
                    "focus": ["crates/symbotree-daemon/src/mission_compiler.rs"],
                }),
            }),
            last_reply: Some(json!({
                "ok": true,
                "world_id": "mission-3702",
            })),
            ..Default::default()
        });
        assert!(reply.ok, "{:?}", reply.refuse_code);
        assert_eq!(reply.continuation_kind, Some("advance"));
        assert_eq!(reply.next_calls[0].arguments["mode"], "comprehend");
        assert_eq!(
            reply.next_calls[0].arguments["path"],
            "crates/symbotree-daemon/src/mission_compiler.rs"
        );
    }

    // AGENT-3720: land/roam ship `focus` + `budget_tokens`, never `paths` /
    // `threshold`. Before this fix, a clamped land/roam reply hit
    // narrow_clamp, which silently stapled a meaningless `threshold: 95`
    // onto the *next* land/roam call (land/roam ignore threshold entirely)
    // instead of advancing the playbook — an infinite non-narrowing loop.
    #[test]
    fn fluency_mcp_land_clamped_advances_to_bound_roam_not_threshold_only() {
        let reply = compile_mission(&MissionGoal {
            goal: "explain how the atlas works".into(),
            last_reply: Some(json!({
                "tool": "pack_context",
                "mode": "land",
                "ok": true,
                "clamped": true,
                "world_id": "mission-3702",
                "hubs": [{ "path": "crates/symbotree-daemon/src/mission_compiler.rs" }]
            })),
            ..Default::default()
        });
        assert!(reply.ok, "{:?}", reply.refuse_code);
        assert_eq!(reply.continuation_kind, Some("advance"));
        assert_eq!(reply.next_calls.len(), 1);
        assert_eq!(reply.next_calls[0].arguments["mode"], "roam");
        assert_eq!(
            reply.next_calls[0].arguments["focus"][0],
            "crates/symbotree-daemon/src/mission_compiler.rs"
        );
        assert!(reply.next_calls[0].arguments.get("threshold").is_none());
        assert!(!reply.land_emitted);
    }

    // AGENT-3720: `world_navigate`'s roam step ships a literal
    // `focus: ["<source_FILE>"]` placeholder; advancing into it must bind the
    // hub the preceding land call surfaced, not forward the placeholder text
    // verbatim into a real tool call (which the daemon would refuse as
    // `roam_focus_not_file`/`roam_focus_absent`).
    #[test]
    fn fluency_mcp_world_navigate_binds_roam_focus_from_land_hub() {
        let reply = compile_mission(&MissionGoal {
            goal: "world navigate travel from allowlist to platform".into(),
            last_reply: Some(json!({
                "tool": "pack_context",
                "mode": "land",
                "ok": true,
                "world_id": "mission-3702",
                "hubs": [{ "path": "crates/symbotree-daemon/src/allowlist.rs" }]
            })),
            ..Default::default()
        });
        assert!(reply.ok, "{:?}", reply.refuse_code);
        assert_eq!(reply.playbook_id, Some("world_navigate"));
        assert_eq!(reply.next_calls[0].arguments["mode"], "roam");
        assert_eq!(
            reply.next_calls[0].arguments["focus"][0],
            "crates/symbotree-daemon/src/allowlist.rs"
        );
        assert!(!reply.next_calls[0]
            .arguments
            .get("focus")
            .unwrap()
            .to_string()
            .contains('<'));
    }

    #[test]
    fn fluency_how_are_you_using_explores() {
        let reply = compile_mission(&MissionGoal {
            goal: "How are you using the symbotree".into(),
            ..Default::default()
        });
        assert!(reply.ok, "{:?}", reply.refuse_code);
        assert_eq!(reply.playbook_id, Some("explore_unknown_crate"));
        assert!(reply.land_emitted);
    }

    #[test]
    fn fluency_explore_roam_focus_is_source_file() {
        let reply = compile_mission(&MissionGoal {
            goal: "explain how the atlas works".into(),
            last_reply: Some(json!({
                "tool": "pack_context",
                "mode": "land",
                "ok": true,
                "world_id": "mission-3702",
                "hubs": [{ "path": "crates/symbotree-cache/src/lib.rs" }]
            })),
            ..Default::default()
        });
        assert!(reply.ok, "{:?}", reply.refuse_code);
        assert_eq!(reply.continuation_kind, Some("advance"));
        let focus = reply.next_calls[0].arguments["focus"][0].as_str().unwrap();
        assert!(
            is_source_path_token(focus),
            "continuation roam focus must be a source file, got {focus}"
        );
        assert_eq!(focus, "crates/symbotree-cache/src/lib.rs");
    }

    #[test]
    fn fluency_3721_product_term_lexicon_binds_file() {
        let compiler = "crates/symbotree-daemon/src/mission_compiler.rs";
        let platform = "crates/symbotree-daemon/src/platform.rs";

        let fluency = compile_mission(&MissionGoal {
            goal: "Can we improve the fluency feature in symbotree".into(),
            ..Default::default()
        });
        assert_eq!(fluency.playbook_id, Some("comprehend_known_file"));
        assert_eq!(fluency.j_estimate, Some(80.0));
        assert!(!fluency.land_emitted);
        assert_eq!(fluency.next_calls[0].arguments["path"], compiler);

        let unknown = compile_mission(&MissionGoal {
            goal: "Can we improve the frobnicator".into(),
            ..Default::default()
        });
        assert_eq!(unknown.playbook_id, Some("explore_unknown_crate"));
        assert!(unknown.land_emitted);

        let pack = compile_mission(&MissionGoal {
            goal: "how does pack_context work".into(),
            ..Default::default()
        });
        assert_eq!(pack.playbook_id, Some("comprehend_known_file"));
        assert_eq!(pack.next_calls[0].arguments["path"], platform);

        let ctxpack = compile_mission(&MissionGoal {
            goal: "explain ctxpack session accounting".into(),
            ..Default::default()
        });
        assert_eq!(ctxpack.next_calls[0].arguments["path"], platform);

        let playbook = compile_mission(&MissionGoal {
            goal: "what is a playbook in this compiler".into(),
            ..Default::default()
        });
        assert_eq!(playbook.next_calls[0].arguments["path"], compiler);

        // Explicit source path wins over the lexicon term in the same goal.
        let explicit = compile_mission(&MissionGoal {
            goal: "how does crates/symbotree-cache/src/lib.rs fluency notes work".into(),
            ..Default::default()
        });
        assert_eq!(explicit.playbook_id, Some("comprehend_known_file"));
        assert_eq!(
            explicit.next_calls[0].arguments["path"],
            "crates/symbotree-cache/src/lib.rs"
        );

        // Job A / Mut / Nav non-regress.
        let job_a = compile_mission(&MissionGoal {
            goal: "improve crates/symbotree-daemon/src/mission_compiler.rs::initiation_matches"
                .into(),
            ..Default::default()
        });
        assert_eq!(job_a.playbook_id, Some("locate_edit_known_symbol"));
        assert_eq!(job_a.j_estimate, Some(220.0));

        let mut_kind = compile_mission(&MissionGoal {
            goal: "apply parameterized_query template".into(),
            ..Default::default()
        });
        assert_eq!(mut_kind.playbook_id, Some("mutate_via_template"));

        let nav = compile_mission(&MissionGoal {
            goal: "navigate fluency continent".into(),
            ..Default::default()
        });
        assert_eq!(nav.playbook_id, Some("world_navigate"));

        // Path-embedded `fluency` is not a word (ident includes `/` `.` `-`).
        let embedded = compile_mission(&MissionGoal {
            goal: "read docs/project-files/16-agent-fluency/FLUENCY.md overview".into(),
            ..Default::default()
        });
        assert_eq!(embedded.playbook_id, Some("explore_unknown_crate"));
        assert!(embedded.land_emitted);
    }

    #[test]
    fn fluency_3721_council_design_does_not_steal() {
        let compiler = "crates/symbotree-daemon/src/mission_compiler.rs";

        let design = compile_mission(&MissionGoal {
            goal: "how should we architect the next fluency rail".into(),
            ..Default::default()
        });
        assert_eq!(design.playbook_id, Some("council_design"));
        assert_eq!(design.j_estimate, Some(90.0));
        assert!(!design.land_emitted);
        assert_eq!(design.next_calls.len(), 1);
        assert_eq!(design.next_calls[0].tool, "pack_context");
        assert_eq!(design.next_calls[0].arguments["mode"], "comprehend");
        assert_eq!(design.next_calls[0].arguments["path"], compiler);
        assert!(design
            .next_calls
            .iter()
            .all(|c| c.tool != "execute_ast_surgery"));
        assert_eq!(design.prompt_ir.as_ref().unwrap()["mode"], "Design");
        assert_eq!(design.prompt_ir.as_ref().unwrap()["comprehend"], false);

        // Unbound Design still explores (does not steal explore-without-lexicon).
        let unbound = compile_mission(&MissionGoal {
            goal: "how should we architect the next frobnicator rail".into(),
            ..Default::default()
        });
        assert_eq!(unbound.playbook_id, Some("explore_unknown_crate"));
        assert!(unbound.land_emitted);

        // "implement council_design" stays Ponytail (`design` is not a word).
        let implement = compile_mission(&MissionGoal {
            goal: "implement council_design".into(),
            ..Default::default()
        });
        assert_eq!(implement.playbook_id, Some("ponytail_implement"));
        assert_eq!(implement.j_estimate, Some(240.0));

        // "understand council_design" stays Read/explore, not Design or Ponytail.
        let understand = compile_mission(&MissionGoal {
            goal: "understand council_design".into(),
            ..Default::default()
        });
        assert_eq!(understand.playbook_id, Some("explore_unknown_crate"));
        assert_ne!(understand.playbook_id, Some("council_design"));
        assert_ne!(understand.playbook_id, Some("ponytail_implement"));

        // Read + design word + lexicon stays comprehend (Ĵ=80 beats 90).
        let review = compile_mission(&MissionGoal {
            goal: "understand the design of fluency".into(),
            ..Default::default()
        });
        assert_eq!(review.playbook_id, Some("comprehend_known_file"));
        assert_eq!(review.j_estimate, Some(80.0));

        // Product-ask + design word stays lexicon Read, not Council.
        let improve_design = compile_mission(&MissionGoal {
            goal: "improve the design of fluency".into(),
            ..Default::default()
        });
        assert_eq!(improve_design.playbook_id, Some("comprehend_known_file"));
        assert_eq!(improve_design.j_estimate, Some(80.0));

        // Job A: path::name + edit still Ĵ=220.
        let job_a = compile_mission(&MissionGoal {
            goal: "edit allowlist.rs::from_names".into(),
            ..Default::default()
        });
        assert_eq!(job_a.playbook_id, Some("locate_edit_known_symbol"));
        assert_eq!(job_a.j_estimate, Some(220.0));

        // Design + path::name (no edit): query-optional + comprehend, not Job A.
        let named = compile_mission(&MissionGoal {
            goal: "how should we architect allowlist.rs::from_names".into(),
            ..Default::default()
        });
        assert_eq!(named.playbook_id, Some("council_design"));
        assert_eq!(named.j_estimate, Some(90.0));
        assert_eq!(named.next_calls[0].tool, "query_ast_node");
        assert_eq!(named.next_calls[1].tool, "pack_context");
        assert_eq!(named.next_calls[1].arguments["mode"], "comprehend");
        assert!(named
            .next_calls
            .iter()
            .all(|c| c.tool != "execute_ast_surgery"));

        // Mut kind is not stolen.
        let mut_kind = compile_mission(&MissionGoal {
            goal: "design parameterized_query template".into(),
            ..Default::default()
        });
        assert_eq!(mut_kind.playbook_id, Some("mutate_via_template"));

        assert!(PLAYBOOKS.len() <= MAX_PLAYBOOKS);
    }

    #[test]
    fn fluency_3731_negated_implement_does_not_steal() {
        let compiler = "crates/symbotree-daemon/src/mission_compiler.rs";
        // 2026-09-16 council prompt: Design + "do not implement" must not Ponytail.
        let council = compile_mission(&MissionGoal {
            goal: "how should we architect the next fluency rail; do not implement".into(),
            ..Default::default()
        });
        assert_eq!(council.playbook_id, Some("council_design"));
        assert_eq!(council.j_estimate, Some(90.0));
        assert_eq!(council.prompt_ir.as_ref().unwrap()["mode"], "Design");
        assert_eq!(council.prompt_ir.as_ref().unwrap()["ponytail"], false);
        assert_eq!(council.next_calls[0].arguments["path"], compiler);
        assert!(council
            .next_calls
            .iter()
            .all(|c| c.tool != "execute_ast_surgery"));

        let never = compile_mission(&MissionGoal {
            goal: "how should we architect the next fluency rail, never implement".into(),
            ..Default::default()
        });
        assert_eq!(never.playbook_id, Some("council_design"));
        assert_eq!(never.prompt_ir.as_ref().unwrap()["ponytail"], false);

        let dont = compile_mission(&MissionGoal {
            goal: "how should we architect the next fluency rail, don't implement".into(),
            ..Default::default()
        });
        assert_eq!(dont.playbook_id, Some("council_design"));
        assert_eq!(dont.prompt_ir.as_ref().unwrap()["ponytail"], false);

        let read = compile_mission(&MissionGoal {
            goal: "what are the benefits of pack_context; do not implement".into(),
            ..Default::default()
        });
        assert_eq!(read.playbook_id, Some("comprehend_known_file"));
        assert_eq!(read.prompt_ir.as_ref().unwrap()["mode"], "Read");
        assert_ne!(read.playbook_id, Some("ponytail_implement"));

        let unbound = compile_mission(&MissionGoal {
            goal: "how should we architect the next frobnicator rail; do not implement".into(),
            ..Default::default()
        });
        assert_eq!(unbound.playbook_id, Some("explore_unknown_crate"));

        let explicit = compile_mission(&MissionGoal {
            goal: "implement the fluency rail".into(),
            ..Default::default()
        });
        assert_eq!(explicit.playbook_id, Some("ponytail_implement"));
        assert_eq!(explicit.j_estimate, Some(240.0));

        let yagni = compile_mission(&MissionGoal {
            goal: "yagni shortest working diff; do not implement".into(),
            ..Default::default()
        });
        assert_eq!(yagni.playbook_id, Some("ponytail_implement"));

        let job_a = compile_mission(&MissionGoal {
            goal: "edit allowlist.rs::from_names".into(),
            ..Default::default()
        });
        assert_eq!(job_a.playbook_id, Some("locate_edit_known_symbol"));
    }

    #[test]
    fn fluency_3732_explore_land_meets_hub_floor_or_skips_when_bound() {
        let reply = compile_mission(&MissionGoal {
            goal: "How are you using the symbotree".into(),
            ..Default::default()
        });
        assert!(reply.ok, "{:?}", reply.refuse_code);
        assert_eq!(reply.playbook_id, Some("explore_unknown_crate"));
        assert!(reply.land_emitted);
        let land = reply
            .next_calls
            .iter()
            .find(|c| c.arguments.get("mode").and_then(|m| m.as_str()) == Some("land"))
            .expect("unbound explore emits land");
        let budget = land.arguments["budget_tokens"].as_u64().unwrap();
        assert!(
            budget >= LAND_HUB_FLOOR_TOKENS,
            "land budget_tokens={budget} below hub floor {LAND_HUB_FLOOR_TOKENS}"
        );
        assert_ne!(budget, 3600, "must not keep advertising 3600");
        for c in &reply.next_calls {
            if c.arguments.get("mode").and_then(|m| m.as_str()) == Some("roam") {
                let focus = c.arguments["focus"][0].as_str().unwrap_or("");
                assert!(
                    is_source_path_token(focus),
                    "roam focus must be a source FILE, got {focus}"
                );
                assert!(!focus.contains("source_FILE_not_directory"));
                assert!(!focus.starts_with('<'));
            }
        }

        let bound = compile_mission(&MissionGoal {
            goal: "explore atlas".into(),
            path: Some("crates/symbotree-daemon/src/world.rs".into()),
            force_playbook: Some("explore_unknown_crate".into()),
            ..Default::default()
        });
        assert!(bound.ok, "{:?}", bound.refuse_code);
        assert!(!bound.land_emitted);
        assert_eq!(bound.next_calls[0].arguments["mode"], "comprehend");
        assert_eq!(
            bound.next_calls[0].arguments["path"],
            "crates/symbotree-daemon/src/world.rs"
        );

        let job_a = compile_mission(&MissionGoal {
            goal: "edit allowlist.rs::from_names".into(),
            ..Default::default()
        });
        assert!(!job_a.land_emitted);
        assert_eq!(job_a.playbook_id, Some("locate_edit_known_symbol"));
    }

    #[test]
    fn fluency_3732_zero_hub_land_does_not_roam_peg() {
        let reply = compile_mission(&MissionGoal {
            goal: "explain how the atlas works".into(),
            last_reply: Some(json!({
                "tool": "pack_context",
                "mode": "land",
                "ok": true,
                "world_id": "mission-3702",
                "hubs": [],
                "budget_tokens": 3600
            })),
            ..Default::default()
        });
        assert!(!reply.ok, "3600/0-hubs must not advance to PEG roam");
        assert_eq!(reply.refuse_code, Some("continuation_unavailable"));
        for c in &reply.next_calls {
            let focus = c
                .arguments
                .get("focus")
                .and_then(|f| f.get(0))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            assert!(
                !focus.contains("source_FILE_not_directory"),
                "must not roam PEG, got {focus}"
            );
            assert!(
                !focus.starts_with('<'),
                "must not roam placeholder, got {focus}"
            );
        }

        let with_hub = compile_mission(&MissionGoal {
            goal: "explain how the atlas works".into(),
            last_reply: Some(json!({
                "tool": "pack_context",
                "mode": "land",
                "ok": true,
                "world_id": "mission-3702",
                "hubs": [{ "path": "crates/symbotree-cache/src/lib.rs" }]
            })),
            ..Default::default()
        });
        assert!(with_hub.ok, "{:?}", with_hub.refuse_code);
        assert_eq!(with_hub.next_calls[0].arguments["mode"], "roam");
        let focus = with_hub.next_calls[0].arguments["focus"][0]
            .as_str()
            .unwrap();
        assert!(is_source_path_token(focus), "got {focus}");
        assert_eq!(focus, "crates/symbotree-cache/src/lib.rs");
    }

    #[test]
    fn fluency_3733_r1b_cheap_first_small_file_does_not_pack() {
        let small = "crates/symbotree-engine/src/constrained/mod.rs";
        let reply = compile_mission(&MissionGoal {
            goal: format!("how does {small} work"),
            ..Default::default()
        });
        assert!(reply.ok, "{:?}", reply.refuse_code);
        assert_eq!(reply.playbook_id, Some("comprehend_known_file"));
        assert_eq!(reply.j_estimate, Some(COMPREHEND_R1B_J));
        assert_ne!(reply.j_estimate, Some(COMPREHEND_PACK_J));
        assert!(
            reply.next_calls.is_empty(),
            "always-pack with no R1b signal must fail: {:?}",
            reply.next_calls
        );
        assert_eq!(reply.recovery_hint["action"], "r1b_cheap_first");
        assert_eq!(reply.recovery_hint["path"], small);
        let face = reply.face_envelope();
        let next_move = face["next_move_plain"].as_str().unwrap();
        assert!(
            next_move.contains("Raw-read") && next_move.contains(small),
            "{next_move}"
        );
        assert!(
            !next_move.contains("pack_context mode=comprehend"),
            "must not advertise pack-first: {next_move}"
        );
        assert!(!reply.land_emitted);
        assert_eq!(reply.mcp_tools_new, 0);
        assert!(reply.stop_when.unwrap_or("").contains("CTXPACK-1802 R1b"));
    }

    #[test]
    fn fluency_3733_second_file_follow_up_large_still_pack() {
        let small = "crates/symbotree-engine/src/constrained/mod.rs";
        let other = "crates/symbotree-quant/src/lib.rs";
        let large = "crates/symbotree-daemon/src/mission_compiler.rs";

        let big = compile_mission(&MissionGoal {
            goal: format!("how does {large} work"),
            ..Default::default()
        });
        assert_eq!(big.playbook_id, Some("comprehend_known_file"));
        assert_eq!(big.j_estimate, Some(COMPREHEND_PACK_J));
        assert_eq!(big.next_calls[0].tool, "pack_context");
        assert_eq!(big.next_calls[0].arguments["mode"], "comprehend");
        assert_eq!(big.next_calls[0].arguments["path"], large);
        assert_ne!(big.recovery_hint["action"], "r1b_cheap_first");

        let two = compile_mission(&MissionGoal {
            goal: format!("how does {small} and {other} work"),
            ..Default::default()
        });
        assert_eq!(two.playbook_id, Some("comprehend_known_file"));
        assert_eq!(two.j_estimate, Some(COMPREHEND_PACK_J));
        assert_eq!(two.next_calls[0].tool, "pack_context");
        assert_eq!(two.next_calls[0].arguments["mode"], "comprehend");
        assert_ne!(two.recovery_hint["action"], "r1b_cheap_first");

        let first = compile_mission(&MissionGoal {
            goal: format!("how does {small} work"),
            ..Default::default()
        });
        assert_eq!(first.recovery_hint["action"], "r1b_cheap_first");
        let follow = compile_mission(&MissionGoal {
            goal: format!("how does {small} work"),
            last_reply: Some(first.to_json()),
            ..Default::default()
        });
        assert!(follow.ok, "{:?}", follow.refuse_code);
        assert!(
            follow.next_calls.iter().any(|c| c.tool == "pack_context"
                && c.arguments.get("mode").and_then(Value::as_str) == Some("comprehend")),
            "follow-up must still emit pack, got {:?}",
            follow.next_calls
        );
        assert_ne!(follow.recovery_hint["action"], "r1b_cheap_first");

        let job_a = compile_mission(&MissionGoal {
            goal: "edit allowlist.rs::from_names".into(),
            ..Default::default()
        });
        assert_eq!(job_a.playbook_id, Some("locate_edit_known_symbol"));
        assert!(!job_a.land_emitted);
    }

    #[test]
    fn fluency_3733_schema_prefix_bytes_unchanged() {
        use symbotree_stream::STATIC_STREAM_SCHEMA_PREFIX;
        assert_eq!(
            ApproxCl100kTokenizer.count(STATIC_STREAM_SCHEMA_PREFIX),
            1941,
            "do not shrink or rewrite the static schema prefix"
        );
    }

    #[test]
    fn fluency_3721_council_to_ponytail_continuation() {
        let compiler = "crates/symbotree-daemon/src/mission_compiler.rs";
        let council_call = ToolCall {
            tool: "pack_context".into(),
            arguments: json!({
                "mode": "comprehend",
                "path": compiler,
                "note": "AGENT-3721 council_design: Design pack; never land; never execute_ast_surgery. Upgrade path = ponytail_implement / Job A after a new implement/edit goal."
            }),
        };
        let council_reply = json!({
            "tool": "pack_context",
            "mode": "comprehend",
            "ok": true,
            "path": compiler,
            "clamped": false,
            "context_loss": false,
        });

        // Same Design goal + last comprehend: done, no surgery, upgrade_path named.
        let done = compile_mission(&MissionGoal {
            goal: "how should we architect the next fluency rail".into(),
            last_call: Some(council_call.clone()),
            last_reply: Some(council_reply.clone()),
            ..Default::default()
        });
        assert!(done.ok, "{:?}", done.refuse_code);
        assert_eq!(done.playbook_id, Some("council_design"));
        assert_eq!(done.continuation_kind, Some("done"));
        assert!(done.next_calls.is_empty());
        assert!(!done
            .next_calls
            .iter()
            .any(|c| c.tool == "execute_ast_surgery"));
        assert_eq!(
            done.recovery_hint
                .get("upgrade_path")
                .and_then(|v| v.as_str()),
            Some("ponytail_implement")
        );

        // New implement goal + Council last-call note → ponytail reuse query.
        let handoff = compile_mission(&MissionGoal {
            goal: "implement the fluency rail we just designed".into(),
            last_call: Some(council_call.clone()),
            last_reply: Some(council_reply.clone()),
            ..Default::default()
        });
        assert!(handoff.ok, "{:?}", handoff.refuse_code);
        assert_eq!(handoff.playbook_id, Some("ponytail_implement"));
        assert_eq!(handoff.continuation_kind, Some("advance"));
        assert_eq!(handoff.j_estimate, Some(CONTINUATION_J_HAT));
        assert_eq!(handoff.next_calls.len(), 1);
        assert_eq!(handoff.next_calls[0].tool, "query_ast_node");
        assert!(!handoff
            .next_calls
            .iter()
            .any(|c| c.tool == "execute_ast_surgery"));
        assert!(!handoff.land_emitted);

        // Fresh implement + fluency (no last-reply) now selects ponytail, not Read-80.
        let fresh = compile_mission(&MissionGoal {
            goal: "implement the fluency rail we just designed".into(),
            ..Default::default()
        });
        assert_eq!(fresh.playbook_id, Some("ponytail_implement"));
        assert_eq!(fresh.j_estimate, Some(240.0));
        assert!(!fresh
            .next_calls
            .iter()
            .any(|c| c.tool == "execute_ast_surgery"));

        // Ponytail's own comprehend last-call is not a Council pack → done, no loop.
        let pony_done = compile_mission(&MissionGoal {
            goal: "implement the fluency rail we just designed".into(),
            last_call: Some(ToolCall {
                tool: "pack_context".into(),
                arguments: json!({
                    "mode": "comprehend",
                    "path": compiler,
                    "note": "AGENT-3719 Ponytail: reuse check before Mut; never land; never surgery-first."
                }),
            }),
            last_reply: Some(council_reply.clone()),
            ..Default::default()
        });
        assert_eq!(pony_done.playbook_id, Some("ponytail_implement"));
        assert_eq!(pony_done.continuation_kind, Some("done"));
        assert!(pony_done.next_calls.is_empty());

        // same_payload_retry: re-emit the identical Council comprehend.
        let retry = compile_mission(&MissionGoal {
            goal: "how should we architect the next fluency rail".into(),
            last_call: Some(council_call.clone()),
            last_reply: Some(json!({
                "tool": "pack_context",
                "mode": "comprehend",
                "ok": true,
                "path": compiler,
                "clamped": true,
                "context_loss": false,
            })),
            ..Default::default()
        });
        // clamped comprehend with no paths array raises threshold; if the
        // narrowed call matches the last fingerprint → same_payload_retry.
        assert!(
            retry.refuse_code == Some("same_payload_retry")
                || retry.continuation_kind == Some("narrow_clamp")
                || retry.continuation_kind == Some("same_payload_retry"),
            "got kind={:?} refuse={:?}",
            retry.continuation_kind,
            retry.refuse_code
        );
        assert!(!retry
            .next_calls
            .iter()
            .any(|c| c.tool == "execute_ast_surgery"));

        // Explicit same-fingerprint retry (no clamp) after Council pack.
        let same = compile_mission(&MissionGoal {
            goal: "how should we architect the next fluency rail".into(),
            last_call: Some(council_call.clone()),
            last_reply: Some(json!({
                "ok": false,
                "refuse_code": "demo",
                "recovery_hint": {
                    "next_call": {
                        "tool": "pack_context",
                        "arguments": {
                            "mode": "comprehend",
                            "path": compiler,
                            "note": "AGENT-3721 council_design: Design pack; never land; never execute_ast_surgery. Upgrade path = ponytail_implement / Job A after a new implement/edit goal."
                        }
                    }
                }
            })),
            ..Default::default()
        });
        assert_eq!(same.refuse_code, Some("same_payload_retry"));
        assert_eq!(same.continuation_kind, Some("same_payload_retry"));
        assert!(same.next_calls.is_empty());

        // Init Council names the upgrade path.
        let init = compile_mission(&MissionGoal {
            goal: "how should we architect the next fluency rail".into(),
            ..Default::default()
        });
        assert_eq!(
            init.recovery_hint
                .get("upgrade_path")
                .and_then(|v| v.as_str()),
            Some("ponytail_implement")
        );
    }

    #[test]
    fn fluency_lexicon_search_sast_verify_slash_and_checklist() {
        let world = compile_mission(&MissionGoal {
            goal: "what is the world field".into(),
            ..Default::default()
        });
        assert_eq!(world.playbook_id, Some("comprehend_known_file"));
        assert!(!world.land_emitted);
        assert_eq!(
            world.next_calls[0].arguments["path"],
            "crates/symbotree-daemon/src/world.rs"
        );
        assert!(world.to_json().get("checklist").is_some());

        let unknown = compile_mission(&MissionGoal {
            goal: "Can we improve the frobnicator".into(),
            ..Default::default()
        });
        assert_eq!(unknown.playbook_id, Some("explore_unknown_crate"));
        assert!(unknown.land_emitted);

        let search = compile_mission(&MissionGoal {
            goal: "search the repo for from_names".into(),
            ..Default::default()
        });
        assert_eq!(search.playbook_id, Some("locate_known_symbol"));
        assert!(!search.land_emitted);
        assert_eq!(search.next_calls[0].arguments["name"], "from_names");
        assert!(search.next_calls[0].arguments.get("path").is_none());

        let sec = compile_mission(&MissionGoal {
            goal: "security-review crates/symbotree-daemon/src/allowlist.rs".into(),
            ..Default::default()
        });
        assert_eq!(sec.playbook_id, Some("sast_known_file"));
        assert!(!sec.land_emitted);

        let simplify = compile_mission(&MissionGoal {
            goal: "/simplify the helper".into(),
            ..Default::default()
        });
        assert_eq!(simplify.playbook_id, Some("ponytail_implement"));
        assert!(!simplify.land_emitted);

        let plan = compile_mission(&MissionGoal {
            goal: "/plan the fluency compiler".into(),
            ..Default::default()
        });
        assert_eq!(plan.playbook_id, Some("council_design"));
        assert!(!plan.land_emitted);

        let implement = compile_mission(&MissionGoal {
            goal: "implement yagni shortest-diff helper for fluency".into(),
            ..Default::default()
        });
        assert_eq!(implement.playbook_id, Some("ponytail_implement"));
        assert_eq!(implement.j_estimate, Some(240.0));

        let verify = compile_mission(&MissionGoal {
            goal: "verify this".into(),
            ..Default::default()
        });
        assert_eq!(verify.playbook_id, Some("verify_on_apply"));
        assert!(!verify.land_emitted);

        let job_a = compile_mission(&MissionGoal {
            goal: "edit allowlist.rs::from_names".into(),
            ..Default::default()
        });
        assert_eq!(job_a.playbook_id, Some("locate_edit_known_symbol"));
    }

    fn assert_connect_trace_query_then_travel(reply: &MissionReply, from: &str, to: &str) {
        assert!(reply.ok, "{:?}", reply.refuse_code);
        assert_eq!(reply.playbook_id, Some("world_navigate"));
        assert!(!reply.land_emitted);
        assert_eq!(reply.mcp_tools_new, 0);
        assert!(reply.prompt_ir.as_ref().is_some_and(|ir| {
            ir.get("signals")
                .and_then(|s| s.get("graph_path"))
                .and_then(|v| v.as_bool())
                == Some(true)
        }));
        assert_eq!(reply.next_calls.len(), 3);
        assert_eq!(reply.next_calls[0].tool, "query_ast_node");
        assert_eq!(reply.next_calls[1].tool, "query_ast_node");
        assert_eq!(reply.next_calls[2].tool, "pack_context");
        assert_eq!(
            reply.next_calls[0]
                .arguments
                .get("name")
                .and_then(|v| v.as_str()),
            Some(from.rsplit("::").next().unwrap_or(from))
        );
        assert_eq!(
            reply.next_calls[1]
                .arguments
                .get("name")
                .and_then(|v| v.as_str()),
            Some(to.rsplit("::").next().unwrap_or(to))
        );
        assert_eq!(
            reply.next_calls[2]
                .arguments
                .get("mode")
                .and_then(|v| v.as_str()),
            Some("travel")
        );
        assert_eq!(
            reply.next_calls[2]
                .arguments
                .get("from")
                .and_then(|v| v.as_str()),
            Some(from)
        );
        assert_eq!(
            reply.next_calls[2]
                .arguments
                .get("to")
                .and_then(|v| v.as_str()),
            Some(to)
        );
        assert!(reply.next_calls[2].arguments.get("world_id").is_none());
        assert!(!reply.next_calls.iter().any(|c| {
            c.tool.contains("grep")
                || c.tool.contains("codebase_search")
                || c.arguments.get("mode").and_then(|v| v.as_str()) == Some("land")
        }));
    }

    #[test]
    fn fluency_3740_connect_trace_query_then_travel() {
        let connect = compile_mission(&MissionGoal {
            goal: "how does foo connect to bar".into(),
            ..Default::default()
        });
        assert_connect_trace_query_then_travel(&connect, "foo", "bar");

        let trace = compile_mission(&MissionGoal {
            goal: "trace foo to bar".into(),
            ..Default::default()
        });
        assert_connect_trace_query_then_travel(&trace, "foo", "bar");

        let between = compile_mission(&MissionGoal {
            goal: "path between a.rs::caller and b.rs::foo".into(),
            ..Default::default()
        });
        assert_connect_trace_query_then_travel(&between, "a.rs::caller", "b.rs::foo");
        assert_eq!(
            between.next_calls[0]
                .arguments
                .get("path")
                .and_then(|v| v.as_str()),
            Some("a.rs")
        );
        assert_eq!(
            between.next_calls[1]
                .arguments
                .get("path")
                .and_then(|v| v.as_str()),
            Some("b.rs")
        );

        let reach = compile_mission(&MissionGoal {
            goal: "how does foo reach bar".into(),
            ..Default::default()
        });
        assert_connect_trace_query_then_travel(&reach, "foo", "bar");

        let from_to = compile_mission(&MissionGoal {
            goal: "path from foo to bar".into(),
            ..Default::default()
        });
        assert_connect_trace_query_then_travel(&from_to, "foo", "bar");
    }

    #[test]
    fn fluency_3740_connect_trace_does_not_steal() {
        let how = compile_mission(&MissionGoal {
            goal: "how does foo work".into(),
            ..Default::default()
        });
        assert_eq!(how.playbook_id, Some("explore_unknown_crate"));
        assert!(how.prompt_ir.as_ref().is_none_or(|ir| {
            ir.get("signals")
                .and_then(|s| s.get("graph_path"))
                .and_then(|v| v.as_bool())
                != Some(true)
        }));

        let explain = compile_mission(&MissionGoal {
            goal: "explain pack_context".into(),
            ..Default::default()
        });
        assert_eq!(explain.playbook_id, Some("comprehend_known_file"));
        assert!(!explain.land_emitted);
        assert_ne!(
            explain.next_calls[0]
                .arguments
                .get("mode")
                .and_then(|v| v.as_str()),
            Some("travel")
        );

        let job_a = compile_mission(&MissionGoal {
            goal: "edit allowlist.rs::from_names".into(),
            ..Default::default()
        });
        assert_eq!(job_a.playbook_id, Some("locate_edit_known_symbol"));
        assert_eq!(job_a.j_estimate, Some(220.0));

        let mut_kind = compile_mission(&MissionGoal {
            goal: "apply parameterized_query template".into(),
            ..Default::default()
        });
        assert_eq!(mut_kind.playbook_id, Some("mutate_via_template"));

        let ponytail = compile_mission(&MissionGoal {
            goal: "implement via ponytail".into(),
            ..Default::default()
        });
        assert_eq!(ponytail.playbook_id, Some("ponytail_implement"));
        assert_eq!(ponytail.next_calls[1].arguments["mode"], "comprehend");

        let council = compile_mission(&MissionGoal {
            goal: "how should we architect the next fluency rail".into(),
            ..Default::default()
        });
        assert_eq!(council.playbook_id, Some("council_design"));

        let search = compile_mission(&MissionGoal {
            goal: "search for from_names".into(),
            ..Default::default()
        });
        assert_eq!(search.playbook_id, Some("locate_known_symbol"));
        assert_ne!(
            search.next_calls[0]
                .arguments
                .get("mode")
                .and_then(|v| v.as_str()),
            Some("travel")
        );

        let nav = compile_mission(&MissionGoal {
            goal: "navigate fluency continent".into(),
            ..Default::default()
        });
        assert_eq!(nav.playbook_id, Some("world_navigate"));
        assert!(nav.land_emitted);
        assert_eq!(
            nav.next_calls[0]
                .arguments
                .get("mode")
                .and_then(|v| v.as_str()),
            Some("land")
        );
        assert!(nav.prompt_ir.as_ref().is_none_or(|ir| {
            ir.get("signals")
                .and_then(|s| s.get("graph_path"))
                .and_then(|v| v.as_bool())
                != Some(true)
        }));
    }

    #[test]
    fn fluency_3740_connect_trace_continuation_binds_travel() {
        let goal = MissionGoal {
            goal: "how does foo connect to bar".into(),
            ..Default::default()
        };
        let init = compile_mission(&goal);
        assert_eq!(init.next_calls[0].arguments["name"], "foo");

        let after_q1 = compile_mission(&MissionGoal {
            last_reply: Some(json!({
                "ok": true,
                "tool": "query_ast_node",
                "name": "foo",
                "path": "samples/world-4011/a.rs",
                "match_count": 1,
                "matches": [{"name": "foo", "hash": "aa", "node_id": 1}]
            })),
            last_call: Some(init.next_calls[0].clone()),
            ..goal.clone()
        });
        assert_eq!(after_q1.continuation_kind, Some("advance"));
        assert_eq!(after_q1.next_calls.len(), 1);
        assert_eq!(after_q1.next_calls[0].tool, "query_ast_node");
        assert_eq!(after_q1.next_calls[0].arguments["name"], "bar");
        assert!(!after_q1.land_emitted);

        let after_q2 = compile_mission(&MissionGoal {
            last_reply: Some(json!({
                "ok": true,
                "tool": "query_ast_node",
                "name": "bar",
                "path": "samples/world-4011/b.rs",
                "match_count": 1,
                "matches": [{"name": "bar", "hash": "bb", "node_id": 2}]
            })),
            last_call: Some(init.next_calls[1].clone()),
            ..goal.clone()
        });
        assert_eq!(after_q2.continuation_kind, Some("advance"));
        assert_eq!(after_q2.next_calls.len(), 1);
        assert_eq!(after_q2.next_calls[0].tool, "pack_context");
        assert_eq!(after_q2.next_calls[0].arguments["mode"], "travel");
        assert_eq!(after_q2.next_calls[0].arguments["from"], "foo");
        assert_eq!(after_q2.next_calls[0].arguments["to"], "bar");
        assert!(!after_q2.land_emitted);
        assert!(!after_q2.next_calls[0].arguments["from"]
            .as_str()
            .unwrap()
            .contains("H_node"));
    }

    #[test]
    fn fluency_3740_named_miss_comprehends_not_inferred_travel() {
        let goal = MissionGoal {
            goal: "how does foo connect to bar".into(),
            ..Default::default()
        };
        let miss = compile_mission(&MissionGoal {
            last_reply: Some(json!({
                "ok": true,
                "not_found": true,
                "tool": "query_ast_node",
                "name": "foo",
                "path": "samples/world-4011/c.rs",
                "match_count": 0,
                "matches": []
            })),
            last_call: Some(ToolCall {
                tool: "query_ast_node".into(),
                arguments: json!({ "name": "foo" }),
            }),
            ..goal.clone()
        });
        assert_eq!(miss.continuation_kind, Some("named_miss"));
        assert_eq!(miss.next_calls[0].tool, "pack_context");
        assert_eq!(miss.next_calls[0].arguments["mode"], "comprehend");
        assert_eq!(
            miss.next_calls[0].arguments["path"],
            "samples/world-4011/c.rs"
        );

        let ambig = compile_mission(&MissionGoal {
            last_reply: Some(json!({
                "ok": true,
                "tool": "query_ast_node",
                "name": "foo",
                "path": "samples/world-4011/c.rs",
                "match_count": 2,
                "matches": [
                    {"name": "foo", "hash": "aa", "node_id": 1},
                    {"name": "foo", "hash": "bb", "node_id": 2}
                ]
            })),
            last_call: Some(ToolCall {
                tool: "query_ast_node".into(),
                arguments: json!({ "name": "foo" }),
            }),
            ..goal
        });
        assert_eq!(ambig.continuation_kind, Some("named_miss"));
        assert_eq!(ambig.next_calls[0].arguments["mode"], "comprehend");
        assert_ne!(
            ambig.next_calls[0]
                .arguments
                .get("mode")
                .and_then(|v| v.as_str()),
            Some("travel")
        );
    }

    #[test]
    fn fluency_3741_first_compile_face_has_no_compact_hint() {
        let job_a = compile_mission(&MissionGoal {
            goal: "edit allowlist.rs::from_names".into(),
            ..Default::default()
        });
        let mut_r = compile_mission(&MissionGoal {
            goal: "apply parameterized_query template".into(),
            ..Default::default()
        });
        let pony = compile_mission(&MissionGoal {
            goal: "implement via ponytail".into(),
            ..Default::default()
        });
        let council = compile_mission(&MissionGoal {
            goal: "how should we architect the next fluency rail".into(),
            ..Default::default()
        });
        let connect = compile_mission(&MissionGoal {
            goal: "how does foo connect to bar".into(),
            ..Default::default()
        });
        assert_eq!(job_a.playbook_id, Some("locate_edit_known_symbol"));
        assert_eq!(mut_r.playbook_id, Some("mutate_via_template"));
        assert_eq!(pony.playbook_id, Some("ponytail_implement"));
        assert_eq!(council.playbook_id, Some("council_design"));
        assert_eq!(connect.playbook_id, Some("world_navigate"));
        assert_eq!(connect.next_calls.len(), 3);
        assert_eq!(connect.next_calls[2].arguments["mode"], "travel");
        for reply in [&job_a, &mut_r, &pony, &council, &connect] {
            let face = reply.to_json()["face"].clone();
            let next = face["next_move_plain"].as_str().unwrap();
            assert!(
                !next.contains(PHASE_BOUNDARY_COMPACT_HINT),
                "first compile must not compact-hint: {next}"
            );
            assert!(!next.contains("/compact"));
            assert_eq!(reply.mcp_tools_new, 0);
        }
        assert!(PLAYBOOKS.len() <= MAX_PLAYBOOKS);
    }

    #[test]
    fn fluency_3741_connect_trace_advance_keeps_query_two() {
        let goal = MissionGoal {
            goal: "how does foo connect to bar".into(),
            ..Default::default()
        };
        let init = compile_mission(&goal);
        let after_q1 = compile_mission(&MissionGoal {
            last_reply: Some(json!({
                "ok": true,
                "tool": "query_ast_node",
                "name": "foo",
                "path": "samples/world-4011/a.rs",
                "match_count": 1,
                "matches": [{"name": "foo", "hash": "aa", "node_id": 1}],
                "tokens_per_goal": 9000,
                "would_have_raw_tokens": 12000
            })),
            last_call: Some(init.next_calls[0].clone()),
            ..goal.clone()
        });
        assert_eq!(after_q1.continuation_kind, Some("advance"));
        assert_eq!(after_q1.next_calls.len(), 1);
        assert_eq!(after_q1.next_calls[0].tool, "query_ast_node");
        assert_eq!(after_q1.next_calls[0].arguments["name"], "bar");
        let next = after_q1.to_json()["face"]["next_move_plain"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(next.contains("query_ast_node"), "{next}");
        assert!(next.contains("name=bar"), "{next}");
        assert!(
            !next.contains(PHASE_BOUNDARY_COMPACT_HINT),
            "query×2 hop is not a compact-only stop: {next}"
        );

        let after_q2 = compile_mission(&MissionGoal {
            last_reply: Some(json!({
                "ok": true,
                "tool": "query_ast_node",
                "name": "bar",
                "path": "samples/world-4011/b.rs",
                "match_count": 1,
                "matches": [{"name": "bar", "hash": "bb", "node_id": 2}],
                "tokens_per_goal": 9000,
                "would_have_raw_tokens": 12000
            })),
            last_call: Some(init.next_calls[1].clone()),
            ..goal
        });
        assert_eq!(after_q2.continuation_kind, Some("advance"));
        assert_eq!(after_q2.next_calls[0].arguments["mode"], "travel");
        let travel = after_q2.to_json()["face"]["next_move_plain"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(
            !travel.contains(PHASE_BOUNDARY_COMPACT_HINT),
            "remaining travel is world-nav: {travel}"
        );
    }

    fn council_design_done(last_reply: Value) -> MissionReply {
        let compiler = "crates/symbotree-daemon/src/mission_compiler.rs";
        compile_mission(&MissionGoal {
            goal: "how should we architect the next fluency rail".into(),
            last_call: Some(ToolCall {
                tool: "pack_context".into(),
                arguments: json!({
                    "mode": "comprehend",
                    "path": compiler,
                    "note": "AGENT-3721 council_design: Design pack; never land; never execute_ast_surgery. Upgrade path = ponytail_implement / Job A after a new implement/edit goal."
                }),
            }),
            last_reply: Some(last_reply),
            ..Default::default()
        })
    }

    #[test]
    fn fluency_3741_done_with_hot_meters_emits_compact_hint() {
        let done = council_design_done(json!({
            "tool": "pack_context",
            "mode": "comprehend",
            "ok": true,
            "path": "crates/symbotree-daemon/src/mission_compiler.rs",
            "clamped": false,
            "context_loss": false,
            "tokens_per_goal": 1436,
            "would_have_raw_tokens": 56987
        }));
        assert_eq!(done.continuation_kind, Some("done"));
        assert!(done.next_calls.is_empty());
        assert_eq!(done.mcp_tools_new, 0);
        let face = done.to_json()["face"].clone();
        let next = face["next_move_plain"].as_str().unwrap();
        let recovery = face["recovery_plain"].as_str().unwrap();
        assert!(next.starts_with("Stop. No next tool call."), "{next}");
        assert!(
            next.contains(PHASE_BOUNDARY_COMPACT_HINT),
            "hot meters at done must hint: {next}"
        );
        assert!(recovery.contains(PHASE_BOUNDARY_COMPACT_HINT), "{recovery}");
        assert_eq!(done.recovery_hint["phase_boundary_compact"], true);
        assert!(!next.contains("/compact"));
        assert!(!next.to_lowercase().contains("host compact"));
        assert!(!recovery.contains("/compact"));
        assert!(!next.to_lowercase().contains("compact tool"));
    }

    #[test]
    fn fluency_3741_done_without_meters_has_no_compact_hint() {
        let done = council_design_done(json!({
            "tool": "pack_context",
            "mode": "comprehend",
            "ok": true,
            "path": "crates/symbotree-daemon/src/mission_compiler.rs",
            "clamped": false,
            "context_loss": false
        }));
        assert_eq!(done.continuation_kind, Some("done"));
        assert_eq!(
            done.to_json()["face"]["next_move_plain"],
            "Stop. No next tool call."
        );
        assert_ne!(done.recovery_hint["phase_boundary_compact"], true);
        let recovery = done.to_json()["face"]["recovery_plain"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(
            !recovery.contains(PHASE_BOUNDARY_COMPACT_HINT),
            "{recovery}"
        );
    }

    #[test]
    fn fluency_3741_done_below_bound_has_no_compact_hint() {
        let done = council_design_done(json!({
            "tool": "pack_context",
            "mode": "comprehend",
            "ok": true,
            "path": "crates/symbotree-daemon/src/mission_compiler.rs",
            "clamped": false,
            "context_loss": false,
            "tokens_per_goal": 7999,
            "would_have_raw_tokens": 100
        }));
        assert_eq!(done.continuation_kind, Some("done"));
        assert_eq!(
            done.to_json()["face"]["next_move_plain"],
            "Stop. No next tool call."
        );
    }

    fn agent_3742_sidecar_path() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../")
            .join(PLAYBOOKS_FINGERPRINT_SIDECAR_REL)
    }

    #[test]
    fn fluency_3742_playbooks_fingerprint_sidecar() {
        let path = agent_3742_sidecar_path();
        let want = std::fs::read_to_string(&path).unwrap_or_default();
        let committed: Value = serde_json::from_str(&want).unwrap_or(Value::Null);
        let live = playbook_fingerprint_sidecar();
        if !playbook_fingerprints_match_sidecar(&committed) {
            let _ = std::fs::write(
                "/tmp/AGENT-3742-playbooks-fingerprint.got.json",
                serde_json::to_string_pretty(&live).unwrap() + "\n",
            );
        }
        assert!(
            playbook_fingerprints_match_sidecar(&committed),
            "AGENT-3742 PLAYBOOKS fingerprint sidecar drifted; regen with \
             `symbotree-mission-compiler update-fingerprints` \
             (see /tmp/AGENT-3742-playbooks-fingerprint.got.json)"
        );
        let live_tools = live["mcp_tools"].as_array().expect("mcp_tools");
        let committed_tools = committed["mcp_tools"].as_array().expect("mcp_tools");
        assert_eq!(live_tools, committed_tools);
        assert_eq!(PLAYBOOKS.len(), 20);
        assert!(PLAYBOOKS.len() <= MAX_PLAYBOOKS);
        assert_eq!(mcp_tools().len(), 17);
        assert!(!mcp_tools().iter().any(|t| t.name == "god_nodes"));
        assert!(!mcp_tools().iter().any(|t| t.name == "query_graph"));
        assert!(!crate::allowlist::AUTONOMY_EDGE_TOOLS.contains(&"god_nodes"));
        assert!(!crate::allowlist::AUTONOMY_EDGE_TOOLS.contains(&"pack_context"));
        assert_eq!(crate::allowlist::AUTONOMY_EDGE_TOOLS.len(), 8);
        for p in PLAYBOOKS {
            let reply = compile_mission(&MissionGoal {
                goal: format!("force {}", p.id),
                force_playbook: Some(p.id.to_string()),
                ..Default::default()
            });
            assert_eq!(reply.playbook_id, Some(p.id));
            assert_eq!(reply.mcp_tools_new, 0);
            let first = reply.next_calls.first().expect("first call");
            let committed_fp = committed["playbooks"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|row| row["id"] == p.id)
                .and_then(|row| row["fingerprint"].as_str())
                .unwrap();
            assert_eq!(matcher_fingerprint(first), committed_fp, "{}", p.id);
        }
    }

    #[test]
    fn fluency_3742_path_name_fills_do_not_churn() {
        let a = compile_mission(&MissionGoal {
            goal: "edit allowlist.rs::from_names".into(),
            ..Default::default()
        });
        let b = compile_mission(&MissionGoal {
            goal: "edit crates/symbotree-daemon/src/platform.rs::dispatch".into(),
            path: Some("crates/symbotree-daemon/src/platform.rs".into()),
            name: Some("dispatch".into()),
            ..Default::default()
        });
        assert_eq!(a.playbook_id, Some("locate_edit_known_symbol"));
        assert_eq!(b.playbook_id, Some("locate_edit_known_symbol"));
        assert_eq!(
            matcher_fingerprint(&a.next_calls[0]),
            matcher_fingerprint(&b.next_calls[0])
        );
        assert!(matcher_fingerprint(&a.next_calls[0]).contains("query_ast_node"));
        assert!(
            !matcher_fingerprint(&a.next_calls[0]).contains("allowlist.rs"),
            "{}",
            matcher_fingerprint(&a.next_calls[0])
        );
        assert!(!matcher_fingerprint(&a.next_calls[0]).contains("from_names"));
    }

    #[test]
    fn fluency_3742_connect_trace_does_not_steal_travel() {
        let connect = compile_mission(&MissionGoal {
            goal: "how does foo connect to bar".into(),
            ..Default::default()
        });
        assert_eq!(connect.playbook_id, Some("world_navigate"));
        assert_eq!(connect.next_calls[0].tool, "query_ast_node");
        assert_eq!(
            connect.next_calls[0]
                .arguments
                .get("name")
                .and_then(|v| v.as_str()),
            Some("foo")
        );
        let continent = compile_mission(&MissionGoal {
            goal: "navigate travel probe to continent".into(),
            ..Default::default()
        });
        assert_eq!(continent.playbook_id, Some("world_navigate"));
        assert_eq!(
            continent.next_calls[0]
                .arguments
                .get("mode")
                .and_then(|v| v.as_str()),
            Some("land")
        );
        let world = PLAYBOOKS
            .iter()
            .find(|p| p.id == "world_navigate")
            .expect("world_navigate");
        let canonical = matcher_fingerprint(&playbook_canonical_first_call(world).unwrap());
        assert!(canonical.contains("\"mode\":\"land\""), "{canonical}");
        assert!(!canonical.contains("query_ast_node"), "{canonical}");
    }

    #[test]
    fn fluency_3742_id_fingerprint_mismatch_fails_check() {
        let live = playbook_fingerprint_sidecar();
        assert!(playbook_fingerprints_match_sidecar(&live));
        let mut swapped = live.clone();
        let rows = swapped["playbooks"].as_array_mut().expect("playbooks");
        let fp0 = rows[0]["fingerprint"].clone();
        let fp1 = rows[1]["fingerprint"].clone();
        if fp0 != fp1 {
            rows[0]["fingerprint"] = fp1;
            rows[1]["fingerprint"] = fp0;
            assert!(
                !playbook_fingerprints_match_sidecar(&swapped),
                "id↔fingerprint swap must fail the sidecar check"
            );
        } else {
            rows[0]["fingerprint"] = json!("deliberate-mismatch");
            assert!(!playbook_fingerprints_match_sidecar(&swapped));
        }
        let locate = compile_mission(&MissionGoal {
            goal: "edit allowlist.rs::from_names".into(),
            ..Default::default()
        });
        assert_eq!(locate.playbook_id, Some("locate_edit_known_symbol"));
        assert_eq!(locate.next_calls[0].tool, "query_ast_node");
        let mut_rail = compile_mission(&MissionGoal {
            goal: "apply parameterized_query template".into(),
            ..Default::default()
        });
        assert_eq!(mut_rail.playbook_id, Some("mutate_via_template"));
        let pony = compile_mission(&MissionGoal {
            goal: "implement AGENT-3742 PLAYBOOKS fingerprint sidecar".into(),
            ..Default::default()
        });
        assert_eq!(pony.playbook_id, Some("ponytail_implement"));
        let council = compile_mission(&MissionGoal {
            goal: "how should we architect the next fluency rail".into(),
            ..Default::default()
        });
        assert_eq!(council.playbook_id, Some("council_design"));
        let done = council_design_done(json!({
            "tool": "pack_context",
            "mode": "comprehend",
            "ok": true,
            "path": "crates/symbotree-daemon/src/mission_compiler.rs",
            "clamped": false,
            "context_loss": false
        }));
        assert_eq!(
            done.to_json()["face"]["next_move_plain"],
            "Stop. No next tool call."
        );
    }

    #[test]
    #[ignore = "AGENT-3742 regen: cargo test -p symbotree-daemon fluency_3742_update_fingerprints -- --ignored --exact"]
    fn fluency_3742_update_fingerprints() {
        let path = agent_3742_sidecar_path();
        let body =
            serde_json::to_string_pretty(&playbook_fingerprint_sidecar()).expect("json") + "\n";
        std::fs::write(&path, body).expect("write sidecar");
    }

    const PROMPT_IR_GOLDEN_GOALS: &[&str] = &[
        "Can we improve the fluency feature in symbotree",
        "Can we improve the frobnicator",
        "how does crates/symbotree-daemon/src/mission_compiler.rs work",
        "how does pack_context work",
        "explain ctxpack session accounting",
        "what is a playbook in this compiler",
        "improve crates/symbotree-daemon/src/mission_compiler.rs::initiation_matches",
        "edit allowlist.rs::from_names",
        "understand allowlist.rs::from_names",
        "apply parameterized_query template",
        "implement via ponytail",
        "yagni shortest working diff",
        "How does the mission compiler SelectPlaybook and emit next_calls",
        "Understand the fluency feature including parameterized_query rails",
        "compare locate_edit and mutate_via_template",
        "navigate fluency continent",
        "navigate path to platform.rs continent",
        "heavy roam explore roam world.rs outlier T=853",
        "explore unknown crate atlas",
        "How are you using the symbotree",
        "explain how the world atlas works",
        "verify on apply the bundle",
        "l5 promote human_unlock_3710",
        "new file empty module",
        "json patch heading hub",
        "sast scan known file",
        "heal queue drain",
        "heal sast scan known file",
        "resume null-delta evolve",
        "read docs/project-files/16-agent-fluency/FLUENCY.md overview",
        "implement PromptIR struct for fluency Phase 2",
        "how should we architect the next fluency rail",
        "how should we architect the next fluency rail; do not implement",
        "how does foo connect to bar",
        "trace foo to bar",
        "path between a.rs::caller and b.rs::foo",
    ];

    #[test]
    fn fluency_3740_prompt_ir_sidecar_golden() {
        let sidecar = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/project-files/16-agent-fluency/AGENT-3740-prompt-ir-golden.json");
        let want = std::fs::read_to_string(&sidecar).unwrap_or_default();
        let goals = [
            "how does foo connect to bar",
            "trace foo to bar",
            "path between a.rs::caller and b.rs::foo",
        ];
        let rows: Vec<Value> = goals
            .iter()
            .map(|goal| {
                let (path, name) = parse_path_name_from_goal(goal);
                let ir = compile_prompt_ir(goal, &path, &name);
                json!({ "goal": goal, "ir": ir.to_json() })
            })
            .collect();
        let got = serde_json::to_string_pretty(&rows).expect("serialize") + "\n";
        if got != want {
            let _ = std::fs::write("/tmp/AGENT-3740-prompt-ir-golden.got.json", &got);
        }
        assert_eq!(
            got, want,
            "AGENT-3740 Prompt-IR sidecar golden drifted; see /tmp/AGENT-3740-prompt-ir-golden.got.json"
        );
        for row in &rows {
            assert_eq!(row["ir"]["signals"]["graph_path"], true);
            assert_eq!(row["ir"]["world_navigate"], false);
        }
        assert!(PLAYBOOKS.len() <= MAX_PLAYBOOKS);
    }

    #[test]
    fn fluency_3721_prompt_ir_golden() {
        let rows: Vec<Value> = PROMPT_IR_GOLDEN_GOALS
            .iter()
            .map(|goal| {
                let (path, name) = parse_path_name_from_goal(goal);
                let ir = compile_prompt_ir(goal, &path, &name);
                json!({ "goal": goal, "ir": ir.to_json() })
            })
            .collect();
        let got = serde_json::to_string_pretty(&rows).expect("serialize") + "\n";
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/project-files/16-agent-fluency/AGENT-3721-prompt-ir-golden.json");
        let want = std::fs::read_to_string(&path).unwrap_or_default();
        if got != want {
            let _ = std::fs::write("/tmp/AGENT-3721-prompt-ir-golden.got.json", &got);
        }
        assert_eq!(
            got, want,
            "Prompt-IR golden drifted; see /tmp/AGENT-3721-prompt-ir-golden.got.json"
        );
        assert!(
            rows.len() >= 30,
            "need ≥30 golden goals, got {}",
            rows.len()
        );
    }

    #[test]
    fn fluency_3722_face_envelope_first_party() {
        let compiler = "crates/symbotree-daemon/src/mission_compiler.rs";
        let design = compile_mission(&MissionGoal {
            goal: "how should we architect the next fluency rail".into(),
            ..Default::default()
        });
        assert_eq!(design.playbook_id, Some("council_design"));
        assert_eq!(design.j_estimate, Some(90.0));
        assert_eq!(design.next_calls.len(), 1);
        assert!(design
            .next_calls
            .iter()
            .all(|c| c.tool != "face" && c.tool != "execute_ast_surgery"));

        let face = design.to_json()["face"].clone();
        assert_eq!(face["name"], "Fluency");
        assert_eq!(face["role"], "compiler_colleague");
        assert_eq!(face["shape"], "plain");
        let next = face["next_move_plain"].as_str().unwrap();
        assert!(next.contains("pack_context"), "{next}");
        assert!(next.contains("comprehend"), "{next}");
        assert!(next.contains(compiler), "{next}");
        assert_eq!(face["upgrade_path"], "ponytail_implement");
        assert!(face["next_move_markup"].is_null());
        assert_eq!(face["lower"]["technique"], "htn");
        assert_eq!(face["lower"]["method"], "council_design");
        assert_eq!(face["lower"]["primitives"][0], "pack_context");
        assert!(face["lower"]["cheaper_if"].is_null());

        let unbound = compile_mission(&MissionGoal {
            goal: "How self evolution recipe works?".into(),
            ..Default::default()
        });
        assert_eq!(unbound.playbook_id, Some("explore_unknown_crate"));
        let unbound_face = unbound.to_json()["face"].clone();
        assert_eq!(unbound_face["lower"]["technique"], "htn");
        assert_eq!(unbound_face["lower"]["method"], "explore_unknown_crate");
        assert!(
            unbound_face["lower"]["cheaper_if"]
                .as_str()
                .unwrap()
                .contains("lexicon FILE"),
            "{}",
            unbound_face["lower"]["cheaper_if"]
        );
        let dumped = serde_json::to_string(&face).unwrap().to_lowercase();
        for banned in [
            "act as claude",
            "act as devin",
            "you are chatgpt",
            "openai system prompt",
        ]
        .iter()
        .chain(FACE_PERSONA_FINGERPRINTS.iter())
        {
            assert!(
                !dumped.contains(banned),
                "vendor fingerprint in face: {banned}"
            );
        }

        let xml = compile_mission(&MissionGoal {
            goal: "how should we architect fluency xml tool schema".into(),
            ..Default::default()
        });
        assert_eq!(xml.playbook_id, Some("council_design"));
        assert_eq!(xml.j_estimate, Some(90.0));
        let xml_face = xml.to_json()["face"].clone();
        assert_eq!(xml_face["shape"], "xml_shaped");
        let markup = xml_face["next_move_markup"].as_str().unwrap();
        assert!(markup.starts_with("<next_call>"));
        assert!(markup.ends_with("</next_call>"));

        let skill = compile_mission(&MissionGoal {
            goal: "implement the fluency skill helper".into(),
            ..Default::default()
        });
        assert_eq!(skill.playbook_id, Some("ponytail_implement"));
        assert_eq!(skill.j_estimate, Some(240.0));
        assert!(skill
            .next_calls
            .iter()
            .all(|c| c.tool != "execute_ast_surgery"));
        let skill_face = skill.to_json()["face"].clone();
        assert_eq!(skill_face["shape"], "skill_first");
        assert!(skill_face["next_move_markup"]
            .as_str()
            .unwrap()
            .contains("symbotree-mission-compiler"));

        let council_call = ToolCall {
            tool: "pack_context".into(),
            arguments: json!({
                "mode": "comprehend",
                "path": compiler,
                "note": "AGENT-3721 council_design: Design pack; never land; never execute_ast_surgery. Upgrade path = ponytail_implement / Job A after a new implement/edit goal."
            }),
        };
        let council_reply = json!({
            "tool": "pack_context",
            "mode": "comprehend",
            "ok": true,
            "path": compiler,
            "clamped": false,
            "context_loss": false,
        });
        let done = compile_mission(&MissionGoal {
            goal: "how should we architect the next fluency rail".into(),
            last_call: Some(council_call),
            last_reply: Some(council_reply),
            ..Default::default()
        });
        assert_eq!(done.continuation_kind, Some("done"));
        assert!(done.next_calls.is_empty());
        assert_eq!(
            done.to_json()["face"]["next_move_plain"],
            "Stop. No next tool call."
        );
        assert_eq!(PLAYBOOKS.len(), 20);
        assert!(PLAYBOOKS.len() <= MAX_PLAYBOOKS);
    }

    #[test]
    fn fluency_3722_face_refuses_adviser_personas() {
        assert_eq!(PLAYBOOKS.len(), 20);
        assert!(PLAYBOOKS
            .iter()
            .all(|p| !p.id.contains("adviser") && !p.id.contains("advisor")));
        for goal in [
            "how should we design fluency given a five-adviser decision council addition",
            "help me decide between shipping and waiting",
        ] {
            let reply = compile_mission(&MissionGoal {
                goal: goal.into(),
                ..Default::default()
            });
            let dumped = serde_json::to_string(&reply.to_json()["face"])
                .unwrap()
                .to_lowercase();
            for banned in FACE_PERSONA_FINGERPRINTS {
                assert!(
                    !dumped.contains(banned),
                    "persona fingerprint in face for {goal}: {banned}"
                );
            }
            assert_ne!(reply.playbook_id, Some("five_adviser_council"));
        }
    }

    #[test]
    fn fluency_3722_lovability_suite_gate() {
        let report = run_lovability_eval();
        assert!(
            report.gate_pass,
            "F15={:.3} F16={:.3} F17={:.3} F18={:.3} |P|={}",
            report.f15_compile_first,
            report.f16_unmissable_next,
            report.f17_recovery_playbook,
            report.f18_cheap_first_stream,
            report.playbook_count
        );
        assert!(report.f15_compile_first >= LOVABILITY_MIN_RATE);
        assert!(report.f16_unmissable_next >= LOVABILITY_MIN_RATE);
        assert_eq!(report.f17_recovery_playbook, 1.0);
        assert!(report.f18_cheap_first_stream >= LOVABILITY_MIN_RATE);
        assert_eq!(report.mcp_tools_new, 0);
        assert_eq!(report.playbook_count, 20);
    }

    #[test]
    fn fluency_3722_self_evolution_runbook_loop() {
        let report = run_self_evolution_eval();
        assert!(
            report.gate_pass,
            "design={} done={} pony={} surgery_first={} fresh={} ver={} soak={} face={} lex_d={} lex_i={} files={} |P|={}",
            report.design_council,
            report.council_done,
            report.implement_ponytail,
            report.implement_surgery_first,
            report.fresh_implement_without_council,
            report.verify_on_apply,
            report.soak_scheduled,
            report.face_fingerprint_clean,
            report.lexicon_design_ok,
            report.lexicon_implement_ok,
            report.lexicon_file_count,
            report.playbook_count
        );
        assert!(report.design_council);
        assert!(report.council_done);
        assert!(report.implement_ponytail);
        assert!(!report.implement_surgery_first);
        assert!(report.fresh_implement_without_council);
        assert!(report.verify_on_apply);
        assert!(report.soak_scheduled);
        assert!(report.face_fingerprint_clean);
        assert!(report.lexicon_design_ok);
        assert!(report.lexicon_implement_ok);
        assert_eq!(report.lexicon_file_count, 5);
        assert_eq!(report.mcp_tools_new, 0);
        assert_eq!(report.playbook_count, 20);
    }

    #[test]
    fn fluency_toolset_lexicon_comprehends_atelier_crate() {
        let path = "crates/symbotree-toolset/src/lib.rs";
        let read = compile_mission(&MissionGoal {
            goal: "how does the toolset work".into(),
            ..Default::default()
        });
        assert_eq!(read.playbook_id, Some("comprehend_known_file"));
        assert_eq!(read.j_estimate, Some(COMPREHEND_R1B_J));
        assert!(!read.land_emitted);
        assert!(
            read.next_calls.is_empty(),
            "small toolset FILE is R1b cheap-first, not pack-first: {:?}",
            read.next_calls
        );
        assert_eq!(read.recovery_hint["action"], "r1b_cheap_first");
        assert_eq!(read.recovery_hint["path"], path);
        assert_eq!(read.prompt_ir.as_ref().unwrap()["lexicon_term"], "toolset");
        assert_eq!(read.mcp_tools_new, 0);

        let implement = compile_mission(&MissionGoal {
            goal: "implement a new toolset application".into(),
            ..Default::default()
        });
        assert_eq!(implement.playbook_id, Some("ponytail_implement"));
        assert!(implement
            .next_calls
            .iter()
            .all(|c| c.tool != "execute_ast_surgery"));
    }
}
