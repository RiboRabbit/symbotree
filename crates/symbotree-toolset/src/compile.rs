//! Compile an application goal into existing MCP `next_calls`.
//!
//! Same shape as Fluency / `symbotree-mission-compiler`: local compile, then
//! call the frozen daemon catalog. Never registers a `mission` or `ui` MCP tool.

use crate::catalog::{application, known_app_ids, POWERED_BY_MCP};
use crate::ui::{parse_brief, Theme};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

/// MCP-shaped call the agent should issue next (existing tools only).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    pub tool: String,
    pub arguments: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompileReply {
    pub ok: bool,
    pub application: String,
    pub mcp_tools_new: u32,
    pub powered_by: Vec<String>,
    pub next_calls: Vec<ToolCall>,
    pub local_invoke: Value,
    pub apply_path: Value,
    pub refuse_if: Vec<String>,
    pub stop_when: String,
}

const SOURCE_EXTS: &[&str] = &[
    ".tsx", ".ts", ".jsx", ".js", ".css", ".html", ".htm", ".vue", ".svelte", ".rs",
];

fn looks_like_source_path(token: &str) -> bool {
    let t = token.trim_matches(|c: char| c == '`' || c == '"' || c == '\'');
    SOURCE_EXTS.iter().any(|ext| t.ends_with(ext)) && !t.contains(' ')
}

fn source_paths_from_goal(goal: &str) -> Vec<String> {
    goal.split_whitespace()
        .map(|t| t.trim_matches(|c: char| "`,\"'()[]".contains(c)).to_string())
        .filter(|t| looks_like_source_path(t) && Path::new(t).extension().is_some())
        .collect()
}

/// Compile `app` + free-text `goal` into MCP next_calls + a local invoke.
pub fn compile_toolset(app: &str, goal: &str) -> CompileReply {
    let spec = application(app);
    let known = spec.is_some();
    let application_id = if known {
        app.to_string()
    } else {
        "ui".to_string()
    };
    let brief = parse_brief(goal);
    let paths = source_paths_from_goal(goal);
    let apply = goal.to_ascii_lowercase().contains("apply")
        || goal.to_ascii_lowercase().contains("patch")
        || goal.to_ascii_lowercase().contains("into existing");

    let mut next_calls = Vec::new();
    if !paths.is_empty() {
        let args = if paths.len() == 1 {
            json!({
                "mode": "comprehend",
                "path": paths[0],
                "note": "toolset: pack existing UI before compose/apply"
            })
        } else {
            json!({
                "mode": "comprehend",
                "paths": paths,
                "note": "toolset: pack existing UI before compose/apply"
            })
        };
        next_calls.push(ToolCall {
            tool: "pack_context".into(),
            arguments: args,
        });
    }
    if apply && !paths.is_empty() {
        next_calls.push(ToolCall {
            tool: "query_ast_node".into(),
            arguments: json!({
                "path": paths[0],
                "name": brief.brand.replace(' ', ""),
            }),
        });
        next_calls.push(ToolCall {
            tool: "execute_ast_surgery".into(),
            arguments: json!({
                "path": paths[0],
                "dry_run": true,
                "note": "toolset apply: dry_run first; never invent a new MCP tool"
            }),
        });
    }

    CompileReply {
        ok: known || app.is_empty() || app == "ui",
        application: application_id.clone(),
        mcp_tools_new: 0,
        powered_by: POWERED_BY_MCP.iter().map(|s| (*s).to_string()).collect(),
        next_calls,
        local_invoke: json!({
            "bin": "symbotree-toolset",
            "app": application_id,
            "tool": "compose",
            "brief": goal,
            "theme": brief.theme.as_str(),
            "archetype": brief.archetype.as_str(),
        }),
        apply_path: json!({
            "after_compose": [
                {"tool": "query_ast_node", "when": "existing named component"},
                {"tool": "execute_ast_surgery", "arguments": {"dry_run": true}}
            ],
            "mcp_tools_new": 0
        }),
        refuse_if: vec![
            "register a new MCP tool".into(),
            "widen autonomy-edge".into(),
            "execute_ast_surgery apply before dry_run".into(),
            format!("unknown application (known: {})", known_app_ids().join(",")),
        ],
        stop_when: "local compose/critique done; MCP used only to pack or dry-run apply"
            .into(),
    }
}

pub fn theme_from_goal(goal: &str) -> Theme {
    parse_brief(goal).theme
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compile_never_adds_mcp_tools() {
        let r = compile_toolset("ui", "compose a nocturne landing page");
        assert_eq!(r.mcp_tools_new, 0);
        assert_eq!(r.powered_by, POWERED_BY_MCP);
        assert!(r.next_calls.is_empty());
        assert_eq!(r.local_invoke["tool"], "compose");
    }

    #[test]
    fn compile_packs_existing_source_then_dry_runs_apply() {
        let r = compile_toolset(
            "ui",
            "apply a glacier product page into src/Hero.tsx",
        );
        assert_eq!(r.next_calls.len(), 3);
        assert_eq!(r.next_calls[0].tool, "pack_context");
        assert_eq!(r.next_calls[0].arguments["mode"], "comprehend");
        assert_eq!(r.next_calls[1].tool, "query_ast_node");
        assert_eq!(r.next_calls[2].tool, "execute_ast_surgery");
        assert_eq!(r.next_calls[2].arguments["dry_run"], true);
        assert!(r
            .next_calls
            .iter()
            .all(|c| POWERED_BY_MCP.contains(&c.tool.as_str())));
    }
}
