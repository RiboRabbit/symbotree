//! `symbotree-task-orchestrator` — WORLD-3606 same-host coordinated task split.
//!
//! Library + thin CI/agent helper. **Not** a new MCP tool / pack_context mode.
//!
//! ```text
//! cargo run -p symbotree-daemon --bin symbotree-task-orchestrator -- \
//!   plan --k 2 --scores-json '[{"id":"symbotree-daemon","score":0.9},{"id":"symbotree-decoder","score":0.8}]'
//!
//! cargo run -p symbotree-daemon --bin symbotree-task-orchestrator -- \
//!   apply --world-id tenant:alpha:job --k 2 --fixture
//!
//! cargo run -p symbotree-daemon --bin symbotree-task-orchestrator -- \
//!   eval --k 4 --fixture --straggler agent-1
//! ```

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use symbotree_daemon::task_orchestrator::{
    apply_overlapping_plan_expect_refuse, apply_plan, evaluate_coordination,
    fixture_continent_scores, plan_disjoint_assignments, plan_overlapping_assignment,
    ContinentScore, ORCHESTRATOR_TICKET,
};

#[derive(Debug, Parser)]
#[command(
    name = "symbotree-task-orchestrator",
    about = "WORLD-3606 coordinated task-split planner + J/wall-clock eval (no new MCP tool)",
    long_about = "Assigns disjoint write leases from quest/σ/continent scores, \
applies them via WORLD-3605 acquire_lease, and evaluates W6 speedup + J gates \
under COGARCH-3525 playbooks. Overlapping assignment refuses at plan time."
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Debug, Subcommand)]
enum Cmd {
    /// Plan K disjoint continent leases from scores (no acquire).
    Plan {
        #[arg(long)]
        k: usize,
        #[arg(long, default_value = "agent")]
        agent_prefix: String,
        /// JSON array of ContinentScore objects.
        #[arg(long)]
        scores_json: Option<String>,
        /// Use built-in fixture continents (K∈{2,4}).
        #[arg(long, default_value_t = false)]
        fixture: bool,
        /// Emit an intentionally overlapping plan (must refuse).
        #[arg(long, default_value_t = false)]
        overlap: bool,
        #[arg(long, default_value = "symbotree-daemon")]
        overlap_continent: String,
    },
    /// Plan + acquire leases into WorldCommit (MatchTip required).
    Apply {
        #[arg(long)]
        world_id: String,
        #[arg(long)]
        k: usize,
        #[arg(long, default_value = "agent")]
        agent_prefix: String,
        #[arg(long)]
        scores_json: Option<String>,
        #[arg(long, default_value_t = false)]
        fixture: bool,
        #[arg(long)]
        caller_tenant_world: Option<String>,
        #[arg(long, default_value = ".")]
        root: PathBuf,
        /// Prove overlap refuse via forced same-continent acquires.
        #[arg(long, default_value_t = false)]
        expect_overlap_refuse: bool,
        #[arg(long, default_value = "symbotree-daemon")]
        overlap_continent: String,
    },
    /// Evaluate W6 wall-clock + J under fixture assumptions (LOAD=0).
    Eval {
        #[arg(long)]
        k: usize,
        #[arg(long, default_value = "agent")]
        agent_prefix: String,
        #[arg(long)]
        scores_json: Option<String>,
        #[arg(long, default_value_t = false)]
        fixture: bool,
        #[arg(long)]
        straggler: Option<String>,
        #[arg(long, default_value_t = 5.0)]
        straggler_extra_work: f64,
        #[arg(long)]
        world_id: Option<String>,
        #[arg(long)]
        prior_h_s: Option<String>,
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
}

fn load_scores(scores_json: Option<&str>, fixture: bool, k: usize) -> Vec<ContinentScore> {
    if fixture {
        return fixture_continent_scores(k);
    }
    let raw = scores_json.expect("--scores-json or --fixture required");
    serde_json::from_str(raw).expect("scores_json parse")
}

fn main() {
    let cli = Cli::parse();
    let out = match cli.cmd {
        Cmd::Plan {
            k,
            agent_prefix,
            scores_json,
            fixture,
            overlap,
            overlap_continent,
        } => {
            if overlap {
                plan_overlapping_assignment(&overlap_continent, &agent_prefix).honesty
            } else {
                let scores = load_scores(scores_json.as_deref(), fixture, k);
                plan_disjoint_assignments(&scores, k, &agent_prefix).honesty
            }
        }
        Cmd::Apply {
            world_id,
            k,
            agent_prefix,
            scores_json,
            fixture,
            caller_tenant_world,
            root,
            expect_overlap_refuse,
            overlap_continent,
        } => {
            if expect_overlap_refuse {
                apply_overlapping_plan_expect_refuse(
                    &root,
                    &world_id,
                    &overlap_continent,
                    &agent_prefix,
                    caller_tenant_world.as_deref(),
                )
                .honesty
            } else {
                let scores = load_scores(scores_json.as_deref(), fixture, k);
                let plan = plan_disjoint_assignments(&scores, k, &agent_prefix);
                apply_plan(
                    &root,
                    &world_id,
                    &plan,
                    caller_tenant_world.as_deref(),
                )
                .honesty
            }
        }
        Cmd::Eval {
            k,
            agent_prefix,
            scores_json,
            fixture,
            straggler,
            straggler_extra_work,
            world_id,
            prior_h_s,
            root,
        } => {
            let scores = load_scores(scores_json.as_deref(), fixture, k);
            let plan = plan_disjoint_assignments(&scores, k, &agent_prefix);
            evaluate_coordination(
                &plan,
                straggler.as_deref(),
                straggler_extra_work,
                prior_h_s.as_deref(),
                world_id.as_ref().map(|_| root.as_path()),
                world_id.as_deref(),
            )
            .honesty
        }
    };

    let mut payload = out;
    if let Some(obj) = payload.as_object_mut() {
        obj.entry("ticket")
            .or_insert_with(|| serde_json::json!(ORCHESTRATOR_TICKET));
    }
    println!("{}", serde_json::to_string_pretty(&payload).unwrap());
}
