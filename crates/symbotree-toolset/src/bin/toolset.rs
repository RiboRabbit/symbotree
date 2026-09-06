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
    advise, catalog, compile_recipe, compile_toolset, compose, compose_from_goal, critique_html,
    domains_report, ingredient_atlas, match_report, parse_brief, select_wow, AdviseOpts, Archetype,
    Theme, TokenSystem, UiBrief, POWERED_BY_MCP, TOOLSET_TICKET,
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
    /// Invoke an application tool (ui compose / dev advise / …).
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
        #[arg(long)]
        domain: Option<String>,
        #[arg(long, default_value_t = 7)]
        limit: usize,
    },
    /// Rank techniques.json for a repo-building goal (app=dev, tool=advise).
    Advise {
        #[arg(long)]
        goal: String,
        #[arg(long)]
        domain: Option<String>,
        #[arg(long, default_value_t = 7)]
        limit: usize,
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
            domain,
            limit,
        } => {
            let payload = invoke_tool(
                &app,
                &tool,
                brief.as_deref(),
                theme.as_deref(),
                archetype.as_deref(),
                title.as_deref(),
                brand.as_deref(),
                html_in.as_deref(),
                out.as_deref(),
                domain.as_deref(),
                limit,
            )?;
            print_json(&json!({
                "ok": true,
                "app": app,
                "tool": tool,
                "mcp_tools_new": 0,
                "powered_by": POWERED_BY_MCP,
                "result": payload,
            }))?;
        }
        Cmd::Advise {
            goal,
            domain,
            limit,
        } => {
            let payload = advise(
                &goal,
                AdviseOpts {
                    limit,
                    domain: domain.as_deref(),
                },
            );
            print_json(&json!({
                "ok": true,
                "app": "dev",
                "tool": "advise",
                "mcp_tools_new": 0,
                "powered_by": POWERED_BY_MCP,
                "result": payload,
            }))?;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn invoke_tool(
    app: &str,
    tool: &str,
    brief: Option<&str>,
    theme: Option<&str>,
    archetype: Option<&str>,
    title: Option<&str>,
    brand: Option<&str>,
    html_in: Option<&std::path::Path>,
    out: Option<&std::path::Path>,
    domain: Option<&str>,
    limit: usize,
) -> Result<Value> {
    match (app, tool) {
        ("dev", "advise") => Ok(serde_json::to_value(advise(
            brief.unwrap_or(""),
            AdviseOpts { limit, domain },
        ))?),
        ("dev", "match") => Ok(match_report(brief.unwrap_or(""), domain, limit)),
        ("dev", "domains") => Ok(domains_report()),
        ("dev", other) => anyhow::bail!("unknown tool {other} for app dev"),
        ("ui", "compose") => {
            let mut parsed = parse_brief(brief.unwrap_or(""));
            apply_overrides(&mut parsed, theme, archetype, title, brand);
            let doc = compose(parsed);
            if let Some(path) = out {
                fs::write(path, &doc.html).with_context(|| format!("write {}", path.display()))?;
            }
            Ok(serde_json::to_value(&doc)?)
        }
        ("ui", "tokens") => {
            let t = theme.and_then(Theme::parse).unwrap_or(Theme::Nocturne);
            Ok(serde_json::to_value(TokenSystem::for_theme(t))?)
        }
        ("ui", "critique") => {
            let html = if let Some(path) = html_in {
                fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?
            } else if let Some(goal) = brief {
                compose_from_goal(goal).html
            } else {
                anyhow::bail!("critique needs --html-in or --brief");
            };
            Ok(serde_json::to_value(critique_html(&html))?)
        }
        ("ui", "recipe") => {
            let mut parsed = parse_brief(brief.unwrap_or(""));
            apply_overrides(&mut parsed, theme, archetype, title, brand);
            Ok(serde_json::to_value(compile_recipe(&parsed, None))?)
        }
        ("ui", "wow") => {
            let mut parsed = parse_brief(brief.unwrap_or(""));
            apply_overrides(&mut parsed, theme, archetype, title, brand);
            let wow = select_wow(&parsed, None);
            Ok(json!({
                "wow": wow,
                "family": wow.family(),
                "why": wow.why(&parsed.title),
                "atlas": ingredient_atlas(),
            }))
        }
        ("ui", "ledger") => {
            let mut parsed = parse_brief(brief.unwrap_or(""));
            apply_overrides(&mut parsed, theme, archetype, title, brand);
            Ok(serde_json::to_value(compile_recipe(&parsed, None))?)
        }
        ("ui", other) => anyhow::bail!("unknown tool {other} for app ui"),
        (other, _) => anyhow::bail!("unknown application {other}; known: ui, dev"),
    }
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
