//! LIVE-0004 / LIVE-0011 / LIVE-0010 / LIVE-0013: structured refuse channel for
//! known client hard refuses.
//!
//! Mechanism: return `Ok(json)` with `ok=false` + stable `refuse_code` +
//! actionable `recovery_hint` so MCP `tools/call` delivers
//! `structuredContent` instead of opaque JSON-RPC `-32000` (see
//! `server.rs` tools/call: `Err(PlatformError)` → `-32000`; `Ok(ok:false)` →
//! content with `isError=true` but machine-readable fields — same path as
//! WORLD-3605 `lease_refuse`).
//!
//! Complexity: refuse construction is \(O(1)\) field assembly (fixed key set,
//! no continent discovery / hub pack / Merkle). Never \(\Theta(N)\) full-repo
//! pack as a refuse proof. Happy-path `ok=true` pays zero asymptotic tax.
//!
//! LIVE-0004 codes (do not re-litigate unless live shows regression):
//! `land_budget_floor`, `roam_focus_not_file`, `world_id_blank`.
//!
//! LIVE-0011 codes (residual agent-error `-32000` → structured):
//! `surgery_target_not_found`, `roam_focus_absent`, `probe_binary_not_found`,
//! `usdt_language_unsupported`.
//!
//! LIVE-0013 residual (discovered on live soak matrix G without path/sources):
//! `probe_sources_absent` — `attach_bpftime_probes` with empty `path`/`sources`
//! must return `Ok(ok=false)` rather than `Err(PlatformError)` → opaque `-32000`.
//!
//! LIVE-0010 code (surgery codegen honesty):
//! `language_unsupported_codegen` — no local template for `(language, kind)`
//! outside the AGENT-3704 K_core×L_core product (and other specialty emitters);
//! dry_run stays `applied=0` /
//! `persisted=false`. Prefer this over inventing a rust template in this
//! ticket.
//!
//! LIVE-0008 code (USDT allowlisted JIT fixture + miss honesty):
//! `usdt_source_not_found` — JIT path under session allowlist missing from
//! session cache / plane checkout (not opaque `-32000`). Happy path uses
//! `.symbotree/fixtures/gc_heavy_app.js`.
//!
//! LIVE-0007 (bpftime allowlisted debug binary): happy path uses
//! `.symbotree/fixtures/bpftime_attach_victim` (ELF under session allowlist).
//! Missing binary refuse stays LIVE-0011 `probe_binary_not_found` (shape
//! unchanged); recovery_hint points at the allowlisted binary.
//!
//! Non-goals: new MCP tool, new `pack_context` mode, multi-host unlock,
//! maturity mutation, L5 / promote_ready, full multi-kind rust codegen epic.

use serde_json::{json, Map, Value};

/// Ticket id stamped on every LIVE-0004 refuse envelope.
pub const STRUCTURED_REFUSE_TICKET: &str = "LIVE-0004";

/// Ticket id stamped on LIVE-0011 residual client-error refuses.
pub const LIVE_0011_TICKET: &str = "LIVE-0011";

/// LIVE-0010: rust (and other) surgery codegen template miss → structured refuse.
pub const LIVE_0010_TICKET: &str = "LIVE-0010";

/// LIVE-0008: USDT allowlisted JIT fixture / missing-source structured refuse.
pub const LIVE_0008_TICKET: &str = "LIVE-0008";

/// LIVE-0007: bpftime allowlisted debug-binary fixture enablement.
pub const LIVE_0007_TICKET: &str = "LIVE-0007";

/// LIVE-0013: empty `path`/`sources` on `attach_bpftime_probes` → structured refuse
/// (LIVE-0011 residual that previously escaped as opaque `-32000`).
pub const LIVE_0013_TICKET: &str = "LIVE-0013";

/// KERNEL-4202: hostile apply `path` / missing epoch BoundPath. Not yet a
/// KERNEL-4204 frozen table row — upgrade = `error_id_table_20`.
pub const KERNEL_4202_TICKET: &str = "KERNEL-4202";
/// Wire `path`/`paths` on `execute_ast_surgery` — refuse, never coerce.
pub const APPLY_PATH_FORBIDDEN: &str = "apply_path_forbidden";
/// Apply selector could not mint a BoundPath from the epoch list.
pub const BOUND_PATH_UNRESOLVED: &str = "bound_path_unresolved";

/// KERNEL-4203: public-edge apply refuse. Reuses `capability_denied` — never id 21.
pub const KERNEL_4203_TICKET: &str = crate::allowlist::KERNEL_4203_TICKET;

/// KERNEL-4204: Set 4 §108 frozen twenty. Growth is a new ticket, not silent append.
pub const KERNEL_4204_TICKET: &str = "KERNEL-4204";
/// Wire alias for a missing/stripped `digest_id` (KERNEL-4205). Canonical = `schema_mismatch`.
/// Declared in the 4204 table mapping — never ErrorId 21.
pub const DIGEST_ID_MISSING: &str = "digest_id_missing";
/// Phase-52 owned cap. A 21st variant without a new ticket must fail CI.
pub const ERROR_ID_CAP: usize = 20;
/// Machine table (enum ↔ rows bijection). `include_str` so CI sees the bytes.
pub const ERROR_ID_TABLE_JSON: &str =
    include_str!("../../../docs/project-files/19-kernel/KERNEL-4204-error-id-table-20.json");

/// Phase-52 owned refuse identities (Set 4 §108). LIVE-* / 4202 wires alias these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorId {
    CapabilityDenied,
    SkipMatched,
    DeadlineExceeded,
    RssGuard,
    NodeLimit,
    EpochMismatch,
    ContextLoss,
    Clamped,
    SamePayloadRetry,
    NotFound,
    NoSupportedMatch,
    StaleHash,
    VerifyFailed,
    GateUnavailable,
    ApplyShed,
    SchemaMismatch,
    SessionReset,
    PathOutOfWorkspace,
    LanguageUnsupported,
    BuildMismatch,
}

impl ErrorId {
    pub const ALL: [ErrorId; ERROR_ID_CAP] = [
        Self::CapabilityDenied,
        Self::SkipMatched,
        Self::DeadlineExceeded,
        Self::RssGuard,
        Self::NodeLimit,
        Self::EpochMismatch,
        Self::ContextLoss,
        Self::Clamped,
        Self::SamePayloadRetry,
        Self::NotFound,
        Self::NoSupportedMatch,
        Self::StaleHash,
        Self::VerifyFailed,
        Self::GateUnavailable,
        Self::ApplyShed,
        Self::SchemaMismatch,
        Self::SessionReset,
        Self::PathOutOfWorkspace,
        Self::LanguageUnsupported,
        Self::BuildMismatch,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::CapabilityDenied => "capability_denied",
            Self::SkipMatched => "skip_matched",
            Self::DeadlineExceeded => "deadline_exceeded",
            Self::RssGuard => "rss_guard",
            Self::NodeLimit => "node_limit",
            Self::EpochMismatch => "epoch_mismatch",
            Self::ContextLoss => "context_loss",
            Self::Clamped => "clamped",
            Self::SamePayloadRetry => "same_payload_retry",
            Self::NotFound => "not_found",
            Self::NoSupportedMatch => "no_supported_match",
            Self::StaleHash => "stale_hash",
            Self::VerifyFailed => "verify_failed",
            Self::GateUnavailable => "gate_unavailable",
            Self::ApplyShed => "apply_shed",
            Self::SchemaMismatch => "schema_mismatch",
            Self::SessionReset => "session_reset",
            Self::PathOutOfWorkspace => "path_out_of_workspace",
            Self::LanguageUnsupported => "language_unsupported",
            Self::BuildMismatch => "build_mismatch",
        }
    }

    pub fn from_canonical(s: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|id| id.as_str() == s)
    }

    /// Set 4 §113 recovery verb rendered into `recovery_hint.next_call`.
    pub fn recovery(self) -> &'static str {
        match self {
            Self::DeadlineExceeded | Self::RssGuard | Self::GateUnavailable | Self::ApplyShed => {
                "wait"
            }
            Self::ContextLoss | Self::Clamped | Self::NodeLimit => "narrow",
            Self::EpochMismatch
            | Self::NotFound
            | Self::StaleHash
            | Self::SchemaMismatch
            | Self::SessionReset => "repack",
            Self::VerifyFailed | Self::BuildMismatch => "recompile",
            Self::CapabilityDenied
            | Self::SkipMatched
            | Self::SamePayloadRetry
            | Self::NoSupportedMatch
            | Self::PathOutOfWorkspace
            | Self::LanguageUnsupported => "never",
        }
    }
}

/// One JSON table row (KERNEL-4204 soak lockstep).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorIdTableRow {
    pub id: String,
    pub recovery: String,
    pub aliases: Vec<String>,
    pub soak: String,
}

/// Parsed KERNEL-4204 table. Once per process; never on the happy path of ok=true.
pub fn error_id_table() -> &'static [ErrorIdTableRow] {
    use std::sync::OnceLock;
    static TABLE: OnceLock<Vec<ErrorIdTableRow>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let v: Value =
            serde_json::from_str(ERROR_ID_TABLE_JSON).expect("KERNEL-4204 table JSON must parse");
        let ids = v
            .get("ids")
            .and_then(|x| x.as_array())
            .expect("KERNEL-4204 table needs ids[]");
        ids.iter()
            .map(|row| ErrorIdTableRow {
                id: row["id"].as_str().unwrap_or("").to_string(),
                recovery: row["recovery"].as_str().unwrap_or("").to_string(),
                aliases: row
                    .get("aliases")
                    .and_then(|a| a.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| x.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default(),
                soak: row["soak"].as_str().unwrap_or("").to_string(),
            })
            .collect()
    })
}

/// Map a wire `refuse_code` (canonical or declared alias) onto the frozen twenty.
/// Fluency compiler-internal / PEG / L5 / docs-plane strings return `None`.
pub fn canonical_error_id(wire: &str) -> Option<ErrorId> {
    if let Some(id) = ErrorId::from_canonical(wire) {
        return Some(id);
    }
    for row in error_id_table() {
        if row.aliases.iter().any(|a| a == wire) {
            return ErrorId::from_canonical(&row.id);
        }
    }
    None
}

/// Generated `next_call` (Set 4 §115–§117). Apply never receives `path`.
pub fn error_id_next_call(id: ErrorId) -> Value {
    match id {
        ErrorId::CapabilityDenied | ErrorId::EpochMismatch | ErrorId::NotFound => json!({
            "tool": "query_ast_node",
            "arguments": {
                "name": "<existing_symbol>"
            },
            "note": "KERNEL-4204: observe then execute_ast_surgery with node_id/hash only — never path/paths"
        }),
        ErrorId::ContextLoss | ErrorId::Clamped | ErrorId::NodeLimit => json!({
            "tool": "pack_context",
            "arguments": { "mode": "comprehend", "threshold": 60 },
            "note": "KERNEL-4204: narrow (lower threshold / raise budget); do not retry the same payload"
        }),
        ErrorId::SamePayloadRetry => json!({
            "tool": "query_ast_node",
            "arguments": { "name": "<existing_symbol>" },
            "note": "KERNEL-4204: same_payload_retry → never retry the same call"
        }),
        ErrorId::SchemaMismatch => json!({
            "tool": "pack_context",
            "arguments": { "mode": "comprehend" },
            "get_session": true,
            "note": "KERNEL-4205: schema_mismatch → pay get_session field once then pack; never invent digest_id"
        }),
        ErrorId::StaleHash | ErrorId::SessionReset => json!({
            "tool": "pack_context",
            "arguments": { "mode": "comprehend" },
            "note": "KERNEL-4204: repack / re-read after identity change"
        }),
        ErrorId::VerifyFailed | ErrorId::BuildMismatch => json!({
            "tool": "query_ast_node",
            "arguments": { "name": "<existing_symbol>" },
            "note": "KERNEL-4204: recompile / fix intent; apply only after verify_passed"
        }),
        ErrorId::DeadlineExceeded
        | ErrorId::RssGuard
        | ErrorId::GateUnavailable
        | ErrorId::ApplyShed => json!({
            "tool": "pack_context",
            "arguments": { "mode": "comprehend" },
            "note": "KERNEL-4204: wait, then retry a different or later call"
        }),
        ErrorId::SkipMatched | ErrorId::NoSupportedMatch => json!({
            "tool": "query_ast_node",
            "arguments": { "name": "<existing_symbol>" },
            "note": "KERNEL-4204: no recovery — treat as terminal skip / empty-success"
        }),
        ErrorId::PathOutOfWorkspace | ErrorId::LanguageUnsupported => json!({
            "tool": "query_ast_node",
            "arguments": { "name": "<existing_symbol>" },
            "note": "KERNEL-4204: never retry the forbidden path / unsupported language pair"
        }),
    }
}

/// One soak envelope per frozen id (Set 5 §341–§344). Constructed, O(1).
pub fn error_id_soak(id: ErrorId) -> Value {
    let row = error_id_table()
        .iter()
        .find(|r| r.id == id.as_str())
        .expect("KERNEL-4204 soak row missing — bijection test should have failed first");
    let mut extras = Map::new();
    extras.insert("error_id_table_20".into(), json!(true));
    extras.insert("soak".into(), json!(row.soak));
    extras.insert("recovery".into(), json!(id.recovery()));
    extras.insert("aliases".into(), json!(row.aliases));
    extras.insert("canonical".into(), json!(id.as_str()));
    tool_refuse(
        "error_id_table_20",
        id.as_str(),
        KERNEL_4204_TICKET,
        format!("KERNEL-4204 soak `{}` for `{}`", row.soak, id.as_str()),
        json!({
            "action": id.recovery(),
            "next_call": error_id_next_call(id)
        }),
        extras,
    )
}

/// KERNEL-4205: `digest_id` is required on pack/query/surgery replies.
///
/// Missing / stripped id, or a duplicated session blob without an id, refuse
/// as frozen `schema_mismatch` (never a 21st ErrorId). Wire may echo
/// [`DIGEST_ID_MISSING`] as a declared alias.
pub fn require_digest_id(payload: &Value) -> Result<(), Value> {
    let has_id = payload
        .get("digest_id")
        .and_then(Value::as_str)
        .map(|s| !s.is_empty())
        .unwrap_or(false);
    if has_id {
        return Ok(());
    }
    let duplicate_session_blob = payload.get("get_session").is_some()
        || (payload.get("schema_prefix").is_some() && payload.get("parse_epoch_ticket").is_some());
    let reason = if duplicate_session_blob {
        "duplicate session blob without digest_id"
    } else {
        "digest_id required on pack/query/surgery replies"
    };
    let mut extras = Map::new();
    extras.insert("digest_id_required".into(), json!(true));
    extras.insert(
        "claim_bound_4205".into(),
        json!(crate::parse_epoch::KERNEL_4205_CLAIM_BOUND),
    );
    extras.insert("alias".into(), json!(DIGEST_ID_MISSING));
    extras.insert("canonical".into(), json!(ErrorId::SchemaMismatch.as_str()));
    Err(tool_refuse(
        payload
            .get("tool")
            .and_then(Value::as_str)
            .unwrap_or("pack_context"),
        ErrorId::SchemaMismatch.as_str(),
        crate::parse_epoch::KERNEL_4205_TICKET,
        reason,
        json!({
            "action": ErrorId::SchemaMismatch.recovery(),
            "next_call": error_id_next_call(ErrorId::SchemaMismatch)
        }),
        extras,
    ))
}

/// Session-allowlisted JIT fixture path for USDT inject/attach smoke.
pub const LIVE_0008_USDT_JIT_FIXTURE: &str = ".symbotree/fixtures/gc_heavy_app.js";

/// Session-allowlisted debug ELF for `attach_bpftime_probes` smoke (LIVE-0007).
/// Built from `.symbotree/fixtures/bpftime_attach_victim.c` (`gcc -O0 -g`).
pub const LIVE_0007_BPFTIME_DEBUG_BINARY: &str = ".symbotree/fixtures/bpftime_attach_victim";

/// Companion C source for the LIVE-0007 debug binary (rebuild provenance).
pub const LIVE_0007_BPFTIME_DEBUG_SOURCE: &str = ".symbotree/fixtures/bpftime_attach_victim.c";

/// Allowlisted high-risk C source used with the LIVE-0007 binary in attach smoke.
pub const LIVE_0007_BPFTIME_ATTACH_SOURCE: &str = ".symbotree/fixtures/raw_sql.c";

/// Normative claim bound: refuse is recovery guidance, not success.
pub const STRUCTURED_REFUSE_CLAIM_BOUND: &str =
    "structured_refuse_ok_false_not_success_no_worldcommit_claim";

/// Stable LIVE-0004 refuse codes proven in Phase 0 live baseline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackRefuseCode {
    /// `land` with `budget_tokens < SCHEMA_HEADROOM + MIN_LAND_BODY` (3600).
    LandBudgetFloor,
    /// `roam` focus/path is a directory instead of a source file.
    RoamFocusNotFile,
    /// `world_id` provided but blank / whitespace-only.
    WorldIdBlank,
    /// LIVE-0011: `roam` with world_id set but no focus/path/paths.
    RoamFocusAbsent,
}

impl PackRefuseCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LandBudgetFloor => "land_budget_floor",
            Self::RoamFocusNotFile => "roam_focus_not_file",
            Self::WorldIdBlank => "world_id_blank",
            Self::RoamFocusAbsent => "roam_focus_absent",
        }
    }
}

/// Stable LIVE-0011 / LIVE-0010 refuse codes for non-`pack_context` tool paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientRefuseCode {
    /// `execute_ast_surgery` named target missing from AST.
    SurgeryTargetNotFound,
    /// `attach_bpftime_probes` binary path is not a file.
    ProbeBinaryNotFound,
    /// LIVE-0013: `attach_bpftime_probes` missing `path` and empty `sources`.
    ProbeSourcesAbsent,
    /// `attach_usdt_probes` / `inject_usdt_markers` on non-JIT language.
    UsdtLanguageUnsupported,
    /// LIVE-0010: `execute_ast_surgery` has no local codegen template for
    /// `(language, replacement_kind)` — e.g. rust × `quant_execution_module`
    /// (outside K_core) or typescript × parameterized_query.
    LanguageUnsupportedCodegen,
    /// LIVE-0008: `inject_usdt_markers` / `attach_usdt_probes` JIT path missing
    /// (session cache miss / no plane checkout) — structured, not `-32000`.
    UsdtSourceNotFound,
}

impl ClientRefuseCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SurgeryTargetNotFound => "surgery_target_not_found",
            Self::ProbeBinaryNotFound => "probe_binary_not_found",
            Self::ProbeSourcesAbsent => "probe_sources_absent",
            Self::UsdtLanguageUnsupported => "usdt_language_unsupported",
            Self::LanguageUnsupportedCodegen => "language_unsupported_codegen",
            Self::UsdtSourceNotFound => "usdt_source_not_found",
        }
    }
}

/// Build a minimal honest refuse envelope (\(O(1)\) map insert).
///
/// Required fields: `ok=false`, `refuse_code`, `reason`, `recovery_hint`
/// (with `next_call`), `ticket`, `claim_bound`, `tool`, plus honesty stamps
/// that prevent silent WorldCommit / evolve success claims.
pub fn tool_refuse(
    tool: &str,
    code: &str,
    ticket: &str,
    reason: impl Into<String>,
    recovery_hint: Value,
    extras: Map<String, Value>,
) -> Value {
    let mut obj = Map::new();
    obj.insert("ok".into(), json!(false));
    obj.insert("tool".into(), json!(tool));
    obj.insert("refuse_code".into(), json!(code));
    obj.insert("reason".into(), json!(reason.into()));
    obj.insert("recovery_hint".into(), recovery_hint);
    obj.insert("ticket".into(), json!(ticket));
    obj.insert("claim_bound".into(), json!(STRUCTURED_REFUSE_CLAIM_BOUND));
    // Honesty: refuse never claims durable world / evolve success.
    obj.insert("world_commit_written".into(), json!(false));
    obj.insert("world_commit_loaded".into(), json!(false));
    obj.insert("mcp_tools_new".into(), json!(0));
    obj.insert(
        "complexity".into(),
        json!({
            "refuse_construction": "O(1)",
            "full_repo_pack": "refused",
        }),
    );
    for (k, v) in extras {
        obj.insert(k, v);
    }
    Value::Object(obj)
}

/// Build a pack_context refuse (\(O(1)\); LIVE-0004 field contract).
pub fn pack_refuse(
    code: PackRefuseCode,
    mode: &str,
    reason: impl Into<String>,
    recovery_hint: Value,
    extras: Map<String, Value>,
) -> Value {
    let ticket = match code {
        PackRefuseCode::RoamFocusAbsent => LIVE_0011_TICKET,
        _ => STRUCTURED_REFUSE_TICKET,
    };
    let mut extras = extras;
    extras.insert("mode".into(), json!(mode));
    tool_refuse(
        "pack_context",
        code.as_str(),
        ticket,
        reason,
        recovery_hint,
        extras,
    )
}

/// Land budget floor refuse — recovery: re-call land with \(B \ge\) floor.
pub fn land_budget_floor_refuse(
    got: usize,
    min_land_budget: usize,
    schema_headroom: usize,
    min_body: usize,
) -> Value {
    let reason = format!(
        "pack_context land needs budget_tokens >= {min_land_budget} \
         (schema headroom {schema_headroom} + body {min_body}); got {got}"
    );
    let mut extras = Map::new();
    extras.insert("budget_tokens".into(), json!(got));
    extras.insert(
        "advertised_land_floor_tokens".into(),
        json!(min_land_budget),
    );
    extras.insert("schema_headroom_tokens".into(), json!(schema_headroom));
    extras.insert("min_land_body_tokens".into(), json!(min_body));
    pack_refuse(
        PackRefuseCode::LandBudgetFloor,
        "land",
        reason,
        json!({
            "action": "retry_land",
            "next_call": {
                "tool": "pack_context",
                "mode": "land",
                "budget_tokens": min_land_budget,
                "note": "raise budget_tokens to at least advertised_land_floor_tokens (3600)"
            }
        }),
        extras,
    )
}

/// Roam directory-focus refuse — recovery: pass a source **file** path.
pub fn roam_focus_not_file_refuse(path: &str) -> Value {
    let reason = format!("pack_context focus/path must be a source file, not a directory: {path}");
    let mut extras = Map::new();
    extras.insert("focus_path".into(), json!(path));
    pack_refuse(
        PackRefuseCode::RoamFocusNotFile,
        "roam",
        reason,
        json!({
            "action": "retry_roam_with_source_file",
            "next_call": {
                "tool": "pack_context",
                "mode": "roam",
                "focus": ["<source_file_path>"],
                "note": "replace directory focus with a concrete source file (e.g. crates/.../src/lib.rs)"
            },
            "rejected_path": path
        }),
        extras,
    )
}

/// LIVE-0011: roam with no focus/path/paths — recovery: supply a source file focus.
pub fn roam_focus_absent_refuse() -> Value {
    pack_refuse(
        PackRefuseCode::RoamFocusAbsent,
        "roam",
        "pack_context roam mode requires `focus`, `path`, or non-empty `paths`",
        json!({
            "action": "retry_roam_with_focus",
            "next_call": {
                "tool": "pack_context",
                "mode": "roam",
                "focus": ["<source_file_path>"],
                "note": "after land, pass focus=[source FILE] (not a directory); path/paths aliases also work"
            }
        }),
        Map::new(),
    )
}

/// Blank / whitespace `world_id` refuse — recovery: supply non-empty id.
pub fn world_id_blank_refuse(mode: &str) -> Value {
    let reason = "pack_context world_id must be non-empty when provided (got blank / whitespace)"
        .to_string();
    pack_refuse(
        PackRefuseCode::WorldIdBlank,
        mode,
        reason,
        json!({
            "action": "retry_with_nonempty_world_id",
            "next_call": {
                "tool": "pack_context",
                "mode": mode,
                "world_id": "<non_empty_stable_id>",
                "note": "omit world_id to default, or pass a non-whitespace id; keep stable for the job"
            }
        }),
        Map::new(),
    )
}

/// KERNEL-4202: MCP apply JSON still carried a path string.
pub fn apply_path_forbidden_refuse(hostile_path: &Value) -> Value {
    let mut extras = Map::new();
    extras.insert("persisted".into(), json!(false));
    extras.insert("applied".into(), json!(0));
    extras.insert("write_pending".into(), json!(false));
    extras.insert("dry_run".into(), json!(true));
    extras.insert("hostile_path".into(), hostile_path.clone());
    extras.insert("bound_path_private".into(), json!(true));
    extras.insert(
        "claim_bound_4202".into(),
        json!(crate::parse_epoch::KERNEL_4202_CLAIM_BOUND),
    );
    tool_refuse(
        "execute_ast_surgery",
        APPLY_PATH_FORBIDDEN,
        KERNEL_4202_TICKET,
        "execute_ast_surgery has no path field; address apply by node_id/hash after observe (KERNEL-4202 bound_path_private)",
        json!({
            "action": "observe_then_apply_by_node_id",
            "next_call": {
                "tool": "query_ast_node",
                "note": "KERNEL-4202: MCP apply is pathless. query_ast_node / pack_context still take path (observe). Then execute_ast_surgery with node_id and/or hash only — never path/paths."
            }
        }),
        extras,
    )
}

/// KERNEL-4203: apply on the public-edge artifact — `capability_denied`.
///
/// No 21st ErrorId. Runtime denylist is defense-in-depth; the apply function
/// is compiled out (`nm` token `execute_ast_surgery` absent).
pub fn public_bin_apply_refused() -> Value {
    let mut extras = Map::new();
    extras.insert("persisted".into(), json!(false));
    extras.insert("applied".into(), json!(0));
    extras.insert("write_pending".into(), json!(false));
    extras.insert("dry_run".into(), json!(true));
    extras.insert("public_bin_no_mutator".into(), json!(true));
    extras.insert(
        "canonical".into(),
        json!(ErrorId::CapabilityDenied.as_str()),
    );
    tool_refuse(
        "execute_ast_surgery",
        ErrorId::CapabilityDenied.as_str(),
        KERNEL_4203_TICKET,
        "public edge binary has no apply mutator; SYMBOTREE_ALLOW_TOOLS=all cannot enable execute_ast_surgery (KERNEL-4203 public_bin_no_mutator)",
        json!({
            "action": "never",
            "next_call": error_id_next_call(ErrorId::CapabilityDenied)
        }),
        extras,
    )
}

/// CTXPACK-4305: raw of packable ∧ >8KB ∧ not R1b → `capability_denied`.
///
/// No 21st ErrorId. Q9 `raw_too_large_*` is refused. `recovery_hint.next_call`
/// is the exact `pack_context` (path, threshold, schema). Flag-off until armed.
pub fn use_pack_context_refuse(path: &str, threshold: f64, schema: &str) -> Value {
    let mut extras = Map::new();
    extras.insert(
        "canonical".into(),
        json!(ErrorId::CapabilityDenied.as_str()),
    );
    extras.insert("use_pack_context_refuse".into(), json!(true));
    extras.insert(
        "claim_bound_4305".into(),
        json!(crate::parse_epoch::CTXPACK_4305_CLAIM_BOUND),
    );
    extras.insert("flag_armed".into(), json!(true));
    extras.insert("error_id_cap".into(), json!(ERROR_ID_CAP));
    tool_refuse(
        "pack_context",
        ErrorId::CapabilityDenied.as_str(),
        crate::parse_epoch::CTXPACK_4305_TICKET,
        "raw of packable source above 8KiB is refused; call pack_context (CTXPACK-4305 use_pack_context_refuse)",
        json!({
            "action": "pack_context",
            "next_call": {
                "tool": "pack_context",
                "arguments": {
                    "path": path,
                    "mode": "comprehend",
                    "threshold": threshold,
                    "schema": schema
                }
            }
        }),
        extras,
    )
}

/// Combine 4301 §498 predicate with the 4305 arming flag. None when flag-off.
pub fn maybe_use_pack_context_refuse(
    path: &str,
    language: Option<&str>,
    byte_len: u64,
    explicit_verbatim: bool,
    pack_context_available: bool,
    threshold: f64,
    schema: &str,
) -> Option<Value> {
    if !crate::parse_epoch::use_pack_context_refuse_armed() {
        return None;
    }
    if !crate::parse_epoch::shadow_would_refuse_raw(
        language,
        byte_len,
        explicit_verbatim,
        pack_context_available,
    ) {
        return None;
    }
    Some(use_pack_context_refuse(path, threshold, schema))
}

/// KERNEL-4202: no BoundPath could be minted (empty epoch list or no selector).
pub fn bound_path_unresolved_refuse(reason: impl Into<String>) -> Value {
    let mut extras = Map::new();
    extras.insert("persisted".into(), json!(false));
    extras.insert("applied".into(), json!(0));
    extras.insert("write_pending".into(), json!(false));
    extras.insert("bound_path_private".into(), json!(true));
    extras.insert(
        "claim_bound_4202".into(),
        json!(crate::parse_epoch::KERNEL_4202_CLAIM_BOUND),
    );
    tool_refuse(
        "execute_ast_surgery",
        BOUND_PATH_UNRESOLVED,
        KERNEL_4202_TICKET,
        reason,
        json!({
            "action": "observe_file_then_retry_with_node_id",
            "next_call": {
                "tool": "query_ast_node",
                "note": "KERNEL-4202: BoundPath is minted only from epoch_paths() after pack/query. Missing epoch list or missing node_id/hash → refuse (not coerce)."
            }
        }),
        extras,
    )
}

/// LIVE-0011: surgery named target miss — recovery: locate via query_ast_node.
pub fn surgery_target_not_found_refuse(path: &str, target_name: &str) -> Value {
    let reason = format!("no AST subtree named `{target_name}` in {path}");
    let mut extras = Map::new();
    extras.insert("path".into(), json!(path));
    extras.insert("target_name".into(), json!(target_name));
    extras.insert("persisted".into(), json!(false));
    extras.insert("applied".into(), json!(0));
    extras.insert("write_pending".into(), json!(false));
    tool_refuse(
        "execute_ast_surgery",
        ClientRefuseCode::SurgeryTargetNotFound.as_str(),
        LIVE_0011_TICKET,
        reason,
        json!({
            "action": "locate_then_retry_surgery",
            "next_call": {
                "tool": "query_ast_node",
                "path": path,
                "name": "<existing_symbol>",
                "note": "named miss: call query_ast_node(path,name) to confirm the symbol, or land→roam(file) to discover names; then retry execute_ast_surgery with a real target_name"
            }
        }),
        extras,
    )
}

/// LIVE-0011: bpftime binary missing — recovery: supply an existing binary path.
pub fn probe_binary_not_found_refuse(binary: &str, sources: &[String]) -> Value {
    let reason = format!("binary not found: {binary}");
    let mut extras = Map::new();
    extras.insert("binary".into(), json!(binary));
    extras.insert("sources".into(), json!(sources));
    tool_refuse(
        "attach_bpftime_probes",
        ClientRefuseCode::ProbeBinaryNotFound.as_str(),
        LIVE_0011_TICKET,
        reason,
        json!({
            "action": "retry_with_existing_binary",
            "next_call": {
                "tool": "attach_bpftime_probes",
                "binary": LIVE_0007_BPFTIME_DEBUG_BINARY,
                "path": sources
                    .first()
                    .map(|s| s.as_str())
                    .unwrap_or(LIVE_0007_BPFTIME_ATTACH_SOURCE),
                "note": "LIVE-0011 refuse shape held; LIVE-0007 allowlisted debug binary is `.symbotree/fixtures/bpftime_attach_victim` (session allowlist .symbotree/** / artifacts/**). Prefer that ELF + `.symbotree/fixtures/raw_sql.c` over /usr/bin/true. Do not claim attach_ok without a readable allowlisted binary."
            }
        }),
        extras,
    )
}

/// LIVE-0013: bpftime attach with empty `path`/`sources` — recovery: pass a
/// source file (prefer LIVE-0007 fixture). Must be `Ok(ok=false)`, never
/// `Err(PlatformError)` (which becomes opaque MCP `-32000`).
pub fn probe_sources_absent_refuse(binary: &str) -> Value {
    let reason = "attach_bpftime_probes requires `path` or non-empty `sources`".to_string();
    let mut extras = Map::new();
    extras.insert("binary".into(), json!(binary));
    extras.insert("sources".into(), json!(Vec::<String>::new()));
    tool_refuse(
        "attach_bpftime_probes",
        ClientRefuseCode::ProbeSourcesAbsent.as_str(),
        LIVE_0013_TICKET,
        reason,
        json!({
            "action": "retry_with_path_or_sources",
            "next_call": {
                "tool": "attach_bpftime_probes",
                "binary": if binary.is_empty() {
                    LIVE_0007_BPFTIME_DEBUG_BINARY
                } else {
                    binary
                },
                "path": LIVE_0007_BPFTIME_ATTACH_SOURCE,
                "note": "LIVE-0013: supply path or non-empty sources before attach. Prefer LIVE-0007 allowlisted ELF `.symbotree/fixtures/bpftime_attach_victim` + `.symbotree/fixtures/raw_sql.c`. Empty sources must not return opaque -32000."
            }
        }),
        extras,
    )
}

/// LIVE-0011: USDT on non-JIT language — recovery: use java/javascript path.
pub fn usdt_language_unsupported_refuse(tool: &str, path: &str, language: &str) -> Value {
    let reason = format!("{tool} requires a JIT language (java/javascript); got {language}");
    let mut extras = Map::new();
    extras.insert("path".into(), json!(path));
    extras.insert("language".into(), json!(language));
    tool_refuse(
        tool,
        ClientRefuseCode::UsdtLanguageUnsupported.as_str(),
        LIVE_0011_TICKET,
        reason,
        json!({
            "action": "retry_with_jit_source",
            "next_call": {
                "tool": tool,
                "path": LIVE_0008_USDT_JIT_FIXTURE,
                "note": "USDT markers/probes require java or javascript; rust/c/cpp refuse is structured skip (LIVE-0011). Prefer allowlisted LIVE-0008 fixture `.symbotree/fixtures/gc_heavy_app.js` (samples/** is deny-for-write on session plane)."
            }
        }),
        extras,
    )
}

/// LIVE-0008: USDT JIT path missing under session allowlist / plane checkout —
/// recovery: stage existing fixture or retry with `.symbotree/fixtures/gc_heavy_app.js`.
///
/// Complexity: \(O(1)\) fixed-key JSON; never opaque `-32000`.
pub fn usdt_source_not_found_refuse(tool: &str, path: &str, detail: &str) -> Value {
    let reason = format!("{tool} JIT source not readable: {detail}");
    let mut extras = Map::new();
    extras.insert("path".into(), json!(path));
    extras.insert("allowlist".into(), json!([".symbotree/**", "artifacts/**"]));
    extras.insert(
        "hint".into(),
        json!("stage with workspace.fs.read then apply; samples/** always denied on session plane"),
    );
    tool_refuse(
        tool,
        ClientRefuseCode::UsdtSourceNotFound.as_str(),
        LIVE_0008_TICKET,
        reason,
        json!({
            "action": "retry_with_existing_jit_fixture",
            "next_call": {
                "tool": tool,
                "path": LIVE_0008_USDT_JIT_FIXTURE,
                "note": "LIVE-0008: use plane-checkout allowlisted JIT fixture `.symbotree/fixtures/gc_heavy_app.js`, or stage a java/javascript file under .symbotree/** / artifacts/** before inject/attach. Do not claim markers on missing paths."
            }
        }),
        extras,
    )
}

/// True when a `read_source_text` / PathResolver failure is a missing-path miss
/// (session cache miss or OS absent) rather than an unrelated I/O fault.
pub fn is_source_path_miss(err_msg: &str) -> bool {
    err_msg.contains("session cache miss")
        || err_msg.contains("No such file")
        || err_msg.contains("session read")
}

/// LIVE-0010: surgery codegen template miss — recovery: use a supported
/// `(language, replacement_kind)` pair (e.g. C `parameterized_query`) or a
/// rust kind that already has a template (`heal_off_by_one`).
///
/// Complexity: \(O(1)\) fixed-key JSON insert; no span rewrite / FS write.
pub fn language_unsupported_codegen_refuse(
    path: &str,
    language: &str,
    replacement_kind: &str,
    dry_run: bool,
) -> Value {
    let reason =
        format!("no local codegen template for language `{language}` / kind `{replacement_kind}`");
    let mut extras = Map::new();
    extras.insert("path".into(), json!(path));
    extras.insert("language".into(), json!(language));
    extras.insert("replacement_kind".into(), json!(replacement_kind));
    extras.insert("dry_run".into(), json!(dry_run));
    extras.insert("persisted".into(), json!(false));
    extras.insert("applied".into(), json!(0));
    extras.insert("write_pending".into(), json!(false));
    // Keep free-text `error` for log/grep parity with the pre-LIVE-0010 payload,
    // but agents must key off `refuse_code` (not parse this string).
    extras.insert("error".into(), json!(format!("codegen failed: {reason}")));
    tool_refuse(
        "execute_ast_surgery",
        ClientRefuseCode::LanguageUnsupportedCodegen.as_str(),
        LIVE_0010_TICKET,
        reason,
        json!({
            "action": "retry_with_supported_codegen",
            "next_call": {
                "tool": "execute_ast_surgery",
                "path": path,
                "target_name": "<existing_symbol>",
                "replacement_kind": "parameterized_query",
                "dry_run": true,
                "note": "LIVE-0010 honesty: (language, replacement_kind) pairs without a local template refuse with refuse_code=language_unsupported_codegen (applied=0, persisted=false). AGENT-3704 covers K_core×{c,cpp,java,js,python,rust} including rust×parameterized_query / secure_copy. Retry a supported pair (e.g. samples/intent/raw_sql.rs + RawSQLExecution + parameterized_query), or pick another supported kind. Do not parse free-text; key off refuse_code."
            }
        }),
        extras,
    )
}

/// Parse `SurgeryError::Codegen` Display text for
/// [`CodegenError::UnsupportedLanguage`] `(language, kind)`.
///
/// Expected forms (decoder `thiserror` + surgery wrapper):
/// - `codegen failed: no local codegen template for language \`rust\` / kind \`parameterized_query\``
/// - `no local codegen template for language \`rust\` / kind \`parameterized_query\``
///
/// Returns `None` for other codegen failures (unsupported kind, emitter bugs).
pub fn parse_unsupported_codegen_language_kind(err_msg: &str) -> Option<(String, String)> {
    const MARKER: &str = "no local codegen template for language `";
    let start = err_msg.find(MARKER)? + MARKER.len();
    let rest = &err_msg[start..];
    let lang_end = rest.find('`')?;
    let language = rest[..lang_end].to_string();
    let after_lang = &rest[lang_end + 1..];
    const KIND_MARKER: &str = " / kind `";
    let kind_start = after_lang.find(KIND_MARKER)? + KIND_MARKER.len();
    let kind_rest = &after_lang[kind_start..];
    let kind_end = kind_rest.find('`')?;
    let kind = kind_rest[..kind_end].to_string();
    if language.is_empty() || kind.is_empty() {
        return None;
    }
    Some((language, kind))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_required_fields(v: &Value, tool: &str, code: &str, ticket: &str) {
        assert_eq!(v["ok"], false, "A3: no silent success");
        assert_eq!(v["tool"], tool);
        assert_eq!(v["refuse_code"], code);
        assert!(v["reason"].as_str().map(|s| !s.is_empty()).unwrap_or(false));
        assert!(v.get("recovery_hint").is_some());
        assert!(
            v["recovery_hint"].get("next_call").is_some(),
            "recovery_hint.next_call required"
        );
        assert_eq!(v["ticket"], ticket);
        assert_eq!(v["claim_bound"], STRUCTURED_REFUSE_CLAIM_BOUND);
        assert_eq!(v["world_commit_written"], false);
        assert_eq!(v["mcp_tools_new"], 0);
        assert_eq!(v["complexity"]["refuse_construction"], "O(1)");
        assert_eq!(v["complexity"]["full_repo_pack"], "refused");
    }

    fn assert_pack_fields(v: &Value, code: &str, mode: &str) {
        let ticket = if code == "roam_focus_absent" {
            LIVE_0011_TICKET
        } else {
            STRUCTURED_REFUSE_TICKET
        };
        assert_required_fields(v, "pack_context", code, ticket);
        assert_eq!(v["mode"], mode);
    }

    #[test]
    fn land_budget_floor_emits_required_fields() {
        let v = land_budget_floor_refuse(2000, 3600, 2200, 1400);
        assert_pack_fields(&v, "land_budget_floor", "land");
        assert_eq!(v["advertised_land_floor_tokens"], 3600);
        assert_eq!(v["budget_tokens"], 2000);
        assert_eq!(v["recovery_hint"]["next_call"]["budget_tokens"], 3600);
    }

    #[test]
    fn roam_focus_not_file_emits_required_fields() {
        let v = roam_focus_not_file_refuse("crates/symbotree-daemon/src");
        assert_pack_fields(&v, "roam_focus_not_file", "roam");
        assert_eq!(v["focus_path"], "crates/symbotree-daemon/src");
        assert_eq!(
            v["recovery_hint"]["rejected_path"],
            "crates/symbotree-daemon/src"
        );
    }

    #[test]
    fn world_id_blank_emits_required_fields() {
        let v = world_id_blank_refuse("land");
        assert_pack_fields(&v, "world_id_blank", "land");
        assert_eq!(v["recovery_hint"]["action"], "retry_with_nonempty_world_id");
    }

    #[test]
    fn roam_focus_absent_emits_required_fields() {
        let v = roam_focus_absent_refuse();
        assert_pack_fields(&v, "roam_focus_absent", "roam");
        assert_eq!(v["recovery_hint"]["next_call"]["mode"], "roam");
        assert_eq!(v["ticket"], LIVE_0011_TICKET);
    }

    #[test]
    fn surgery_target_not_found_emits_required_fields() {
        let v =
            surgery_target_not_found_refuse("samples/heal-queue/known_bug.rs", "does_not_exist");
        assert_required_fields(
            &v,
            "execute_ast_surgery",
            "surgery_target_not_found",
            LIVE_0011_TICKET,
        );
        assert_eq!(v["target_name"], "does_not_exist");
        assert_eq!(v["persisted"], false);
        assert_eq!(v["applied"], 0);
        assert_eq!(v["recovery_hint"]["next_call"]["tool"], "query_ast_node");
    }

    #[test]
    fn probe_binary_not_found_emits_required_fields() {
        let sources = vec!["samples/heal-queue/known_bug.rs".to_string()];
        let v = probe_binary_not_found_refuse("/tmp/nonexistent-bin", &sources);
        assert_required_fields(
            &v,
            "attach_bpftime_probes",
            "probe_binary_not_found",
            LIVE_0011_TICKET,
        );
        assert_eq!(v["binary"], "/tmp/nonexistent-bin");
        assert_eq!(
            v["recovery_hint"]["next_call"]["tool"],
            "attach_bpftime_probes"
        );
        assert_eq!(
            v["recovery_hint"]["next_call"]["binary"],
            LIVE_0007_BPFTIME_DEBUG_BINARY
        );
        let note = v["recovery_hint"]["next_call"]["note"]
            .as_str()
            .unwrap_or("");
        assert!(
            note.contains("LIVE-0007") && note.contains("bpftime_attach_victim"),
            "recovery must point at LIVE-0007 allowlisted binary: {note}"
        );
    }

    #[test]
    fn probe_sources_absent_emits_required_fields() {
        let v = probe_sources_absent_refuse("/tmp/some-bin");
        assert_required_fields(
            &v,
            "attach_bpftime_probes",
            "probe_sources_absent",
            LIVE_0013_TICKET,
        );
        assert_eq!(v["binary"], "/tmp/some-bin");
        assert_eq!(
            v["recovery_hint"]["next_call"]["path"],
            LIVE_0007_BPFTIME_ATTACH_SOURCE
        );
        assert_eq!(v["recovery_hint"]["action"], "retry_with_path_or_sources");
    }

    #[test]
    fn usdt_language_unsupported_emits_required_fields() {
        let v = usdt_language_unsupported_refuse(
            "attach_usdt_probes",
            "samples/heal-queue/known_bug.rs",
            "rust",
        );
        assert_required_fields(
            &v,
            "attach_usdt_probes",
            "usdt_language_unsupported",
            LIVE_0011_TICKET,
        );
        assert_eq!(v["language"], "rust");
        let v2 = usdt_language_unsupported_refuse(
            "inject_usdt_markers",
            ".symbotree/fixtures/raw_sql.c",
            "cpp",
        );
        assert_required_fields(
            &v2,
            "inject_usdt_markers",
            "usdt_language_unsupported",
            LIVE_0011_TICKET,
        );
        assert_eq!(v2["language"], "cpp");
        assert_eq!(
            v2["recovery_hint"]["next_call"]["path"],
            LIVE_0008_USDT_JIT_FIXTURE
        );
    }

    #[test]
    fn usdt_source_not_found_emits_required_fields() {
        let v = usdt_source_not_found_refuse(
            "inject_usdt_markers",
            ".symbotree/fixtures/no_such_jit.js",
            "session cache miss",
        );
        assert_required_fields(
            &v,
            "inject_usdt_markers",
            "usdt_source_not_found",
            LIVE_0008_TICKET,
        );
        assert_eq!(
            v["recovery_hint"]["next_call"]["path"],
            LIVE_0008_USDT_JIT_FIXTURE
        );
        assert!(is_source_path_miss(
            "session read x: session cache miss: path=x"
        ));
        assert!(is_source_path_miss("reading source file x: No such file"));
        assert!(!is_source_path_miss("permission denied"));
    }

    #[test]
    fn language_unsupported_codegen_emits_required_fields() {
        let v = language_unsupported_codegen_refuse(
            "samples/heal-queue/known_bug.rs",
            "rust",
            "parameterized_query",
            true,
        );
        assert_required_fields(
            &v,
            "execute_ast_surgery",
            "language_unsupported_codegen",
            LIVE_0010_TICKET,
        );
        assert_eq!(v["language"], "rust");
        assert_eq!(v["replacement_kind"], "parameterized_query");
        assert_eq!(v["persisted"], false);
        assert_eq!(v["applied"], 0);
        assert_eq!(v["dry_run"], true);
        assert_eq!(v["write_pending"], false);
        assert!(
            v["recovery_hint"]["next_call"].is_object(),
            "recovery_hint.next_call required"
        );
        assert_eq!(
            v["recovery_hint"]["next_call"]["tool"],
            "execute_ast_surgery"
        );
        assert!(
            v["error"]
                .as_str()
                .unwrap_or("")
                .contains("no local codegen template"),
            "error string kept for log parity: {}",
            v["error"]
        );
    }

    #[test]
    fn parse_unsupported_codegen_language_kind_extracts_pair() {
        let wrapped =
            "codegen failed: no local codegen template for language `rust` / kind `parameterized_query`";
        assert_eq!(
            parse_unsupported_codegen_language_kind(wrapped),
            Some(("rust".into(), "parameterized_query".into()))
        );
        let bare = "no local codegen template for language `typescript` / kind `secure_copy`";
        assert_eq!(
            parse_unsupported_codegen_language_kind(bare),
            Some(("typescript".into(), "secure_copy".into()))
        );
        assert_eq!(
            parse_unsupported_codegen_language_kind(
                "codegen failed: unsupported replacement_kind `nope` for local codegen"
            ),
            None
        );
    }

    #[test]
    fn refuse_codes_are_stable_strings() {
        assert_eq!(
            PackRefuseCode::LandBudgetFloor.as_str(),
            "land_budget_floor"
        );
        assert_eq!(
            PackRefuseCode::RoamFocusNotFile.as_str(),
            "roam_focus_not_file"
        );
        assert_eq!(PackRefuseCode::WorldIdBlank.as_str(), "world_id_blank");
        assert_eq!(
            PackRefuseCode::RoamFocusAbsent.as_str(),
            "roam_focus_absent"
        );
        assert_eq!(
            ClientRefuseCode::SurgeryTargetNotFound.as_str(),
            "surgery_target_not_found"
        );
        assert_eq!(
            ClientRefuseCode::ProbeBinaryNotFound.as_str(),
            "probe_binary_not_found"
        );
        assert_eq!(
            ClientRefuseCode::ProbeSourcesAbsent.as_str(),
            "probe_sources_absent"
        );
        assert_eq!(
            ClientRefuseCode::UsdtLanguageUnsupported.as_str(),
            "usdt_language_unsupported"
        );
        assert_eq!(
            ClientRefuseCode::LanguageUnsupportedCodegen.as_str(),
            "language_unsupported_codegen"
        );
        assert_eq!(
            ClientRefuseCode::UsdtSourceNotFound.as_str(),
            "usdt_source_not_found"
        );
    }

    #[test]
    fn kernel_4204_enum_table_bijection_and_cap() {
        let table = error_id_table();
        assert_eq!(ERROR_ID_CAP, 20, "cap is frozen; growth is a new ticket");
        assert_eq!(ErrorId::ALL.len(), ERROR_ID_CAP);
        assert_eq!(table.len(), ERROR_ID_CAP);
        let v: Value = serde_json::from_str(ERROR_ID_TABLE_JSON).unwrap();
        assert_eq!(v["cap"], 20);
        assert_eq!(v["ids"].as_array().map(|a| a.len()), Some(20));

        let enum_ids: Vec<&str> = ErrorId::ALL.iter().map(|id| id.as_str()).collect();
        let table_ids: Vec<&str> = table.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(
            enum_ids, table_ids,
            "enum ALL order/names must match table ids[] (bijection)"
        );

        for (id, row) in ErrorId::ALL.iter().zip(table.iter()) {
            assert_eq!(
                id.recovery(),
                row.recovery,
                "recovery lockstep for {}",
                id.as_str()
            );
            assert!(!row.soak.is_empty(), "one soak name per id");
        }

        let mut seen = std::collections::HashSet::new();
        for row in table {
            assert!(
                seen.insert(row.id.as_str()),
                "duplicate table id {}",
                row.id
            );
            for alias in &row.aliases {
                assert!(
                    ErrorId::from_canonical(alias).is_none(),
                    "alias `{alias}` must not collide with a canonical id (would be a 21st)"
                );
                assert_eq!(
                    canonical_error_id(alias).map(|id| id.as_str()),
                    Some(row.id.as_str()),
                    "alias `{alias}` must map to {}",
                    row.id
                );
            }
        }
    }

    #[test]
    fn kernel_4204_twenty_soaks_each_have_next_call() {
        for id in ErrorId::ALL {
            let v = error_id_soak(id);
            assert_required_fields(&v, "error_id_table_20", id.as_str(), KERNEL_4204_TICKET);
            assert_eq!(v["canonical"], id.as_str());
            assert_eq!(v["recovery"], id.recovery());
            let nc = &v["recovery_hint"]["next_call"];
            assert!(nc.is_object(), "generated next_call for {}", id.as_str());
            let tool = nc["tool"].as_str().unwrap_or("");
            assert!(
                tool == "query_ast_node" || tool == "pack_context",
                "soak next_call must be observe, not apply: {tool}"
            );
            assert!(
                nc.get("path").is_none(),
                "KERNEL-4204: soak next_call must not put path on the apply wire: {nc}"
            );
            if tool == "query_ast_node" {
                assert!(nc["arguments"].get("path").is_none() || tool != "execute_ast_surgery");
            }
            assert_ne!(nc["tool"], "execute_ast_surgery");
        }
        assert_eq!(ErrorId::ALL.len(), 20);
    }

    #[test]
    fn kernel_4204_4202_and_live_wires_stay_stable_aliases() {
        assert_eq!(APPLY_PATH_FORBIDDEN, "apply_path_forbidden");
        assert_eq!(BOUND_PATH_UNRESOLVED, "bound_path_unresolved");
        assert_eq!(
            canonical_error_id(APPLY_PATH_FORBIDDEN),
            Some(ErrorId::CapabilityDenied)
        );
        assert_eq!(
            canonical_error_id(BOUND_PATH_UNRESOLVED),
            Some(ErrorId::EpochMismatch)
        );
        let hostile = apply_path_forbidden_refuse(&json!("/etc/passwd"));
        assert_eq!(hostile["refuse_code"], "apply_path_forbidden");
        assert_eq!(
            canonical_error_id(hostile["refuse_code"].as_str().unwrap()),
            Some(ErrorId::CapabilityDenied)
        );
        assert_eq!(
            hostile["recovery_hint"]["next_call"]["tool"],
            "query_ast_node"
        );
        assert!(hostile["recovery_hint"]["next_call"].get("path").is_none());

        let missing = bound_path_unresolved_refuse("no epoch list");
        assert_eq!(missing["refuse_code"], "bound_path_unresolved");
        assert_eq!(
            canonical_error_id(missing["refuse_code"].as_str().unwrap()),
            Some(ErrorId::EpochMismatch)
        );

        assert_eq!(
            ClientRefuseCode::LanguageUnsupportedCodegen.as_str(),
            "language_unsupported_codegen"
        );
        assert_eq!(
            canonical_error_id("language_unsupported_codegen"),
            Some(ErrorId::LanguageUnsupported)
        );
        assert_eq!(
            canonical_error_id("usdt_language_unsupported"),
            Some(ErrorId::LanguageUnsupported)
        );
        assert_eq!(
            canonical_error_id("surgery_target_not_found"),
            Some(ErrorId::NotFound)
        );
        assert_eq!(canonical_error_id("goal_blank"), None);
        assert_eq!(canonical_error_id("land_on_known_symbol"), None);
        assert_eq!(
            canonical_error_id(DIGEST_ID_MISSING),
            Some(ErrorId::SchemaMismatch)
        );
        assert_eq!(
            ErrorId::ALL.len(),
            20,
            "KERNEL-4205 must not grow the table"
        );
        let edge = public_bin_apply_refused();
        assert_eq!(edge["refuse_code"], "capability_denied");
        assert_eq!(edge["ticket"], KERNEL_4203_TICKET);
        assert_eq!(
            canonical_error_id(edge["refuse_code"].as_str().unwrap()),
            Some(ErrorId::CapabilityDenied)
        );
        assert_eq!(
            ErrorId::ALL.len(),
            20,
            "KERNEL-4203 must not grow the table"
        );
    }

    #[test]
    fn kernel_4203_public_bin_apply_reuses_capability_denied() {
        let v = public_bin_apply_refused();
        assert_eq!(v["ok"], false);
        assert_eq!(v["refuse_code"], "capability_denied");
        assert_eq!(v["ticket"], KERNEL_4203_TICKET);
        assert_eq!(v["public_bin_no_mutator"], true);
        assert_eq!(v["applied"], 0);
        assert_eq!(v["persisted"], false);
        assert_eq!(v["canonical"], "capability_denied");
        assert_eq!(
            canonical_error_id("capability_denied"),
            Some(ErrorId::CapabilityDenied)
        );
        assert_eq!(ErrorId::ALL.len(), 20);
        assert_ne!(v["refuse_code"], "apply_path_forbidden");
    }

    #[test]
    fn kernel_4205_strip_digest_id_is_schema_mismatch() {
        let mut reply = json!({
            "ok": true,
            "tool": "pack_context",
            "digest_id": "abc123",
            "get_session": { "epoch": "s|symbotree-stream-schema-v1|t=80" }
        });
        assert!(require_digest_id(&reply).is_ok());
        reply.as_object_mut().unwrap().remove("digest_id");
        let refuse = require_digest_id(&reply).expect_err("stripped digest must refuse");
        assert_eq!(refuse["ok"], false);
        assert_eq!(refuse["refuse_code"], "schema_mismatch");
        assert_eq!(refuse["ticket"], crate::parse_epoch::KERNEL_4205_TICKET);
        assert_eq!(refuse["canonical"], "schema_mismatch");
        assert_eq!(refuse["alias"], DIGEST_ID_MISSING);
        assert_eq!(refuse["recovery_hint"]["next_call"]["tool"], "pack_context");
        assert_eq!(refuse["recovery_hint"]["next_call"]["get_session"], true);
        assert_eq!(refuse["reason"], "duplicate session blob without digest_id");
    }

    #[test]
    fn kernel_4205_session_blob_without_id_is_schema_mismatch() {
        let blob = json!({
            "ok": true,
            "tool": "pack_context",
            "schema_prefix": "# prefix",
            "parse_epoch_ticket": "KERNEL-4201"
        });
        let refuse = require_digest_id(&blob).expect_err("session blob without id");
        assert_eq!(refuse["refuse_code"], "schema_mismatch");
        assert_eq!(refuse["reason"], "duplicate session blob without digest_id");
        assert_eq!(ErrorId::ALL.len(), 20);
    }

    #[test]
    fn ctxpack_4305_aliases_capability_denied_exact_pack_next_call() {
        let v = use_pack_context_refuse(
            "crates/symbotree-daemon/src/platform.rs",
            80.0,
            "symbotree-stream-schema-v1",
        );
        assert_eq!(v["ok"], false, "{v}");
        assert_eq!(v["refuse_code"], "capability_denied", "{v}");
        assert_eq!(v["ticket"], crate::parse_epoch::CTXPACK_4305_TICKET);
        assert_eq!(v["canonical"], "capability_denied");
        assert_eq!(v["use_pack_context_refuse"], true);
        assert_eq!(v["error_id_cap"], 20);
        assert_eq!(
            canonical_error_id(v["refuse_code"].as_str().unwrap()),
            Some(ErrorId::CapabilityDenied)
        );
        assert!(canonical_error_id("raw_too_large").is_none());
        assert!(canonical_error_id("raw_too_large_packable").is_none());
        assert_eq!(ErrorId::ALL.len(), 20);
        let nc = &v["recovery_hint"]["next_call"];
        assert_eq!(nc["tool"], "pack_context", "{nc}");
        assert_eq!(
            nc["arguments"]["path"],
            "crates/symbotree-daemon/src/platform.rs"
        );
        assert_eq!(nc["arguments"]["mode"], "comprehend");
        assert_eq!(nc["arguments"]["threshold"], 80.0);
        assert_eq!(nc["arguments"]["schema"], "symbotree-stream-schema-v1");
        assert!(nc.get("path").is_none(), "path lives in arguments: {nc}");
    }

    #[test]
    fn ctxpack_4305_flag_off_maybe_is_none_armed_fires() {
        assert!(
            maybe_use_pack_context_refuse(
                "large.py",
                Some("python"),
                crate::parse_epoch::RAW_REFUSE_BYTE_FLOOR + 1,
                false,
                true,
                80.0,
                "symbotree-stream-schema-v1",
            )
            .is_none(),
            "flag-off must not refuse"
        );
        let _armed = crate::parse_epoch::UsePackContextRefuseArmedGuard::enter(true);
        let fired = maybe_use_pack_context_refuse(
            "large.py",
            Some("python"),
            crate::parse_epoch::RAW_REFUSE_BYTE_FLOOR + 1,
            false,
            true,
            80.0,
            "symbotree-stream-schema-v1",
        )
        .expect("armed §498 must refuse");
        assert_eq!(fired["refuse_code"], "capability_denied");
        assert_eq!(
            fired["recovery_hint"]["next_call"]["arguments"]["path"],
            "large.py"
        );
        assert!(
            maybe_use_pack_context_refuse(
                "small.py",
                Some("python"),
                crate::parse_epoch::RAW_REFUSE_BYTE_FLOOR,
                false,
                true,
                80.0,
                "symbotree-stream-schema-v1",
            )
            .is_none(),
            "R1b carve-out must not refuse"
        );
        assert!(
            maybe_use_pack_context_refuse(
                "large.py",
                Some("python"),
                crate::parse_epoch::RAW_REFUSE_BYTE_FLOOR + 1,
                true,
                true,
                80.0,
                "symbotree-stream-schema-v1",
            )
            .is_none(),
            "explicit verbatim oath must not refuse"
        );
        assert_eq!(ErrorId::ALL.len(), 20);
    }
}
