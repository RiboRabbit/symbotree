//! Compile an application goal into existing MCP `next_calls`.
//!
//! Same shape as Fluency / `symbotree-mission-compiler`: local compile, then
//! call the frozen daemon catalog. Never registers a `mission` or `ui` MCP tool.

use crate::advise::{advise, AdviseOpts};
use crate::calls::mcp_next_calls;
use crate::catalog::{application, known_app_ids, POWERED_BY_MCP};
use crate::ui::{parse_brief, Theme};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub use crate::calls::ToolCall;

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

/// Compile `app` + free-text `goal` into MCP next_calls + a local invoke.
pub fn compile_toolset(app: &str, goal: &str) -> CompileReply {
    let spec = application(app);
    let known = spec.is_some();
    let application_id = if known {
        app.to_string()
    } else {
        "ui".to_string()
    };

    if application_id == "dev" {
        let advice = advise(goal, AdviseOpts::default());
        return CompileReply {
            ok: known,
            application: application_id,
            mcp_tools_new: 0,
            powered_by: POWERED_BY_MCP.iter().map(|s| (*s).to_string()).collect(),
            next_calls: advice.next_calls,
            local_invoke: json!({
                "bin": "symbotree-toolset",
                "app": "dev",
                "tool": "advise",
                "brief": goal,
            }),
            apply_path: json!({
                "after_advise": [
                    {"tool": "pack_context", "when": "source path in goal"},
                    {"tool": "query_ast_node", "when": "existing named symbol"},
                    {"tool": "execute_ast_surgery", "arguments": {"dry_run": true}}
                ],
                "mcp_tools_new": 0
            }),
            refuse_if: advice.refuse_if,
            stop_when: advice.stop_when,
        };
    }

    let brief = parse_brief(goal);
    let next_calls = mcp_next_calls(goal);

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
        stop_when: "local compose/critique done; MCP used only to pack or dry-run apply".into(),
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
        let r = compile_toolset("ui", "apply a glacier product page into src/Hero.tsx");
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

    #[test]
    fn compile_dev_advises_and_stays_mcp_frozen() {
        let r = compile_toolset(
            "dev",
            "fix sql injection in crates/symbotree-daemon/src/platform.rs",
        );
        assert_eq!(r.mcp_tools_new, 0);
        assert_eq!(r.application, "dev");
        assert_eq!(r.local_invoke["tool"], "advise");
        assert_eq!(r.next_calls[0].tool, "pack_context");
    }
}
