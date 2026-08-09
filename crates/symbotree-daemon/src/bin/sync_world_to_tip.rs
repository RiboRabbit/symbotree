//! `symbotree-sync-world-to-tip` — WORLD-3603 Repo→World tip sync (D3).
//!
//! Library entrypoint for CI / agent hooks. **Not** a new MCP tool or
//! `pack_context` mode — loads WorldCommit, no-ops on tip match, else
//! evolves once and persists `WorldCommit{git_sha=tip, H(S)=…}`.
//!
//! ```text
//! cargo run -p symbotree-daemon --bin symbotree-sync-world-to-tip -- \
//!     --world-id agent-job-1
//! ```

use clap::Parser;
use std::path::PathBuf;
use symbotree_daemon::world::{sync_world_to_tip, SyncWorldToTipOpts};

#[derive(Debug, Parser)]
#[command(
    name = "symbotree-sync-world-to-tip",
    about = "WORLD-3603 Repo→World tip sync via evolve (no new MCP tool)",
    long_about = "On tip advance: load WorldCommit (or cold land if absent/corrupt); \
if git_sha==tip no-op; else evolve(since=H(S)) once and write WorldCommit at tip. \
W3: p95 lag ≤ 1 evolve; 3305 patch/B ≤ 0.05. Never full re-land as sync."
)]
struct Cli {
    /// Stable world session id (scopes `.symbotree/world/<id>/commit.json`)
    #[arg(long)]
    world_id: String,

    /// Repository root (git checkout)
    #[arg(long, default_value = ".")]
    root: PathBuf,

    /// Optional SQLite AST cache path (reuse across land→sync for Δ fuel)
    #[arg(long)]
    cache: Option<PathBuf>,

    /// Response / evolve budget tokens
    #[arg(long)]
    budget_tokens: Option<usize>,

    /// STREAM threshold percentile (default 90)
    #[arg(long)]
    threshold: Option<f64>,

    /// Optional evolve focus paths (default: WorldCommit horizon loci)
    #[arg(long)]
    focus: Vec<String>,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let result = sync_world_to_tip(SyncWorldToTipOpts {
        world_id: cli.world_id,
        root: Some(cli.root),
        cache: cli.cache,
        budget_tokens: cli.budget_tokens,
        threshold: cli.threshold,
        focus: cli.focus,
    })
    .map_err(|e| anyhow::anyhow!("{e}"))?;
    println!("{}", serde_json::to_string_pretty(&result)?);
    let ok = result
        .pointer("/world_sync/ok")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if !ok {
        std::process::exit(2);
    }
    Ok(())
}
