//! LIVE-0004: structured refuse channel for known `pack_context` hard refuses.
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
//! pack as a refuse proof.
//!
//! Non-goals: new MCP tool, new `pack_context` mode, multi-host unlock,
//! maturity mutation, L5 / promote_ready.

use serde_json::{json, Map, Value};

/// Ticket id stamped on every LIVE-0004 refuse envelope.
pub const STRUCTURED_REFUSE_TICKET: &str = "LIVE-0004";

/// Normative claim bound: refuse is recovery guidance, not success.
pub const STRUCTURED_REFUSE_CLAIM_BOUND: &str =
    "structured_refuse_ok_false_not_success_no_worldcommit_claim";

/// Stable refuse codes proven in Phase 0 live baseline (do not invent extras).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackRefuseCode {
    /// `land` with `budget_tokens < SCHEMA_HEADROOM + MIN_LAND_BODY` (3600).
    LandBudgetFloor,
    /// `roam` focus/path is a directory instead of a source file.
    RoamFocusNotFile,
    /// `world_id` provided but blank / whitespace-only.
    WorldIdBlank,
}

impl PackRefuseCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LandBudgetFloor => "land_budget_floor",
            Self::RoamFocusNotFile => "roam_focus_not_file",
            Self::WorldIdBlank => "world_id_blank",
        }
    }
}

/// Build a minimal honest refuse envelope (\(O(1)\) map insert).
///
/// Required fields: `ok=false`, `refuse_code`, `reason`, `recovery_hint`,
/// `ticket`, `claim_bound`, `tool=pack_context`, `mode`, plus honesty stamps
/// that prevent silent WorldCommit / evolve success claims.
pub fn pack_refuse(
    code: PackRefuseCode,
    mode: &str,
    reason: impl Into<String>,
    recovery_hint: Value,
    extras: Map<String, Value>,
) -> Value {
    let mut obj = Map::new();
    obj.insert("ok".into(), json!(false));
    obj.insert("tool".into(), json!("pack_context"));
    obj.insert("mode".into(), json!(mode));
    obj.insert("refuse_code".into(), json!(code.as_str()));
    obj.insert("reason".into(), json!(reason.into()));
    obj.insert("recovery_hint".into(), recovery_hint);
    obj.insert("ticket".into(), json!(STRUCTURED_REFUSE_TICKET));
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

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_required_fields(v: &Value, code: &str, mode: &str) {
        assert_eq!(v["ok"], false, "A3: no silent success");
        assert_eq!(v["tool"], "pack_context");
        assert_eq!(v["mode"], mode);
        assert_eq!(v["refuse_code"], code);
        assert!(v["reason"].as_str().map(|s| !s.is_empty()).unwrap_or(false));
        assert!(v.get("recovery_hint").is_some());
        assert!(
            v["recovery_hint"].get("next_call").is_some()
                || v["recovery_hint"].get("action").is_some()
        );
        assert_eq!(v["ticket"], STRUCTURED_REFUSE_TICKET);
        assert_eq!(v["claim_bound"], STRUCTURED_REFUSE_CLAIM_BOUND);
        assert_eq!(v["world_commit_written"], false);
        assert_eq!(v["mcp_tools_new"], 0);
        assert_eq!(v["complexity"]["refuse_construction"], "O(1)");
        assert_eq!(v["complexity"]["full_repo_pack"], "refused");
    }

    #[test]
    fn land_budget_floor_emits_required_fields() {
        let v = land_budget_floor_refuse(2000, 3600, 2200, 1400);
        assert_required_fields(&v, "land_budget_floor", "land");
        assert_eq!(v["advertised_land_floor_tokens"], 3600);
        assert_eq!(v["budget_tokens"], 2000);
        assert_eq!(v["recovery_hint"]["next_call"]["budget_tokens"], 3600);
    }

    #[test]
    fn roam_focus_not_file_emits_required_fields() {
        let v = roam_focus_not_file_refuse("crates/symbotree-daemon/src");
        assert_required_fields(&v, "roam_focus_not_file", "roam");
        assert_eq!(v["focus_path"], "crates/symbotree-daemon/src");
        assert_eq!(
            v["recovery_hint"]["rejected_path"],
            "crates/symbotree-daemon/src"
        );
    }

    #[test]
    fn world_id_blank_emits_required_fields() {
        let v = world_id_blank_refuse("land");
        assert_required_fields(&v, "world_id_blank", "land");
        assert_eq!(v["recovery_hint"]["action"], "retry_with_nonempty_world_id");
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
    }
}
