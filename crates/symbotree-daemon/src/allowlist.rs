//! Least-privilege MCP tool allowlists for AUTONOMY-1502 remote sessions
//! and CLOUD-1604 hosted Cloud Run edge.
//!
//! Local UNIX-socket daemons (CLI-1102) expose the full tool catalog by default.
//! When the authenticated TCP remote gateway is enabled, autonomy sessions
//! default to a read-only analysis allowlist so Cursor cannot mutate source
//! or attach probes without an explicit broader grant.
//!
//! The hosted public Cloud Run edge uses the stricter `autonomy-edge` preset
//! (CLOUD-1601 ADR D6 / CLOUD-1604): mutators and closed-loop apply stay off
//! the public URL (JSON-RPC `-32003`).
//!
//! The discontinued `ci-ops` / local-act CI plane (cinf) is no longer a
//! preset — see `docs/project-files/10-ciops/DISCONTINUED.md`.

use crate::mcp::mcp_tools;
use std::collections::BTreeSet;

/// Preset name accepted by `--allow-tools autonomy`.
pub const AUTONOMY_PRESET: &str = "autonomy";

/// Hosted public Cloud Run edge preset (`--allow-tools autonomy-edge`).
///
/// Stricter than soak `autonomy`: allows query/SAST + read-only `list_*`
/// surfaces only. Denies mutators and closed-loop apply on the public edge.
pub const AUTONOMY_EDGE_PRESET: &str = "autonomy-edge";

/// Preset name that disables filtering (`--allow-tools all`).
pub const ALL_PRESET: &str = "all";

/// Read-only / analysis tools permitted for Cursor autonomy sessions.
///
/// Intentionally excludes mutating surfaces (`execute_ast_surgery`, probe
/// attach/detach, USDT inject) so a compromised remote token cannot rewrite
/// soak-host source without an operator expanding the allowlist.
pub const AUTONOMY_READONLY_TOOLS: &[&str] = &[
    "query_ast_node",
    "run_sast_scan",
    "list_probe_targets",
    "list_stale_objects",
    "list_telemetry_events",
    "drain_probe_telemetry",
    // AUTONOMY-1504: durable self-heal queue query + ingest (no source mutation).
    "list_heal_queue",
    "ingest_heal_queue",
    // AUTONOMY-1506: closed-loop promote (dry-run default; apply writes sandbox
    // PR artifacts only — never force-pushes main / mutates durable sources).
    "run_closed_loop",
    "list_promote_status",
    // CTXPACK-1801: read-only session context packing (comprehend/edit);
    // never mutates source. Deliberately absent from `AUTONOMY_EDGE_TOOLS`
    // below — the public Cloud Run edge allowlist is unchanged by this
    // ticket, per the CTXPACK-1800 scope sentinel.
    "pack_context",
];

/// Hosted Cloud Run edge tools (CLOUD-1601 ADR D6 / CLOUD-1604).
///
/// Allows Cursor inspection against the public HTTPS edge. Excludes queue
/// ingest and closed-loop apply/promote until explicitly approved off-edge.
pub const AUTONOMY_EDGE_TOOLS: &[&str] = &[
    "query_ast_node",
    "run_sast_scan",
    "list_probe_targets",
    "list_stale_objects",
    "list_telemetry_events",
    "drain_probe_telemetry",
    "list_heal_queue",
    "list_promote_status",
];

/// Tools that must never appear on the public hosted edge allowlist.
///
/// Used by unit tests and structural validation; the allowlist itself is
/// an allow-set (anything not listed is denied with `-32003`).
pub const EDGE_MUTATOR_DENYLIST: &[&str] = &[
    "execute_ast_surgery",
    "attach_bpftime_probes",
    "detach_bpftime_probes",
    "inject_usdt_markers",
    "attach_usdt_probes",
    "ingest_heal_queue",
    "run_closed_loop",
];

/// KERNEL-4203 rustc/`nm -C` tokens that must be absent from a `public-edge`
/// text (`T`/`t`) symbol table. Apply door only — USDT write / heal ingest
/// stay parked (parking-lot §E); do not gold-plate those into this list.
pub const KERNEL_4203_MUTATOR_NM_TOKENS: &[&str] = &[
    "execute_ast_surgery",
    "execute_greenfield_inject",
    "stamp_surgery_persist_honesty",
];

/// KERNEL-4203 ticket stamp (plane-track last). Not an ErrorId — edge deny
/// reuses `capability_denied` (cap stays 20).
pub const KERNEL_4203_TICKET: &str = "KERNEL-4203";

/// Optional least-privilege filter applied to `tools/list` and tool dispatch.
#[derive(Debug, Clone, Default)]
pub struct ToolAllowlist {
    /// `None` means unrestricted (full CLI-1102 catalog).
    allowed: Option<BTreeSet<String>>,
}

impl ToolAllowlist {
    /// Unrestricted catalog (local UNIX socket / private plane default).
    ///
    /// KERNEL-4203: on the `public-edge` artifact this is **not** unrestricted —
    /// `SYMBOTREE_ALLOW_TOOLS=all` collapses to `autonomy-edge` so env cannot
    /// re-enable apply. Physics is compile-out of `execute_ast_surgery`; this
    /// is defense-in-depth.
    pub fn all() -> Self {
        #[cfg(feature = "public-edge")]
        {
            return Self::autonomy_edge();
        }
        #[cfg(not(feature = "public-edge"))]
        {
            Self { allowed: None }
        }
    }

    /// Autonomy read-only preset (soak / private Actions remote).
    pub fn autonomy() -> Self {
        Self::from_names(AUTONOMY_READONLY_TOOLS.iter().copied())
    }

    /// Hosted public Cloud Run edge preset (CLOUD-1604).
    pub fn autonomy_edge() -> Self {
        Self::from_names(AUTONOMY_EDGE_TOOLS.iter().copied())
    }

    pub fn from_names<I, S>(names: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let set: BTreeSet<String> = names.into_iter().map(Into::into).collect();
        Self { allowed: Some(set) }
    }

    /// Parse CLI / env value: `all`, `autonomy`, `autonomy-edge`, or CSV names.
    ///
    /// The retired `ci-ops` preset is rejected explicitly.
    pub fn parse(spec: &str) -> Result<Self, String> {
        let trimmed = spec.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case(ALL_PRESET) {
            return Ok(Self::all());
        }
        if trimmed.eq_ignore_ascii_case(AUTONOMY_PRESET) {
            return Ok(Self::autonomy());
        }
        if trimmed.eq_ignore_ascii_case(AUTONOMY_EDGE_PRESET) {
            return Ok(Self::autonomy_edge());
        }
        if trimmed.eq_ignore_ascii_case("ci-ops") {
            return Err(
                "allow-tools preset 'ci-ops' is discontinued (cinf / local act CI retired; use tinf)"
                    .into(),
            );
        }
        let names: Vec<String> = trimmed
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        if names.is_empty() {
            return Err("allow-tools spec produced an empty allowlist".into());
        }
        let known: BTreeSet<String> = mcp_tools().into_iter().map(|t| t.name).collect();
        for name in &names {
            if !known.contains(name) {
                return Err(format!(
                    "unknown tool in allow-tools: {name} (known: {})",
                    known.iter().cloned().collect::<Vec<_>>().join(", ")
                ));
            }
            // KERNEL-4203: CSV cannot smuggle apply onto the public artifact.
            #[cfg(feature = "public-edge")]
            if EDGE_MUTATOR_DENYLIST.contains(&name.as_str()) {
                return Err(format!(
                    "public-edge cannot allow mutator {name} (KERNEL-4203 public_bin_no_mutator)"
                ));
            }
        }
        Ok(Self::from_names(names))
    }

    pub fn is_restricted(&self) -> bool {
        self.allowed.is_some()
    }

    pub fn allows(&self, tool: &str) -> bool {
        match &self.allowed {
            None => true,
            Some(set) => set.contains(tool),
        }
    }

    pub fn names(&self) -> Option<Vec<String>> {
        self.allowed
            .as_ref()
            .map(|set| set.iter().cloned().collect())
    }

    /// Filter the MCP catalog for `tools/list`.
    pub fn filter_tools(&self) -> Vec<crate::mcp::McpTool> {
        match &self.allowed {
            None => mcp_tools(),
            Some(set) => mcp_tools()
                .into_iter()
                .filter(|t| set.contains(&t.name))
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autonomy_preset_is_read_only() {
        let list = ToolAllowlist::autonomy();
        assert!(list.allows("query_ast_node"));
        assert!(list.allows("run_sast_scan"));
        assert!(list.allows("list_heal_queue"));
        assert!(list.allows("ingest_heal_queue"));
        assert!(list.allows("run_closed_loop"));
        assert!(list.allows("list_promote_status"));
        assert!(list.allows("pack_context"));
        assert!(!list.allows("execute_ast_surgery"));
        assert!(!list.allows("attach_bpftime_probes"));
        let names = list.names().unwrap();
        assert!(names.contains(&"query_ast_node".into()));
        assert!(names.contains(&"list_heal_queue".into()));
        assert!(names.contains(&"run_closed_loop".into()));
        assert!(names.contains(&"pack_context".into()));
        assert!(!names.iter().any(|n| n == "execute_ast_surgery"));
    }

    #[test]
    fn autonomy_edge_preset_denies_mutators_and_closed_loop() {
        let list = ToolAllowlist::autonomy_edge();
        assert!(list.allows("query_ast_node"));
        assert!(list.allows("run_sast_scan"));
        assert!(list.allows("list_heal_queue"));
        assert!(list.allows("list_promote_status"));
        assert!(list.allows("list_probe_targets"));
        assert!(list.allows("list_telemetry_events"));
        assert!(list.allows("drain_probe_telemetry"));
        for denied in EDGE_MUTATOR_DENYLIST {
            assert!(
                !list.allows(denied),
                "autonomy-edge must deny mutator/off-edge tool {denied}"
            );
        }
        let names = list.names().unwrap();
        assert!(names.contains(&"query_ast_node".into()));
        assert!(names.contains(&"run_sast_scan".into()));
        assert!(!names.iter().any(|n| n == "execute_ast_surgery"));
        assert!(!names.iter().any(|n| n == "run_closed_loop"));
        assert!(!names.iter().any(|n| n == "ingest_heal_queue"));
        assert!(!names.iter().any(|n| n == "attach_bpftime_probes"));
        assert!(!names.iter().any(|n| n == "inject_usdt_markers"));
    }

    /// CTXPACK-1801: the public Cloud Run `autonomy-edge` allowlist must stay
    /// byte-for-byte the pre-CTXPACK-1801 tool set — `pack_context` ships in
    /// the `autonomy` preset (soak) and local default only, never on the
    /// public edge, per the CTXPACK-1800 scope sentinel.
    #[test]
    fn ctxpack_1801_leaves_the_public_edge_tool_list_unchanged() {
        const PRE_CTXPACK_1801_EDGE_TOOLS: &[&str] = &[
            "query_ast_node",
            "run_sast_scan",
            "list_probe_targets",
            "list_stale_objects",
            "list_telemetry_events",
            "drain_probe_telemetry",
            "list_heal_queue",
            "list_promote_status",
        ];
        let mut expected: Vec<&str> = PRE_CTXPACK_1801_EDGE_TOOLS.to_vec();
        expected.sort_unstable();
        let mut actual: Vec<String> = ToolAllowlist::autonomy_edge().names().unwrap();
        actual.sort();
        assert_eq!(
            actual, expected,
            "public Cloud Run autonomy-edge tool list must be unchanged by CTXPACK-1801"
        );
        assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
    }

    #[test]
    fn parse_csv_and_presets() {
        #[cfg(not(feature = "public-edge"))]
        assert!(!ToolAllowlist::parse("all").unwrap().is_restricted());
        #[cfg(feature = "public-edge")]
        {
            let all = ToolAllowlist::parse("all").unwrap();
            assert!(all.is_restricted());
            assert!(!all.allows("execute_ast_surgery"));
        }
        assert!(ToolAllowlist::parse("autonomy").unwrap().is_restricted());
        assert!(ToolAllowlist::parse("autonomy-edge")
            .unwrap()
            .is_restricted());
        assert!(ToolAllowlist::parse("ci-ops")
            .unwrap_err()
            .contains("discontinued"));
        let edge = ToolAllowlist::parse("autonomy-edge").unwrap();
        assert!(edge.allows("query_ast_node"));
        assert!(!edge.allows("run_closed_loop"));
        let custom = ToolAllowlist::parse("query_ast_node,run_sast_scan").unwrap();
        assert!(custom.allows("query_ast_node"));
        assert!(!custom.allows("list_probe_targets"));
        assert!(ToolAllowlist::parse("not_a_real_tool").is_err());
    }

    /// KERNEL-4203: `AUTONOMY_EDGE_TOOLS` is byte-stable (len=8; no widen).
    #[test]
    fn kernel_4203_autonomy_edge_list_byte_stable() {
        const FROZEN: &[&str] = &[
            "query_ast_node",
            "run_sast_scan",
            "list_probe_targets",
            "list_stale_objects",
            "list_telemetry_events",
            "drain_probe_telemetry",
            "list_heal_queue",
            "list_promote_status",
        ];
        assert_eq!(AUTONOMY_EDGE_TOOLS, FROZEN);
        assert_eq!(AUTONOMY_EDGE_TOOLS.len(), 8);
        for denied in EDGE_MUTATOR_DENYLIST {
            assert!(!AUTONOMY_EDGE_TOOLS.contains(denied));
        }
        assert_eq!(
            KERNEL_4203_MUTATOR_NM_TOKENS,
            &[
                "execute_ast_surgery",
                "execute_greenfield_inject",
                "stamp_surgery_persist_honesty",
            ]
        );
    }

    /// KERNEL-4203: `SYMBOTREE_ALLOW_TOOLS=all` cannot enable apply on public-edge.
    #[cfg(feature = "public-edge")]
    #[test]
    fn kernel_4203_allow_all_cannot_enable_apply() {
        let all = ToolAllowlist::parse("all").unwrap();
        assert!(!all.allows("execute_ast_surgery"));
        assert!(!ToolAllowlist::all().allows("execute_ast_surgery"));
        assert!(ToolAllowlist::parse("execute_ast_surgery")
            .unwrap_err()
            .contains("public-edge"));
        for denied in EDGE_MUTATOR_DENYLIST {
            assert!(!all.allows(denied), "allow-all still denies {denied}");
        }
    }
    /// WORLD-3302/3303: land/roam/travel/probe ride `pack_context` on autonomy
    /// only; edge deny list stays byte-stable (`AUTONOMY_EDGE_TOOLS` unchanged).
    #[test]
    fn world_3302_keeps_pack_context_off_autonomy_edge() {
        assert!(ToolAllowlist::autonomy().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
        // Byte-stability of the public edge tool list (same freeze as CTXPACK-1801).
        let mut edge = ToolAllowlist::autonomy_edge().names().unwrap();
        edge.sort();
        let expected: Vec<String> = [
            "drain_probe_telemetry",
            "list_heal_queue",
            "list_probe_targets",
            "list_promote_status",
            "list_stale_objects",
            "list_telemetry_events",
            "query_ast_node",
            "run_sast_scan",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();
        assert_eq!(edge, expected);
    }

    #[test]
    fn world_3303_keeps_pack_context_off_autonomy_edge() {
        // Travel/probe are modes of pack_context — not new edge tools.
        assert!(ToolAllowlist::autonomy().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
        let mut edge = AUTONOMY_EDGE_TOOLS.to_vec();
        edge.sort();
        let mut expected = [
            "drain_probe_telemetry",
            "list_heal_queue",
            "list_probe_targets",
            "list_promote_status",
            "list_stale_objects",
            "list_telemetry_events",
            "query_ast_node",
            "run_sast_scan",
        ];
        expected.sort();
        assert_eq!(edge, expected);
    }

    #[test]
    fn world_3304_keeps_pack_context_off_autonomy_edge() {
        // Quest is a mode of pack_context — AUTONOMY_EDGE_TOOLS stays byte-stable.
        assert!(ToolAllowlist::autonomy().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
        let mut edge = AUTONOMY_EDGE_TOOLS.to_vec();
        edge.sort();
        let mut expected = [
            "drain_probe_telemetry",
            "list_heal_queue",
            "list_probe_targets",
            "list_promote_status",
            "list_stale_objects",
            "list_telemetry_events",
            "query_ast_node",
            "run_sast_scan",
        ];
        expected.sort();
        assert_eq!(edge, expected);
    }

    #[test]
    fn world_3305_keeps_pack_context_off_autonomy_edge() {
        // Evolve is a mode of pack_context — AUTONOMY_EDGE_TOOLS stays byte-stable.
        assert!(ToolAllowlist::autonomy().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
        let mut edge = AUTONOMY_EDGE_TOOLS.to_vec();
        edge.sort();
        let mut expected = [
            "drain_probe_telemetry",
            "list_heal_queue",
            "list_probe_targets",
            "list_promote_status",
            "list_stale_objects",
            "list_telemetry_events",
            "query_ast_node",
            "run_sast_scan",
        ];
        expected.sort();
        assert_eq!(edge, expected);
    }

    #[test]
    fn world_3306_keeps_pack_context_off_autonomy_edge() {
        // Clinic bridge orchestrates existing tools — no new edge powers;
        // AUTONOMY_EDGE_TOOLS stays byte-stable; pack_context stays off edge.
        assert!(ToolAllowlist::autonomy().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
        assert!(ToolAllowlist::autonomy().allows("list_heal_queue"));
        assert!(ToolAllowlist::autonomy().allows("ingest_heal_queue"));
        assert!(ToolAllowlist::autonomy().allows("run_closed_loop"));
        assert!(ToolAllowlist::autonomy().allows("list_promote_status"));
        // Public edge may list heal/promote, but never closed-loop apply or pack.
        assert!(!ToolAllowlist::autonomy_edge().allows("ingest_heal_queue"));
        assert!(!ToolAllowlist::autonomy_edge().allows("run_closed_loop"));
        let mut edge = AUTONOMY_EDGE_TOOLS.to_vec();
        edge.sort();
        let mut expected = [
            "drain_probe_telemetry",
            "list_heal_queue",
            "list_probe_targets",
            "list_promote_status",
            "list_stale_objects",
            "list_telemetry_events",
            "query_ast_node",
            "run_sast_scan",
        ];
        expected.sort();
        assert_eq!(edge, expected);
    }

    #[test]
    fn cloud_1607_keeps_pack_context_off_autonomy_edge() {
        // E4 FS identity stamps replies — AUTONOMY_EDGE_TOOLS stays byte-stable;
        // pack_context still autonomy-only (never on public edge).
        assert!(ToolAllowlist::autonomy().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
        let mut edge = AUTONOMY_EDGE_TOOLS.to_vec();
        edge.sort();
        let mut expected = [
            "drain_probe_telemetry",
            "list_heal_queue",
            "list_probe_targets",
            "list_promote_status",
            "list_stale_objects",
            "list_telemetry_events",
            "query_ast_node",
            "run_sast_scan",
        ];
        expected.sort();
        assert_eq!(edge, expected);
    }

    /// WORLD-3404: daemon weight load path must not widen edge or add MCP tools.
    #[test]
    fn world_3404_keeps_pack_context_off_autonomy_edge() {
        assert!(ToolAllowlist::autonomy().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
        let mut edge = AUTONOMY_EDGE_TOOLS.to_vec();
        edge.sort();
        let mut expected = [
            "drain_probe_telemetry",
            "list_heal_queue",
            "list_probe_targets",
            "list_promote_status",
            "list_stale_objects",
            "list_telemetry_events",
            "query_ast_node",
            "run_sast_scan",
        ];
        expected.sort();
        assert_eq!(edge, expected);
        assert_eq!(edge.len(), 8);
    }

    /// COGARCH-3513: sticky atlas is a land envelope — no new edge tool / no widen.
    #[test]
    fn cogarch_3513_keeps_pack_context_off_autonomy_edge() {
        assert!(ToolAllowlist::autonomy().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
        let mut edge = AUTONOMY_EDGE_TOOLS.to_vec();
        edge.sort();
        let mut expected = [
            "drain_probe_telemetry",
            "list_heal_queue",
            "list_probe_targets",
            "list_promote_status",
            "list_stale_objects",
            "list_telemetry_events",
            "query_ast_node",
            "run_sast_scan",
        ];
        expected.sort();
        assert_eq!(edge, expected);
        assert_eq!(edge.len(), 8);
    }

    /// COGARCH-3514: E∞ Cov soak is honesty-only — no new edge tool / no widen.
    #[test]
    fn cogarch_3514_keeps_pack_context_off_autonomy_edge() {
        assert!(ToolAllowlist::autonomy().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("e_infinity_cov"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"e_infinity_cov"));
        assert_eq!(AUTONOMY_EDGE_TOOLS.len(), 8);
    }

    #[test]
    fn cogarch_3515_keeps_pack_context_off_autonomy_edge() {
        // Plasticity is an honesty envelope on pack_context — not a new edge tool.
        assert!(ToolAllowlist::autonomy().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("online_plasticity"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"online_plasticity"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"plasticity"));
        assert_eq!(AUTONOMY_EDGE_TOOLS.len(), 8);
    }

    #[test]
    fn cogarch_3516_keeps_pack_context_off_autonomy_edge() {
        // Ontology tint is a plasticity envelope field add — not a new edge tool/mode.
        assert!(ToolAllowlist::autonomy().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("online_plasticity"));
        assert!(!ToolAllowlist::autonomy_edge().allows("plastic_overlay_tint"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"online_plasticity"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"plasticity"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"tint"));
        assert_eq!(AUTONOMY_EDGE_TOOLS.len(), 8);
    }

    #[test]
    fn cogarch_3517_keeps_pack_context_off_autonomy_edge() {
        // Durable plastic artifact is a plasticity envelope field add — not a new edge tool/mode.
        assert!(ToolAllowlist::autonomy().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("online_plasticity"));
        assert!(!ToolAllowlist::autonomy_edge().allows("durable_plastic"));
        assert!(!ToolAllowlist::autonomy_edge().allows("plastic_artifact"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"online_plasticity"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"plasticity"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"durable_plastic"));
        assert_eq!(AUTONOMY_EDGE_TOOLS.len(), 8);
    }

    #[test]
    fn cogarch_3518_keeps_pack_context_off_autonomy_edge() {
        // Multi-host plastic sync is a plasticity envelope field add — not a new edge tool/mode.
        assert!(ToolAllowlist::autonomy().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("online_plasticity"));
        assert!(!ToolAllowlist::autonomy_edge().allows("plastic_sync"));
        assert!(!ToolAllowlist::autonomy_edge().allows("multi_host_plastic_sync"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"online_plasticity"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"plasticity"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"plastic_sync"));
        assert_eq!(AUTONOMY_EDGE_TOOLS.len(), 8);
    }

    #[test]
    fn cogarch_3519_keeps_pack_context_off_autonomy_edge() {
        // Remote plane_split plastic RPC is a plasticity envelope field add — not a new edge tool/mode.
        assert!(ToolAllowlist::autonomy().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("online_plasticity"));
        assert!(!ToolAllowlist::autonomy_edge().allows("plastic_sync"));
        assert!(!ToolAllowlist::autonomy_edge().allows("plane_split_rpc"));
        assert!(!ToolAllowlist::autonomy_edge().allows("remote_plastic_rpc"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"online_plasticity"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"plasticity"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"plane_split_rpc"));
        assert_eq!(AUTONOMY_EDGE_TOOLS.len(), 8);
    }

    #[test]
    fn cogarch_3520_keeps_pack_context_off_autonomy_edge() {
        // Live session FS-RPC plastic stitch is a plasticity/sticky honesty field add —
        // not a new edge tool/mode.
        assert!(ToolAllowlist::autonomy().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("session_fs_rpc"));
        assert!(!ToolAllowlist::autonomy_edge().allows("e4_fs_stitch"));
        assert!(!ToolAllowlist::autonomy_edge().allows("live_plastic_stitch"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"session_fs_rpc"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"stitch_ticket"));
        assert_eq!(AUTONOMY_EDGE_TOOLS.len(), 8);
    }

    #[test]
    fn cogarch_3524_keeps_pack_context_off_autonomy_edge() {
        // Live MCP soak heal/optimize ships honesty fixes only — zero new tools/modes;
        // public edge allowlist stays byte-stable (mcp_tools_new=0).
        assert!(ToolAllowlist::autonomy().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("execute_ast_surgery"));
        assert!(!ToolAllowlist::autonomy_edge().allows("run_closed_loop"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"pack_context"));
        assert_eq!(AUTONOMY_EDGE_TOOLS.len(), 8);
        let expected = [
            "query_ast_node",
            "run_sast_scan",
            "list_probe_targets",
            "list_stale_objects",
            "list_telemetry_events",
            "drain_probe_telemetry",
            "list_heal_queue",
            "list_promote_status",
        ];
        assert_eq!(AUTONOMY_EDGE_TOOLS, expected);
    }

    #[test]
    fn cogarch_3525_keeps_pack_context_off_autonomy_edge() {
        // Agent tool-use standard ships honesty/docs/harness only — zero new tools/modes;
        // public edge allowlist stays byte-stable (mcp_tools_new=0).
        assert!(ToolAllowlist::autonomy().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("agent_tool_paths"));
        assert!(!ToolAllowlist::autonomy_edge().allows("execute_ast_surgery"));
        assert!(!ToolAllowlist::autonomy_edge().allows("run_closed_loop"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"pack_context"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"agent_tool_paths"));
        assert_eq!(AUTONOMY_EDGE_TOOLS.len(), 8);
        let expected = [
            "query_ast_node",
            "run_sast_scan",
            "list_probe_targets",
            "list_stale_objects",
            "list_telemetry_events",
            "drain_probe_telemetry",
            "list_heal_queue",
            "list_promote_status",
        ];
        assert_eq!(AUTONOMY_EDGE_TOOLS, expected);

        let query = crate::mcp::mcp_tools()
            .into_iter()
            .find(|t| t.name == "query_ast_node")
            .expect("query_ast_node");
        assert!(
            query.description.contains("COGARCH-3525")
                || query.description.contains("selector_absent"),
            "query_ast_node must document COGARCH-3525 locate path"
        );
    }

    /// LIVE-0004: structured refuse rides existing pack_context — no new tool,
    /// pack_context stays off autonomy-edge (A5/A6).
    #[test]
    fn live_0004_keeps_pack_context_off_autonomy_edge() {
        assert!(ToolAllowlist::autonomy().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"pack_context"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"structured_refuse"));
        assert_eq!(AUTONOMY_EDGE_TOOLS.len(), 8);
        let expected = [
            "query_ast_node",
            "run_sast_scan",
            "list_probe_targets",
            "list_stale_objects",
            "list_telemetry_events",
            "drain_probe_telemetry",
            "list_heal_queue",
            "list_promote_status",
        ];
        assert_eq!(AUTONOMY_EDGE_TOOLS, expected);

        let pack = crate::mcp::mcp_tools()
            .into_iter()
            .find(|t| t.name == "pack_context")
            .expect("pack_context");
        assert!(
            pack.description.contains("LIVE-0004")
                || pack.input_schema.to_string().contains("land_budget_floor")
                || pack.input_schema.to_string().contains("structured-refuse"),
            "pack_context schema must advertise LIVE-0004 structured refuse"
        );
    }

    /// LIVE-0005: empty-name / miss honesty rides existing query_ast_node —
    /// no new tool; pack_context stays off autonomy-edge (A6/A7).
    #[test]
    fn live_0005_keeps_pack_context_off_autonomy_edge() {
        assert!(ToolAllowlist::autonomy().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"pack_context"));
        assert_eq!(AUTONOMY_EDGE_TOOLS.len(), 8);
        assert!(AUTONOMY_EDGE_TOOLS.contains(&"query_ast_node"));

        let query = crate::mcp::mcp_tools()
            .into_iter()
            .find(|t| t.name == "query_ast_node")
            .expect("query_ast_node");
        let schema = query.input_schema.to_string();
        assert!(
            schema.contains("LIVE-0005")
                || schema.contains("query_name_blank")
                || schema.contains("not_found"),
            "query_ast_node schema must advertise LIVE-0005 empty-name / miss honesty: {schema}"
        );
        assert!(
            query.description.contains("selector_absent")
                || schema.contains("selector_absent")
                || query.description.contains("COGARCH-3525"),
            "must keep 3525 selector_absent docs"
        );
    }

    /// LIVE-0012: path-only named-decl re-rank rides existing query_ast_node —
    /// no new tool/mode; pack_context stays off autonomy-edge; mcp_tools_new=0.
    #[test]
    fn live_0012_keeps_pack_context_off_autonomy_edge() {
        assert!(ToolAllowlist::autonomy().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"pack_context"));
        assert_eq!(AUTONOMY_EDGE_TOOLS.len(), 8);
        assert!(AUTONOMY_EDGE_TOOLS.contains(&"query_ast_node"));

        let query = crate::mcp::mcp_tools()
            .into_iter()
            .find(|t| t.name == "query_ast_node")
            .expect("query_ast_node");
        assert!(
            query.description.contains("LIVE-0012")
                || query.description.contains("named_decl_priority")
                || query.description.contains("index_rank"),
            "query_ast_node must advertise LIVE-0012 path-only re-rank: {}",
            query.description
        );
        assert!(
            query.description.contains("selector_absent"),
            "LIVE-0012 must not drop selector_absent docs"
        );
    }

    /// LIVE-0011: residual -32000 → structured refuse rides existing tools —
    /// no new tool/mode; pack_context stays off autonomy-edge; mcp_tools_new=0.
    #[test]
    fn live_0011_keeps_pack_context_off_autonomy_edge() {
        assert!(ToolAllowlist::autonomy().allows("pack_context"));
        assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"pack_context"));
        assert_eq!(AUTONOMY_EDGE_TOOLS.len(), 8);

        let tools = crate::mcp::mcp_tools();
        assert_eq!(
            tools.iter().filter(|t| t.name == "pack_context").count(),
            1,
            "no new pack_context tool"
        );
        let pack = tools
            .iter()
            .find(|t| t.name == "pack_context")
            .expect("pack_context");
        let pack_schema = pack.input_schema.to_string();
        assert!(
            pack_schema.contains("roam_focus_absent") || pack_schema.contains("LIVE-0011"),
            "pack_context schema must advertise LIVE-0011 roam_focus_absent: {pack_schema}"
        );

        let surgery = tools
            .iter()
            .find(|t| t.name == "execute_ast_surgery")
            .expect("execute_ast_surgery");
        assert!(
            surgery
                .input_schema
                .to_string()
                .contains("surgery_target_not_found")
                || surgery.input_schema.to_string().contains("LIVE-0011"),
            "surgery schema must advertise LIVE-0011"
        );

        let bpftime = tools
            .iter()
            .find(|t| t.name == "attach_bpftime_probes")
            .expect("attach_bpftime_probes");
        assert!(
            bpftime
                .input_schema
                .to_string()
                .contains("probe_binary_not_found")
                || bpftime.input_schema.to_string().contains("LIVE-0011"),
            "bpftime schema must advertise LIVE-0011"
        );
        assert!(
            bpftime.description.contains("LIVE-0007")
                && bpftime.description.contains("bpftime_attach_victim")
                && (bpftime
                    .input_schema
                    .to_string()
                    .contains("bpftime_attach_victim")
                    || bpftime.description.contains("bpftime_attach_victim")),
            "bpftime schema must advertise LIVE-0007 allowlisted binary: {}",
            bpftime.description
        );

        let usdt = tools
            .iter()
            .find(|t| t.name == "attach_usdt_probes")
            .expect("attach_usdt_probes");
        assert!(
            usdt.description.contains("usdt_language_unsupported")
                || usdt.description.contains("LIVE-0011"),
            "usdt schema must advertise LIVE-0011"
        );
    }

    /// LIVE-0013: empty path/sources refuse is documented; no new tool / no edge widen.
    #[test]
    fn live_0013_keeps_pack_context_off_autonomy_edge() {
        assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
        assert_eq!(AUTONOMY_EDGE_TOOLS.len(), 8);
        let tools = crate::mcp::mcp_tools();
        assert_eq!(
            tools.iter().filter(|t| t.name == "pack_context").count(),
            1,
            "no new pack_context tool"
        );
        let bpftime = tools
            .iter()
            .find(|t| t.name == "attach_bpftime_probes")
            .expect("attach_bpftime_probes");
        assert!(
            bpftime.description.contains("LIVE-0013")
                && (bpftime.description.contains("probe_sources_absent")
                    || bpftime
                        .input_schema
                        .to_string()
                        .contains("probe_sources_absent")),
            "bpftime schema must advertise LIVE-0013 probe_sources_absent: {}",
            bpftime.description
        );
    }

    /// LIVE-0008: USDT schema documents allowlisted JIT fixture + miss refuse;
    /// no new tool / no pack_context mode; edge pack_context stays off.
    #[test]
    fn live_0008_usdt_schema_documents_allowlisted_jit_fixture() {
        assert!(!ToolAllowlist::autonomy_edge().allows("pack_context"));
        let tools = crate::mcp::mcp_tools();
        let inject = tools
            .iter()
            .find(|t| t.name == "inject_usdt_markers")
            .expect("inject_usdt_markers");
        assert!(
            inject.description.contains("LIVE-0008")
                && inject.description.contains("gc_heavy_app.js")
                && inject.description.contains("usdt_source_not_found"),
            "inject_usdt_markers must advertise LIVE-0008 fixture + miss refuse: {}",
            inject.description
        );
        let attach = tools
            .iter()
            .find(|t| t.name == "attach_usdt_probes")
            .expect("attach_usdt_probes");
        assert!(
            attach.description.contains("LIVE-0008")
                && attach.description.contains("gc_heavy_app.js"),
            "attach_usdt_probes must advertise LIVE-0008 fixture: {}",
            attach.description
        );
        assert_eq!(
            tools.iter().filter(|t| t.name == "pack_context").count(),
            1,
            "no new pack_context tool"
        );
    }

    /// LIVE-0007: bpftime schema documents allowlisted debug binary; edge deny held.
    #[test]
    fn live_0007_bpftime_schema_documents_allowlisted_debug_binary() {
        assert!(!ToolAllowlist::autonomy_edge().allows("attach_bpftime_probes"));
        let tools = crate::mcp::mcp_tools();
        let bpftime = tools
            .iter()
            .find(|t| t.name == "attach_bpftime_probes")
            .expect("attach_bpftime_probes");
        assert!(
            bpftime.description.contains("LIVE-0007")
                && bpftime.description.contains("bpftime_attach_victim"),
            "attach_bpftime_probes must advertise LIVE-0007 binary: {}",
            bpftime.description
        );
        let schema = bpftime.input_schema.to_string();
        assert!(
            schema.contains("bpftime_attach_victim") && schema.contains("probe_binary_not_found"),
            "binary field must cite LIVE-0007 fixture + LIVE-0011 refuse: {schema}"
        );
        assert_eq!(
            tools.iter().filter(|t| t.name == "pack_context").count(),
            1,
            "no new pack_context tool/mode"
        );
    }
}
