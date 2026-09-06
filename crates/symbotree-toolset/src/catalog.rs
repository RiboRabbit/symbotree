//! Extensible application catalog. New product asks register here.
//!
//! Applications are **not** MCP tools. Agents invoke them through this crate /
//! `symbotree-toolset` CLI. Each app compiles down to the frozen daemon catalog
//! (`pack_context`, `query_ast_node`, `execute_ast_surgery`). `mcp_tools_new=0`.

use serde::{Deserialize, Serialize};

/// Existing MCP primitives that power every application. Do not invent new ones.
pub const POWERED_BY_MCP: &[&str] = &["pack_context", "query_ast_node", "execute_ast_surgery"];

/// One agent-callable tool inside an application.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
}

/// One product application (UI, and later n others).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApplicationSpec {
    pub id: String,
    pub title: String,
    pub purpose: String,
    pub tools: Vec<ToolSpec>,
}

/// Register every application. Append-only as product asks arrive.
pub fn catalog() -> Vec<ApplicationSpec> {
    vec![
        ApplicationSpec {
            id: "ui".into(),
            title: "Atelier".into(),
            purpose: "Compose, tokenise, and critique ultra-realistic creative \
                 webpage design. Craft depth and control at the level of a \
                 first-tier studio — powered by Symbotree packed context and \
                 AST surgery, not a new MCP tool."
                .into(),
            tools: vec![
                ToolSpec {
                    name: "compose".into(),
                    description: "Compile a brief into a design IR plus a \
                         self-contained HTML/CSS page (theme × archetype)."
                        .into(),
                },
                ToolSpec {
                    name: "tokens".into(),
                    description: "Emit a named design-token system (color, type, \
                         space, elevation, motion)."
                        .into(),
                },
                ToolSpec {
                    name: "critique".into(),
                    description: "Score hierarchy, contrast, rhythm, whitespace, \
                         and originality, plus a mechanical craft gate."
                        .into(),
                },
                ToolSpec {
                    name: "recipe".into(),
                    description: "Compile a design recipe: spine, one Tier-1 wow, \
                         identity axes, and the ingredient atlas."
                        .into(),
                },
                ToolSpec {
                    name: "wow".into(),
                    description: "Select a CSS-safe Tier-1 technique for the brief.".into(),
                },
                ToolSpec {
                    name: "ledger".into(),
                    description: "Anti-convergence check against a previous build's axes.".into(),
                },
            ],
        },
        ApplicationSpec {
            id: "dev".into(),
            title: "Counsel".into(),
            purpose: "Rank the 1000-title techniques.json catalog against a \
                 repo-building situation so the agent picks the next move \
                 (pack / reuse / YAGNI / dry-run apply) instead of guessing. \
                 Powered by packed context and AST surgery, not a new MCP tool."
                .into(),
            tools: vec![
                ToolSpec {
                    name: "advise".into(),
                    description: "Classify the goal, rank techniques, and emit \
                         a decision play plus existing-MCP next_calls."
                        .into(),
                },
                ToolSpec {
                    name: "match".into(),
                    description: "Search techniques.json by title tokens and \
                         optional domain filter."
                        .into(),
                },
                ToolSpec {
                    name: "domains".into(),
                    description: "List catalog domains with counts and purpose.".into(),
                },
            ],
        },
    ]
}

pub fn application(id: &str) -> Option<ApplicationSpec> {
    catalog().into_iter().find(|a| a.id == id)
}

pub fn known_app_ids() -> Vec<String> {
    catalog().into_iter().map(|a| a.id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_starts_with_ui_and_is_extensible() {
        let apps = catalog();
        assert_eq!(apps[0].id, "ui");
        assert!(apps[0].tools.iter().any(|t| t.name == "compose"));
        assert!(apps[0].tools.iter().any(|t| t.name == "critique"));
        assert!(apps[0].tools.iter().any(|t| t.name == "tokens"));
        assert!(apps[0].tools.iter().any(|t| t.name == "recipe"));
        assert!(apps[0].tools.iter().any(|t| t.name == "wow"));
        assert_eq!(apps[1].id, "dev");
        assert!(apps[1].tools.iter().any(|t| t.name == "advise"));
        assert_eq!(POWERED_BY_MCP.len(), 3);
    }
}
