//! Agent CLI for the Symbotree application toolset.
//!
//! Not an MCP tool (`mcp_tools_new=0`). Compile locally, then call existing
//! MCP primitives on the workspace socket when apply/pack is required.

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use symbotree_toolset::{
    catalog, compile_recipe, compile_toolset, compose, compose_from_goal, critique_html,
    ingredient_atlas, parse_brief, select_wow, Archetype, Theme, TokenSystem, UiBrief,
    POWERED_BY_MCP, TOOLSET_TICKET,
};

#[derive(Parser)]
#[command(
    name = "symbotree-toolset",
    about = "Symbotree-powered application toolset — n apps, UI atelier first. mcp_tools_new=0."
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// List registered applications and their tools.
    List,
    /// Compile an app goal into existing-MCP next_calls + local invoke.
    Compile {
        #[arg(long, default_value = "ui")]
        app: String,
        #[arg(long)]
        goal: String,
    },
    /// Invoke an application tool (compose / tokens / critique).
    Invoke {
        #[arg(long, default_value = "ui")]
        app: String,
        #[arg(long)]
        tool: String,
        #[arg(long)]
        brief: Option<String>,
        #[arg(long)]
        theme: Option<String>,
        #[arg(long)]
        archetype: Option<String>,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        brand: Option<String>,
        #[arg(long)]
        html_in: Option<PathBuf>,
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::List => {
            print_json(&json!({
                "ok": true,
                "ticket": TOOLSET_TICKET,
                "mcp_tools_new": 0,
                "powered_by": POWERED_BY_MCP,
                "applications": catalog(),
            }))?;
        }
        Cmd::Compile { app, goal } => {
            let reply = compile_toolset(&app, &goal);
            print_json(&serde_json::to_value(reply)?)?;
        }
        Cmd::Invoke {
            app,
            tool,
            brief,
            theme,
            archetype,
            title,
            brand,
            html_in,
            out,
        } => {
            if app != "ui" {
                anyhow::bail!("unknown application {app}; known: ui");
            }
            let payload = match tool.as_str() {
                "compose" => {
                    let mut parsed = parse_brief(brief.as_deref().unwrap_or(""));
                    apply_overrides(&mut parsed, theme.as_deref(), archetype.as_deref(), title.as_deref(), brand.as_deref());
                    let doc = compose(parsed);
                    if let Some(path) = out.as_ref() {
                        fs::write(path, &doc.html)
                            .with_context(|| format!("write {}", path.display()))?;
                    }
                    serde_json::to_value(&doc)?
                }
                "tokens" => {
                    let t = theme
                        .as_deref()
                        .and_then(Theme::parse)
                        .unwrap_or(Theme::Nocturne);
                    serde_json::to_value(TokenSystem::for_theme(t))?
                }
                "critique" => {
                    let html = if let Some(path) = html_in.as_ref() {
                        fs::read_to_string(path)
                            .with_context(|| format!("read {}", path.display()))?
                    } else if let Some(goal) = brief.as_deref() {
                        compose_from_goal(goal).html
                    } else {
                        anyhow::bail!("critique needs --html-in or --brief");
                    };
                    serde_json::to_value(critique_html(&html))?
                }
                "recipe" => {
                    let mut parsed = parse_brief(brief.as_deref().unwrap_or(""));
                    apply_overrides(&mut parsed, theme.as_deref(), archetype.as_deref(), title.as_deref(), brand.as_deref());
                    serde_json::to_value(compile_recipe(&parsed, None))?
                }
                "wow" => {
                    let mut parsed = parse_brief(brief.as_deref().unwrap_or(""));
                    apply_overrides(&mut parsed, theme.as_deref(), archetype.as_deref(), title.as_deref(), brand.as_deref());
                    let wow = select_wow(&parsed, None);
                    json!({
                        "wow": wow,
                        "family": wow.family(),
                        "why": wow.why(&parsed.title),
                        "atlas": ingredient_atlas(),
                    })
                }
                "ledger" => {
                    let mut parsed = parse_brief(brief.as_deref().unwrap_or(""));
                    apply_overrides(&mut parsed, theme.as_deref(), archetype.as_deref(), title.as_deref(), brand.as_deref());
                    serde_json::to_value(compile_recipe(&parsed, None))?
                }
                other => anyhow::bail!("unknown tool {other} for app ui"),
            };
            print_json(&json!({
                "ok": true,
                "app": app,
                "tool": tool,
                "mcp_tools_new": 0,
                "powered_by": POWERED_BY_MCP,
                "result": payload,
            }))?;
        }
    }
    Ok(())
}

fn apply_overrides(
    brief: &mut UiBrief,
    theme: Option<&str>,
    archetype: Option<&str>,
    title: Option<&str>,
    brand: Option<&str>,
) {
    if let Some(t) = theme.and_then(Theme::parse) {
        brief.theme = t;
    }
    if let Some(a) = archetype.and_then(Archetype::parse) {
        brief.archetype = a;
    }
    if let Some(t) = title {
        if !t.is_empty() {
            brief.title = t.to_string();
        }
    }
    if let Some(b) = brand {
        if !b.is_empty() {
            brief.brand = b.to_string();
        }
    }
}

fn print_json(v: &Value) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(v)?);
    Ok(())
}
