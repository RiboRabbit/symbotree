//! Agentic Function-Calling Schema & RPC Daemon (CLI-1102 / `symbotreed`).
//!
//! Exposes MCP-compliant tool definitions over a token-authenticated UNIX
//! domain socket JSON-RPC surface. Tool handlers call into the same
//! parse / hash / stream / patch / scan platform crates that back CLI-1101
//! (`symbotree`), preserving DECODER-501..504 admission + O(1) rollback and
//! ENGINE-401..404 gatekeeping invariants.

pub mod auth;
pub mod mcp;
pub mod platform;
pub mod server;

pub use auth::{generate_token, resolve_token, AuthError, AuthToken};
pub use mcp::{mcp_tools, McpTool, MCP_PROTOCOL_VERSION};
pub use platform::{
    execute_ast_surgery, query_ast_node, run_sast_scan, ExecuteAstSurgeryRequest, PlatformError,
    QueryAstNodeRequest, RunSastScanRequest,
};
pub use server::{default_socket_path, serve_unix, DaemonConfig, DaemonState};
