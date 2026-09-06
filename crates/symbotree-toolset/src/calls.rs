//! Existing-MCP next_calls shared by compile and advise.

use crate::ui::parse_brief;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

/// MCP-shaped call the agent should issue next (existing tools only).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    pub tool: String,
    pub arguments: Value,
}

const SOURCE_EXTS: &[&str] = &[
    ".tsx", ".ts", ".jsx", ".js", ".css", ".html", ".htm", ".vue", ".svelte", ".rs",
];

fn looks_like_source_path(token: &str) -> bool {
    let t = token.trim_matches(|c: char| c == '`' || c == '"' || c == '\'');
    SOURCE_EXTS.iter().any(|ext| t.ends_with(ext)) && !t.contains(' ')
}

pub fn source_paths_from_goal(goal: &str) -> Vec<String> {
    goal.split_whitespace()
        .map(|t| {
            t.trim_matches(|c: char| "`,\"'()[]".contains(c))
                .to_string()
        })
        .filter(|t| looks_like_source_path(t) && Path::new(t).extension().is_some())
        .collect()
}

/// Pack existing source, then optional dry-run apply. Never a new MCP tool.
pub fn mcp_next_calls(goal: &str) -> Vec<ToolCall> {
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
                "note": "toolset: pack existing source before compose/advise/apply"
            })
        } else {
            json!({
                "mode": "comprehend",
                "paths": paths,
                "note": "toolset: pack existing source before compose/advise/apply"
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
    next_calls
}
