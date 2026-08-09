//! `symbotree-fleet-kpi-gate` — WORLD-3608 W1–W8 fleet KPI aggregator.
//!
//! Library + thin CI/agent helper. **Not** a new MCP tool / pack_context mode.
//!
//! ```text
//! cargo run -p symbotree-daemon --bin symbotree-fleet-kpi-gate -- ci-gate
//!
//! cargo run -p symbotree-daemon --bin symbotree-fleet-kpi-gate -- \
//!   evaluate --live-envelope-json path/to/live.json
//!
//! cargo run -p symbotree-daemon --bin symbotree-fleet-kpi-gate -- \
//!   evaluate --fixture-only
//! ```

use clap::{Parser, Subcommand};
use std::fs;
use std::path::PathBuf;
use symbotree_daemon::fleet_kpi_gate::{
    build_input_from_workspace, ci_gate_report, evaluate_fleet_gate, gate_result_to_json,
    FleetGateInput, FLEET_KPI_TICKET,
};
use symbotree_daemon::multi_host_soak::{resolve_unlock, UNLOCK_ID};

#[derive(Debug, Parser)]
#[command(
    name = "symbotree-fleet-kpi-gate",
    about = "WORLD-3608 fleet KPI gate (W1–W8); fixture-only cannot set gate_pass",
    long_about = "Aggregate W1–W8 under honest single-host proven posture when \
human_unlock_3523_multi_host_soak is absent. Fixture-only measurement paths \
refuse gate_pass (WORLD-3405). No new MCP tool."
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Debug, Subcommand)]
enum Cmd {
    /// Unlock + allowlist + fixture-refuse CI report (fail-closed defaults).
    CiGate {
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
    /// Evaluate gate from live envelope JSON and/or workspace evidence.
    Evaluate {
        #[arg(long, default_value = ".")]
        root: PathBuf,
        /// Path to live MCP envelope JSON (required for gate_pass).
        #[arg(long)]
        live_envelope_json: Option<PathBuf>,
        /// Force fixture-only refuse (3405 demo).
        #[arg(long, default_value_t = false)]
        fixture_only: bool,
        /// Optional overrides JSON (w3/w6 flags, etc.).
        #[arg(long)]
        overrides_json: Option<PathBuf>,
        /// Use built-in synthetic single-host live-proven input (unit/CI only).
        #[arg(long, default_value_t = false)]
        synthetic_single_host: bool,
    },
    /// Resolve unlock status (O(1); reuses WORLD-3607).
    UnlockStatus {
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
}

fn main() {
    let cli = Cli::parse();
    let out = match cli.cmd {
        Cmd::CiGate { root } => ci_gate_report(&root),
        Cmd::UnlockStatus { root } => {
            let u = resolve_unlock(&root);
            serde_json::json!({
                "ticket": FLEET_KPI_TICKET,
                "unlock_id": UNLOCK_ID,
                "unlock_status": u.as_str(),
                "unlock_present": u.is_present(),
            })
        }
        Cmd::Evaluate {
            root,
            live_envelope_json,
            fixture_only,
            overrides_json,
            synthetic_single_host,
        } => {
            if synthetic_single_host {
                let r = evaluate_fleet_gate(&FleetGateInput::fixture_single_host_live_proven());
                return println!(
                    "{}",
                    serde_json::to_string_pretty(&gate_result_to_json(&r)).unwrap()
                );
            }
            if fixture_only {
                let r = evaluate_fleet_gate(&FleetGateInput::empty_fixture_only());
                return println!(
                    "{}",
                    serde_json::to_string_pretty(&gate_result_to_json(&r)).unwrap()
                );
            }
            let live = live_envelope_json.as_ref().map(|p| {
                let text = fs::read_to_string(p).expect("read live envelope");
                serde_json::from_str(&text).expect("parse live envelope")
            });
            let overrides = overrides_json.as_ref().map(|p| {
                let text = fs::read_to_string(p).expect("read overrides");
                serde_json::from_str(&text).expect("parse overrides")
            });
            let input = build_input_from_workspace(&root, live.as_ref(), overrides.as_ref());
            let r = evaluate_fleet_gate(&input);
            gate_result_to_json(&r)
        }
    };
    println!("{}", serde_json::to_string_pretty(&out).unwrap());
}
