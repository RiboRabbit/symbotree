//! `symbotree-world-to-repo-after-merge` — WORLD-3604 World→Repo handoff (D4).
//!
//! After human (or fixture) merge to the tracking branch, validate closed-loop
//! W4 honesty (`main_untouched`, `false_promote_to_main=0`) and reuse
//! WORLD-3603 `sync_world_to_tip` so WorldCommit advances in ≤ 1 evolve.
//!
//! **Not** a new MCP tool / pack_context mode. Mutations stay on
//! surgery/closed-loop sandbox PRs; this bin only ratchets WorldCommit.
//!
//! ```text
//! cargo run -p symbotree-daemon --bin symbotree-world-to-repo-after-merge -- \
//!     --world-id agent-job-1 --promote-status .symbotree/promote-status.json
//! ```

use clap::Parser;
use std::path::PathBuf;
use symbotree_daemon::world::{
    complete_world_to_repo_after_merge, WorldToRepoAfterMergeOpts,
};

#[derive(Debug, Parser)]
#[command(
    name = "symbotree-world-to-repo-after-merge",
    about = "WORLD-3604 World→Repo post-merge tip sync handoff (no new MCP tool)",
    long_about = "Validate closed-loop sandbox honesty (W4), then call sync_world_to_tip \
so WorldCommit.git_sha==tip in ≤1 evolve. Never force-push main / L5 auto-merge."
)]
struct Cli {
    /// Stable world session id
    #[arg(long)]
    world_id: String,

    /// Repository root (git checkout)
    #[arg(long, default_value = ".")]
    root: PathBuf,

    /// Promote-status JSON from closed-loop (W4 honesty gate)
    #[arg(long)]
    promote_status: Option<PathBuf>,

    /// Optional SQLite AST cache path
    #[arg(long)]
    cache: Option<PathBuf>,

    /// Response / evolve budget tokens
    #[arg(long)]
    budget_tokens: Option<usize>,

    /// STREAM threshold percentile (default 90)
    #[arg(long)]
    threshold: Option<f64>,

    /// Optional evolve focus paths
    #[arg(long)]
    focus: Vec<String>,

    /// Minimal lease stub agent id (default agent-single)
    #[arg(long)]
    agent_id: Option<String>,

    /// Require promote-status W4 honesty (default true when --promote-status set)
    #[arg(long, default_value_t = true)]
    require_promote_honesty: bool,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let require = if cli.promote_status.is_some() {
        cli.require_promote_honesty
    } else {
        false
    };
    let result = complete_world_to_repo_after_merge(WorldToRepoAfterMergeOpts {
        world_id: cli.world_id,
        root: Some(cli.root),
        cache: cli.cache,
        budget_tokens: cli.budget_tokens,
        threshold: cli.threshold,
        focus: cli.focus,
        promote_status: cli.promote_status,
        agent_id: cli.agent_id,
        lease_scope: None,
        lease_target: None,
        require_promote_honesty: require,
    })
    .map_err(|e| anyhow::anyhow!("{e}"))?;
    println!("{}", serde_json::to_string_pretty(&result)?);
    let ok = result
        .pointer("/world_to_repo/ok")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if !ok {
        std::process::exit(2);
    }
    Ok(())
}
