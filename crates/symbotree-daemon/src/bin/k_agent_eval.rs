//! `symbotree-k-agent-eval` — WORLD-4007 PEG vs chat vs solo harness.
//!
//! Library + thin CI helper. **Not** a new MCP tool / pack_context mode.
//!
//! ```text
//! cargo run -p symbotree-daemon --bin symbotree-k-agent-eval -- suite
//! cargo run -p symbotree-daemon --bin symbotree-k-agent-eval -- \
//!   arm --arm peg --k 8 --eval-kind estimator
//! ```

use clap::{Parser, ValueEnum};
use serde_json::json;
use std::io::{self, Write};
use symbotree_daemon::k_agent_eval::{
    evaluate, load0_suite, EvalArm, EvalKind, EvalRequest, EVAL_TICKET,
};
use symbotree_daemon::peg::PEG_SURPRISE_P;

#[derive(Debug, Parser)]
#[command(
    name = "symbotree-k-agent-eval",
    about = "WORLD-4007 PEG vs chat vs solo eval (no new MCP tool, no live swarm from estimator)"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Debug, clap::Subcommand)]
enum Cmd {
    /// LOAD=0 closed-form suite (fixture K=4, estimator K=8, chat, solo, p→1).
    Suite,
    /// One arm. Estimator/fixture cannot set live_K_agent_cursor_swarm.
    Arm {
        #[arg(long, value_enum)]
        arm: ArmArg,
        #[arg(long, default_value_t = 4)]
        k: usize,
        #[arg(long, default_value_t = PEG_SURPRISE_P)]
        p: f64,
        #[arg(long, value_enum, default_value_t = KindArg::Estimator)]
        eval_kind: KindArg,
        /// Compile 3606/4005 tapes (O(K·|P|)). K=8 is compiler_k8_not_3606_w6.
        #[arg(long, default_value_t = false)]
        compile_tapes: bool,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum ArmArg {
    Peg,
    Chat,
    Solo,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum KindArg {
    Fixture,
    Estimator,
    LiveSwarm,
}

fn main() {
    let cli = Cli::parse();
    let out = match cli.cmd {
        Cmd::Suite => json!({
            "ticket": EVAL_TICKET,
            "live_K_agent_cursor_swarm": false,
            "mcp_tools_new": 0,
            "chat_used": false,
            "arms": load0_suite().iter().map(|r| r.to_json()).collect::<Vec<_>>(),
        }),
        Cmd::Arm {
            arm,
            k,
            p,
            eval_kind,
            compile_tapes,
        } => {
            let kind = match eval_kind {
                KindArg::Fixture => EvalKind::Fixture,
                KindArg::Estimator => EvalKind::Estimator,
                KindArg::LiveSwarm => EvalKind::LiveSwarm,
            };
            let a = match arm {
                ArmArg::Peg => EvalArm::Peg,
                ArmArg::Chat => EvalArm::Chat,
                ArmArg::Solo => EvalArm::SoloJobA,
            };
            evaluate(&EvalRequest {
                arm: a,
                k,
                p,
                eval_kind: kind,
                compile_tapes,
                world_id: Some("world-4007-eval".into()),
                ..Default::default()
            })
            .to_json()
        }
    };
    let mut stdout = io::stdout().lock();
    serde_json::to_writer_pretty(&mut stdout, &out).expect("json");
    let _ = writeln!(stdout);
}
