//! `symbotreed` — Agentic Function-Calling Schema & RPC Daemon (CLI-1102).
//!
//! Lightweight JSON-RPC / MCP server over a token-authenticated UNIX domain
//! socket. External LLM agents (Claude Desktop, Cursor, AutoGPT, …) connect
//! and invoke `execute_ast_surgery`, `query_ast_node`, `run_sast_scan`, plus
//! INSTRUMENT-601 `attach_bpftime_probes` / `list_probe_targets` /
//! `detach_bpftime_probes`, INSTRUMENT-602 `trace_object_staleness` /
//! `list_stale_objects`, INSTRUMENT-603 `inject_usdt_markers` /
//! `attach_usdt_probes`, and INSTRUMENT-604 `drain_probe_telemetry` /
//! `list_telemetry_events`.

use anyhow::Context;
use clap::Parser;
use std::path::PathBuf;
use symbotree_daemon::auth::resolve_token;
use symbotree_daemon::server::{default_socket_path, serve_unix, DaemonConfig};
use tracing_subscriber::EnvFilter;

#[derive(Debug, Parser)]
#[command(
    name = "symbotreed",
    about = "Symbotree MCP/JSON-RPC daemon (CLI-1102 / INSTRUMENT-601..604)",
    long_about = "Expose MCP-compliant tools (execute_ast_surgery, query_ast_node, \
run_sast_scan, attach_bpftime_probes, list_probe_targets, detach_bpftime_probes, \
trace_object_staleness, list_stale_objects, inject_usdt_markers, attach_usdt_probes, \
drain_probe_telemetry, list_telemetry_events) \
over a token-authenticated UNIX domain socket. Default socket is \
/var/run/symbotree.sock when writable; otherwise a CI/dev path under \
$XDG_RUNTIME_DIR or $TMPDIR is used. bpftime userspace probes attach without root; \
object-staleness tracing maps heap addresses onto AST exception paths; JIT/GC \
targets use static USDT markers; Stage 4 / leak telemetry drains via a lock-free \
eBPF ring buffer."
)]
struct Cli {
    /// UNIX domain socket path (overrides SYMBOTREE_SOCK)
    #[arg(long)]
    socket: Option<PathBuf>,

    /// Bearer token securing RPC access (overrides SYMBOTREE_RPC_TOKEN)
    #[arg(long)]
    token: Option<String>,

    /// Persist / load the bearer token from this file (mode 0600)
    #[arg(long)]
    token_file: Option<PathBuf>,

    /// Maximum concurrent in-flight tool handlers
    #[arg(long, default_value_t = 32)]
    max_concurrent: usize,

    /// Print the resolved socket path and token file, then exit
    #[arg(long)]
    print_endpoints: bool,
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    init_tracing();
    let cli = Cli::parse();

    let socket = cli
        .socket
        .or_else(|| {
            std::env::var("SYMBOTREE_SOCK")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
        })
        .unwrap_or_else(default_socket_path);
    let token_arg = cli.token.or_else(|| {
        std::env::var("SYMBOTREE_RPC_TOKEN")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    });
    let token_file = cli.token_file.or_else(|| {
        std::env::var("SYMBOTREE_RPC_TOKEN_FILE")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
    });
    let (token, token_path) =
        resolve_token(token_arg, token_file, true).context("resolving RPC authentication token")?;

    if cli.print_endpoints {
        println!(
            "{}",
            serde_json::json!({
                "socket": socket,
                "token_file": token_path,
                "token": token.raw(),
                "auth": "Authorization: Bearer <token>",
            })
        );
        return Ok(());
    }

    tracing::info!(
        socket = %socket.display(),
        token_file = ?token_path.as_ref().map(|p| p.display().to_string()),
        "starting symbotreed"
    );

    let config = DaemonConfig {
        socket_path: socket,
        token,
        max_concurrent: cli.max_concurrent,
    };
    serve_unix(config).await
}
