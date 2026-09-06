//! Symbotree-powered application toolset.
//!
//! The daemon MCP catalog stays frozen at 17 tools (`mcp_tools_new=0`). This
//! crate is the product surface for **n applications** that agents invoke
//! locally — the same pattern as `symbotree-mission-compiler`. Every app is
//! powered by `pack_context`, `query_ast_node`, and `execute_ast_surgery`.
//!
//! Applications: `ui` (Atelier) and `dev` (Counsel — rank techniques.json).

pub mod advise;
pub mod calls;
pub mod catalog;
pub mod compile;
pub mod craft;
pub mod techniques;
pub mod ui;

pub use advise::{advise, domains_report, match_report, AdviseOpts, AdviseReply, Intent, Play};
pub use catalog::{application, catalog, known_app_ids, ApplicationSpec, ToolSpec, POWERED_BY_MCP};
pub use compile::{compile_toolset, CompileReply, ToolCall};
pub use craft::{
    compile_recipe, ingredient_atlas, mechanical_gate, select_wow, DesignRecipe, IdentityAxes,
    IngredientRepo, WowId,
};
pub use techniques::{
    domain_counts, match_techniques, technique_catalog, RankedTechnique, Technique,
};
pub use ui::{
    compose, compose_from_goal, critique_html, parse_brief, Archetype, Critique, DesignDocument,
    Theme, TokenSystem, UiBrief,
};

/// Stable ticket for this surface. Not an MCP tool.
pub const TOOLSET_TICKET: &str = "TOOLSET-0100";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_json_is_agent_stable() {
        let apps = catalog();
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].id, "ui");
        assert_eq!(apps[1].id, "dev");
        assert_eq!(POWERED_BY_MCP.contains(&"pack_context"), true);
    }

    #[test]
    fn compose_from_goal_is_deterministic() {
        let a = compose_from_goal("nocturne landing called \"Still room\"");
        let b = compose_from_goal("nocturne landing called \"Still room\"");
        assert_eq!(a.content_hash, b.content_hash);
        assert!(a.html.contains("Still room"));
        assert!(a.html.contains("mcp_tools_new=0"));
    }
}
