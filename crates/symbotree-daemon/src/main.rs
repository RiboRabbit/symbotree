//! `symbotreed` — Agentic Function-Calling Schema & RPC Daemon (CLI-1102 /
//! AUTONOMY-1502 remote gateway).
//!
//! Lightweight JSON-RPC / MCP server over a token-authenticated UNIX domain
//! socket, with an optional authenticated TCP remote gateway for Cursor after
//! Actions soak deploy. External LLM agents connect and invoke MCP tools
//! under a least-privilege autonomy allowlist on the remote path.

use anyhow::Context;
use clap::Parser;
use std::path::PathBuf;
use symbotree_daemon::allowlist::ToolAllowlist;
use symbotree_daemon::auth::resolve_token;
use symbotree_daemon::server::{
    default_socket_path, listen_spec_from_port_env, parse_listen_addr, serve_unix, DaemonConfig,
};
use tracing_subscriber::EnvFilter;

#[derive(Debug, Parser)]
#[command(
    name = "symbotreed",
    about = "Symbotree MCP/JSON-RPC daemon (CLI-1102 / AUTONOMY-1502)",
    long_about = "Expose MCP-compliant tools over a token-authenticated UNIX \
domain socket, and optionally over an authenticated TCP remote gateway \
(--listen HOST:PORT) for Cursor against soak deployments. Remote sessions \
default to the autonomy read-only tool allowlist (query_ast_node, \
run_sast_scan, …). Auth uses Authorization: Bearer <token> or \
X-Symbotree-Token; unauthenticated public exposure is refused."
)]
struct Cli {
    /// UNIX domain socket path (overrides SYMBOTREE_SOCK)
    #[arg(long)]
    socket: Option<PathBuf>,

    /// Authenticated TCP remote gateway bind address (HOST:PORT).
    /// Overrides SYMBOTREE_LISTEN. When set, defaults --allow-tools to
    /// `autonomy` unless explicitly overridden.
    #[arg(long)]
    listen: Option<String>,

    /// Bearer token securing RPC access (overrides SYMBOTREE_RPC_TOKEN)
    #[arg(long)]
    token: Option<String>,

    /// Persist / load the bearer token from this file (mode 0600)
    #[arg(long)]
    token_file: Option<PathBuf>,

    /// Tool allowlist: `all`, `autonomy`, `autonomy-edge`, `ci-ops`, or CSV tool names.
    /// Overrides SYMBOTREE_ALLOW_TOOLS. Remote listen defaults to `autonomy`
    /// (soak). Hosted Cloud Run edge should set `autonomy-edge` (CLOUD-1604).
    /// CIOPS `cinf` private plane should set `ci-ops` (CIOPS-2602).
    #[arg(long)]
    allow_tools: Option<String>,

    /// Maximum concurrent in-flight tool handlers
    #[arg(long, default_value_t = 32)]
    max_concurrent: usize,

    /// Print the resolved socket / listen / token / allowlist, then exit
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

fn resolve_listen(cli_listen: Option<String>) -> anyhow::Result<Option<std::net::SocketAddr>> {
    // Precedence: --listen → SYMBOTREE_LISTEN → Cloud Run PORT → none.
    // Evaluate PORT only when higher-precedence specs are absent so a stale
    // invalid PORT cannot break an explicit --listen / SYMBOTREE_LISTEN.
    let spec = match cli_listen.or_else(|| {
        std::env::var("SYMBOTREE_LISTEN")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }) {
        Some(listen_spec) => Some(listen_spec),
        None => listen_spec_from_port_env().map_err(anyhow::Error::msg)?,
    };
    match spec {
        // Avoid `&raw`: tree-sitter-rust 0.23 misparses it as a Rust-2024
        // raw-pointer introducer (BOOTSTRAP-701 ERROR-free host-parse).
        Some(listen_spec) => Ok(Some(
            parse_listen_addr(&listen_spec).map_err(anyhow::Error::msg)?,
        )),
        None => Ok(None),
    }
}

fn resolve_allowlist(
    cli_spec: Option<String>,
    remote_enabled: bool,
) -> anyhow::Result<ToolAllowlist> {
    let spec = cli_spec.or_else(|| {
        std::env::var("SYMBOTREE_ALLOW_TOOLS")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    });
    match spec {
        Some(allow_spec) => ToolAllowlist::parse(&allow_spec).map_err(anyhow::Error::msg),
        None if remote_enabled => Ok(ToolAllowlist::autonomy()),
        None => Ok(ToolAllowlist::all()),
    }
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
    let listen_addr = resolve_listen(cli.listen)?;
    let allowlist = resolve_allowlist(cli.allow_tools, listen_addr.is_some())?;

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
                "listen": listen_addr.map(|a| a.to_string()),
                "token_file": token_path,
                "token": token.raw(),
                "auth": "Authorization: Bearer <token>",
                "allowlist": allowlist.names(),
                "allowlist_restricted": allowlist.is_restricted(),
                "rpc_path": "/rpc",
                "tools_path": "/mcp/tools",
                "health_path": "/health",
            })
        );
        return Ok(());
    }

    tracing::info!(
        socket = %socket.display(),
        listen = ?listen_addr.map(|a| a.to_string()),
        token_file = ?token_path.as_ref().map(|p| p.display().to_string()),
        allowlist_restricted = allowlist.is_restricted(),
        "starting symbotreed"
    );

    let config = DaemonConfig {
        socket_path: socket,
        listen_addr,
        token,
        max_concurrent: cli.max_concurrent,
        allowlist,
    };
    serve_unix(config).await
}
