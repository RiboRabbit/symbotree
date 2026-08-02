//! Least-privilege MCP tool allowlists for AUTONOMY-1502 remote sessions.
//!
//! Local UNIX-socket daemons (CLI-1102) expose the full tool catalog by default.
//! When the authenticated TCP remote gateway is enabled, autonomy sessions
//! default to a read-only analysis allowlist so Cursor cannot mutate source
//! or attach probes without an explicit broader grant.

use crate::mcp::mcp_tools;
use std::collections::BTreeSet;

/// Preset name accepted by `--allow-tools autonomy`.
pub const AUTONOMY_PRESET: &str = "autonomy";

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
];

/// Optional least-privilege filter applied to `tools/list` and tool dispatch.
#[derive(Debug, Clone, Default)]
pub struct ToolAllowlist {
    /// `None` means unrestricted (full CLI-1102 catalog).
    allowed: Option<BTreeSet<String>>,
}

impl ToolAllowlist {
    /// Unrestricted catalog (local UNIX socket default).
    pub fn all() -> Self {
        Self { allowed: None }
    }

    /// Autonomy read-only preset.
    pub fn autonomy() -> Self {
        Self::from_names(AUTONOMY_READONLY_TOOLS.iter().copied())
    }

    pub fn from_names<I, S>(names: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let set: BTreeSet<String> = names.into_iter().map(Into::into).collect();
        Self { allowed: Some(set) }
    }

    /// Parse CLI / env value: `all`, `autonomy`, or comma-separated tool names.
    pub fn parse(spec: &str) -> Result<Self, String> {
        let trimmed = spec.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case(ALL_PRESET) {
            return Ok(Self::all());
        }
        if trimmed.eq_ignore_ascii_case(AUTONOMY_PRESET) {
            return Ok(Self::autonomy());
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
        assert!(!list.allows("execute_ast_surgery"));
        assert!(!list.allows("attach_bpftime_probes"));
        let names = list.names().unwrap();
        assert!(names.contains(&"query_ast_node".into()));
        assert!(names.contains(&"list_heal_queue".into()));
        assert!(names.contains(&"run_closed_loop".into()));
        assert!(!names.iter().any(|n| n == "execute_ast_surgery"));
    }

    #[test]
    fn parse_csv_and_presets() {
        assert!(!ToolAllowlist::parse("all").unwrap().is_restricted());
        assert!(ToolAllowlist::parse("autonomy").unwrap().is_restricted());
        let custom = ToolAllowlist::parse("query_ast_node,run_sast_scan").unwrap();
        assert!(custom.allows("query_ast_node"));
        assert!(!custom.allows("list_probe_targets"));
        assert!(ToolAllowlist::parse("not_a_real_tool").is_err());
    }
}
