//! `symbotree-bref-fleet-gate` — WORLD-4008 BREF B1–B8 aggregator.
//!
//! Library + thin CI helper. **Not** a new MCP tool / pack_context mode.
//!
//! ```text
//! cargo run -p symbotree-daemon --bin symbotree-bref-fleet-gate -- load0
//! cargo run -p symbotree-daemon --bin symbotree-bref-fleet-gate -- report
//! ```
//!
//! LOAD=0 / fixture-only cannot set `gate_pass` (WORLD-3405).

use clap::{Parser, ValueEnum};
use serde_json::json;
use std::io::{self, Write};
use symbotree_daemon::bref_fleet_gate::{
    ci_gate_report, evaluate_bref_gate, load0_gate, BrefGateInput, BREF_GATE_TICKET,
};

#[derive(Debug, Parser)]
#[command(
    name = "symbotree-bref-fleet-gate",
    about = "WORLD-4008 BREF fleet KPI gate (B1–B8); fixture-only cannot set gate_pass"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Debug, clap::Subcommand)]
enum Cmd {
    /// LOAD=0 fixture-only product path (gate_pass=false).
    Load0,
    /// CI report: fixture refuse + conjunction evaluator (not a product claim).
    Report,
    /// Explicit input kind. `fixture` cannot pass. `synthetic-live` is evaluator-only.
    /// `private-plane-live` is the WORLD-4000 Final product envelope (eval_kind=estimator).
    Eval {
        #[arg(long, value_enum, default_value_t = KindArg::Fixture)]
        kind: KindArg,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum KindArg {
    Fixture,
    SyntheticLive,
    PrivatePlaneLive,
}

fn main() {
    let cli = Cli::parse();
    let out = match cli.cmd {
        Cmd::Load0 => load0_gate().to_json(),
        Cmd::Report => ci_gate_report(),
        Cmd::Eval { kind } => match kind {
            KindArg::Fixture => load0_gate().to_json(),
            KindArg::SyntheticLive => {
                let r = evaluate_bref_gate(&BrefGateInput::synthetic_live_proven());
                json!({
                    "ticket": BREF_GATE_TICKET,
                    "note": "synthetic live is the conjunction evaluator, not a product claim",
                    "result": r.to_json(),
                })
            }
            KindArg::PrivatePlaneLive => {
                let r = evaluate_bref_gate(&BrefGateInput::private_plane_live_envelope());
                json!({
                    "ticket": BREF_GATE_TICKET,
                    "note": "private-plane-live is the WORLD-4000 Final product envelope; quiet LOAD=0 must not emit this",
                    "eval_kind": "estimator",
                    "live_K_agent_cursor_swarm": false,
                    "result": r.to_json(),
                })
            }
        },
    };
    let mut stdout = io::stdout().lock();
    serde_json::to_writer_pretty(&mut stdout, &out).expect("json");
    let _ = writeln!(stdout);
}
