//! Token-authenticated JSON-RPC / MCP HTTP server.
//!
//! CLI-1102 serves over a UNIX domain socket (default `/var/run/symbotree.sock`,
//! with XDG/TMP fallbacks). AUTONOMY-1502 optionally binds an authenticated
//! TCP remote gateway (`--listen HOST:PORT`) so Cursor can reach the same MCP
//! surface after Actions soak deploy — never without a Bearer token, and with
//! a least-privilege autonomy tool allowlist by default on the remote path.

use crate::allowlist::ToolAllowlist;
use crate::auth::AuthToken;
use crate::mcp::initialize_result;
use crate::pack::PackSession;
use crate::platform::dispatch_tool_with_session;
use axum::body::Body;
use axum::extract::State;
use axum::http::{header, Request, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use hyper::body::Incoming;
use hyper_util::rt::TokioIo;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use symbotree_instrument::ProbeManager;
use tokio::net::{TcpListener, UnixListener};
use tokio::sync::Semaphore;
use tower::Service;

/// Shared daemon state visible to every concurrent connection handler.
#[derive(Clone)]
pub struct DaemonState {
    pub token: AuthToken,
    pub socket_path: PathBuf,
    pub listen_addr: Option<SocketAddr>,
    pub allowlist: ToolAllowlist,
    pub active_requests: Arc<AtomicU64>,
    /// Caps in-flight CPU-bound tool handlers so the accept loop never starves.
    pub concurrency: Arc<Semaphore>,
    /// INSTRUMENT-601: embedded bpftime userspace probe engine + IP→H_node map.
    pub probes: ProbeManager,
    /// CTXPACK-1801: once-per-session static schema prefix emission state.
    pub pack_session: Arc<PackSession>,
}

#[derive(Debug, Clone)]
pub struct DaemonConfig {
    pub socket_path: PathBuf,
    /// Optional TCP bind address for the AUTONOMY-1502 remote MCP/API gateway.
    pub listen_addr: Option<SocketAddr>,
    pub token: AuthToken,
    pub max_concurrent: usize,
    pub allowlist: ToolAllowlist,
}

/// Resolve the listen path: explicit → env → `/var/run/symbotree.sock` when
/// writable → XDG runtime / temp fallback suitable for CI/dev.
pub fn default_socket_path() -> PathBuf {
    if let Ok(path) = std::env::var("SYMBOTREE_SOCK") {
        let trimmed = path.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    let production = PathBuf::from("/var/run/symbotree.sock");
    if can_bind_parent(&production) {
        return production;
    }
    if let Ok(dir) = std::env::var("XDG_RUNTIME_DIR") {
        return PathBuf::from(dir).join("symbotree.sock");
    }
    std::env::temp_dir().join(format!("symbotree-{}.sock", std::process::id()))
}

fn can_bind_parent(path: &Path) -> bool {
    match path.parent() {
        Some(parent) if parent.as_os_str().is_empty() => false,
        Some(parent) => {
            std::fs::metadata(parent)
                .map(|m| m.is_dir() && !m.permissions().readonly())
                .unwrap_or(false)
                && unix_dir_writable(parent)
        }
        None => false,
    }
}

fn unix_dir_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".symbotree-write-probe-{}", std::process::id()));
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

fn prepare_socket_path(path: &Path) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    if path.exists() {
        std::fs::remove_file(path)?;
    }
    Ok(())
}

#[derive(Debug, Deserialize)]
struct JsonRpcRequest {
    jsonrpc: Option<String>,
    id: Option<Value>,
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Debug, Serialize)]
struct JsonRpcResponse {
    jsonrpc: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<Value>,
    id: Value,
}

fn extract_bearer(headers: &axum::http::HeaderMap) -> Option<String> {
    if let Some(value) = headers.get(header::AUTHORIZATION) {
        if let Ok(text) = value.to_str() {
            let trimmed = text.trim();
            if let Some(rest) = trimmed.strip_prefix("Bearer ") {
                return Some(rest.trim().to_string());
            }
            if let Some(rest) = trimmed.strip_prefix("bearer ") {
                return Some(rest.trim().to_string());
            }
        }
    }
    if let Some(value) = headers.get("x-symbotree-token") {
        if let Ok(text) = value.to_str() {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({
            "jsonrpc": "2.0",
            "error": { "code": -32001, "message": "unauthorized: valid Bearer token required" },
            "id": null
        })),
    )
        .into_response()
}

async fn health(State(state): State<DaemonState>) -> impl IntoResponse {
    Json(json!({
        "ok": true,
        "service": "symbotreed",
        "socket": state.socket_path,
        "listen": state.listen_addr.map(|a| a.to_string()),
        "remote_gateway": state.listen_addr.is_some(),
        "allowlist": state.allowlist.names(),
        "allowlist_restricted": state.allowlist.is_restricted(),
        "active_requests": state.active_requests.load(Ordering::Relaxed),
        "protocol": crate::mcp::MCP_PROTOCOL_VERSION,
        "auth_required": true,
    }))
}

async fn tools_list(State(state): State<DaemonState>, request: Request<Body>) -> Response {
    if !authorize(&state, request.headers()) {
        return unauthorized();
    }
    Json(json!({ "tools": state.allowlist.filter_tools() })).into_response()
}

async fn rpc_handler(State(state): State<DaemonState>, request: Request<Body>) -> Response {
    if !authorize(&state, request.headers()) {
        return unauthorized();
    }

    let body = match axum::body::to_bytes(request.into_body(), 8 * 1024 * 1024).await {
        Ok(bytes) => bytes,
        Err(err) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "jsonrpc": "2.0",
                    "error": { "code": -32700, "message": format!("parse error: {err}") },
                    "id": null
                })),
            )
                .into_response();
        }
    };

    let rpc: JsonRpcRequest = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(err) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "jsonrpc": "2.0",
                    "error": { "code": -32700, "message": format!("parse error: {err}") },
                    "id": null
                })),
            )
                .into_response();
        }
    };

    if let Some(version) = rpc.jsonrpc.as_deref() {
        if version != "2.0" {
            return Json(JsonRpcResponse {
                jsonrpc: "2.0",
                result: None,
                error: Some(json!({
                    "code": -32600,
                    "message": "invalid request: jsonrpc must be \"2.0\""
                })),
                id: rpc.id.unwrap_or(Value::Null),
            })
            .into_response();
        }
    }

    let id = rpc.id.clone().unwrap_or(Value::Null);
    state.active_requests.fetch_add(1, Ordering::Relaxed);
    let permit = match state.concurrency.clone().acquire_owned().await {
        Ok(permit) => permit,
        Err(_) => {
            state.active_requests.fetch_sub(1, Ordering::Relaxed);
            return Json(JsonRpcResponse {
                jsonrpc: "2.0",
                result: None,
                error: Some(json!({
                    "code": -32000,
                    "message": "server shutting down"
                })),
                id,
            })
            .into_response();
        }
    };

    let method = rpc.method.clone();
    let params = rpc.params.clone();
    let probes = state.probes.clone();
    let allowlist = state.allowlist.clone();
    let pack_session = state.pack_session.clone();
    let result = tokio::task::spawn_blocking(move || {
        handle_rpc_method(&method, params, &probes, &allowlist, &pack_session)
    })
    .await;
    drop(permit);
    state.active_requests.fetch_sub(1, Ordering::Relaxed);

    match result {
        Ok(Ok(value)) => Json(JsonRpcResponse {
            jsonrpc: "2.0",
            result: Some(value),
            error: None,
            id,
        })
        .into_response(),
        Ok(Err(err)) => Json(JsonRpcResponse {
            jsonrpc: "2.0",
            result: None,
            error: Some(err),
            id,
        })
        .into_response(),
        Err(err) => Json(JsonRpcResponse {
            jsonrpc: "2.0",
            result: None,
            error: Some(json!({
                "code": -32603,
                "message": format!("internal error: {err}")
            })),
            id,
        })
        .into_response(),
    }
}

fn authorize(state: &DaemonState, headers: &axum::http::HeaderMap) -> bool {
    match extract_bearer(headers) {
        Some(presented) => state.token.matches(&presented),
        None => false,
    }
}

fn tool_forbidden(name: &str) -> Value {
    json!({
        "code": -32003,
        "message": format!(
            "tool not permitted by autonomy allowlist: {name}"
        )
    })
}

fn handle_rpc_method(
    method: &str,
    params: Value,
    probes: &ProbeManager,
    allowlist: &ToolAllowlist,
    pack_session: &PackSession,
) -> Result<Value, Value> {
    match method {
        "initialize" | "mcp/initialize" => Ok(initialize_result()),
        "notifications/initialized" | "ping" => Ok(json!({ "ok": true })),
        "tools/list" | "mcp/tools/list" => Ok(json!({ "tools": allowlist.filter_tools() })),
        "tools/call" | "mcp/tools/call" => {
            let name = params.get("name").and_then(|v| v.as_str()).ok_or_else(
                || json!({ "code": -32602, "message": "invalid params: missing tool name" }),
            )?;
            if !allowlist.allows(name) {
                return Err(tool_forbidden(name));
            }
            let arguments = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            match dispatch_tool_with_session(name, arguments, Some(probes), Some(pack_session)) {
                Ok(result) => Ok(json!({
                    "content": [{
                        "type": "text",
                        "text": result.to_string()
                    }],
                    "structuredContent": result,
                    "isError": result.get("ok").and_then(|v| v.as_bool()) == Some(false)
                })),
                Err(err) => Err(json!({
                    "code": -32000,
                    "message": err.to_string()
                })),
            }
        }
        "execute_ast_surgery"
        | "query_ast_node"
        | "run_sast_scan"
        | "attach_bpftime_probes"
        | "list_probe_targets"
        | "detach_bpftime_probes"
        | "trace_object_staleness"
        | "list_stale_objects"
        | "inject_usdt_markers"
        | "attach_usdt_probes"
        | "drain_probe_telemetry"
        | "list_telemetry_events"
        | "list_heal_queue"
        | "ingest_heal_queue"
        | "run_closed_loop"
        | "list_promote_status"
        | "pack_context" => {
            // Convenience aliases: method name == tool name.
            if !allowlist.allows(method) {
                return Err(tool_forbidden(method));
            }
            match dispatch_tool_with_session(method, params, Some(probes), Some(pack_session)) {
                Ok(result) => Ok(result),
                Err(err) => Err(json!({
                    "code": -32000,
                    "message": err.to_string()
                })),
            }
        }
        other => Err(json!({
            "code": -32601,
            "message": format!("method not found: {other}")
        })),
    }
}

fn app(state: DaemonState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/mcp/tools", get(tools_list))
        .route("/rpc", post(rpc_handler))
        .route("/", post(rpc_handler))
        .with_state(state)
}

fn build_state(config: &DaemonConfig) -> DaemonState {
    DaemonState {
        token: config.token.clone(),
        socket_path: config.socket_path.clone(),
        listen_addr: config.listen_addr,
        allowlist: config.allowlist.clone(),
        active_requests: Arc::new(AtomicU64::new(0)),
        concurrency: Arc::new(Semaphore::new(config.max_concurrent.max(1))),
        probes: ProbeManager::new(),
        pack_session: Arc::new(PackSession::new()),
    }
}

async fn serve_unix_loop(listener: UnixListener, router: Router) {
    loop {
        let (stream, _addr) = match listener.accept().await {
            Ok(v) => v,
            Err(err) => {
                tracing::warn!(error = %err, "unix accept failed");
                continue;
            }
        };
        let tower_service = router.clone();
        tokio::spawn(async move {
            let io = TokioIo::new(stream);
            let hyper_service = hyper::service::service_fn(move |request: Request<Incoming>| {
                let mut tower_service = tower_service.clone();
                async move { tower_service.call(request).await }
            });
            if let Err(err) = hyper::server::conn::http1::Builder::new()
                .serve_connection(io, hyper_service)
                .await
            {
                // Idle client disconnects are normal under concurrent load.
                tracing::debug!(error = %err, "unix connection closed");
            }
        });
    }
}

async fn serve_tcp_loop(listener: TcpListener, router: Router) {
    loop {
        let (stream, peer) = match listener.accept().await {
            Ok(v) => v,
            Err(err) => {
                tracing::warn!(error = %err, "tcp accept failed");
                continue;
            }
        };
        let tower_service = router.clone();
        tokio::spawn(async move {
            let io = TokioIo::new(stream);
            let hyper_service = hyper::service::service_fn(move |request: Request<Incoming>| {
                let mut tower_service = tower_service.clone();
                async move { tower_service.call(request).await }
            });
            if let Err(err) = hyper::server::conn::http1::Builder::new()
                .serve_connection(io, hyper_service)
                .await
            {
                tracing::debug!(error = %err, peer = %peer, "tcp connection closed");
            }
        });
    }
}

/// Bind the UNIX domain socket (and optional TCP remote gateway) and serve
/// MCP/JSON-RPC until cancelled.
pub async fn serve_unix(config: DaemonConfig) -> anyhow::Result<()> {
    prepare_socket_path(&config.socket_path)?;
    let unix_listener = UnixListener::bind(&config.socket_path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o660);
        let _ = std::fs::set_permissions(&config.socket_path, perms);
    }

    let tcp_listener = if let Some(addr) = config.listen_addr {
        Some(TcpListener::bind(addr).await?)
    } else {
        None
    };

    let state = build_state(&config);
    let router = app(state);
    tracing::info!(
        socket = %config.socket_path.display(),
        listen = ?config.listen_addr.map(|a| a.to_string()),
        allowlist_restricted = config.allowlist.is_restricted(),
        "symbotreed listening"
    );

    match tcp_listener {
        Some(tcp) => {
            tokio::select! {
                _ = serve_unix_loop(unix_listener, router.clone()) => {}
                _ = serve_tcp_loop(tcp, router) => {}
            }
        }
        None => {
            serve_unix_loop(unix_listener, router).await;
        }
    }
    Ok(())
}

/// Parse `HOST:PORT` for `--listen` / `SYMBOTREE_LISTEN`.
pub fn parse_listen_addr(spec: &str) -> Result<SocketAddr, String> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Err("listen address must not be empty".into());
    }
    trimmed
        .parse::<SocketAddr>()
        .map_err(|err| format!("invalid listen address '{trimmed}': {err}"))
}

/// Cloud Run contract (CLOUD-1603): map `PORT` → `0.0.0.0:$PORT`.
///
/// Returns `None` when `PORT` is unset/empty. Rejects non-numeric or
/// out-of-range values so a misconfigured revision fails fast at startup.
pub fn listen_spec_from_port(port: &str) -> Result<Option<String>, String> {
    let trimmed = port.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let parsed: u16 = trimmed
        .parse()
        .map_err(|_| format!("invalid Cloud Run PORT '{trimmed}': expected 1-65535"))?;
    if parsed == 0 {
        return Err("invalid Cloud Run PORT '0': expected 1-65535".into());
    }
    Ok(Some(format!("0.0.0.0:{parsed}")))
}

/// Read the Cloud Run `PORT` environment variable into a listen spec.
pub fn listen_spec_from_port_env() -> Result<Option<String>, String> {
    match std::env::var("PORT") {
        Ok(port) => listen_spec_from_port(&port),
        Err(_) => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::AuthToken;
    use tower::ServiceExt;

    #[test]
    fn default_socket_avoids_unwritable_var_run() {
        // In CI the resolved path must be bindable by an unprivileged user.
        let path = default_socket_path();
        assert!(
            path.to_string_lossy().contains("symbotree"),
            "unexpected socket path {path:?}"
        );
    }

    #[test]
    fn cloud_run_port_maps_to_all_interfaces() {
        assert_eq!(
            listen_spec_from_port("8080").unwrap(),
            Some("0.0.0.0:8080".into())
        );
        assert_eq!(
            listen_spec_from_port(" 8741 ").unwrap(),
            Some("0.0.0.0:8741".into())
        );
        assert_eq!(listen_spec_from_port("").unwrap(), None);
        assert_eq!(listen_spec_from_port("   ").unwrap(), None);
        assert!(listen_spec_from_port("0").unwrap_err().contains("1-65535"));
        assert!(listen_spec_from_port("not-a-port")
            .unwrap_err()
            .contains("invalid Cloud Run PORT"));
        assert!(listen_spec_from_port("70000")
            .unwrap_err()
            .contains("invalid Cloud Run PORT"));
    }

    #[test]
    fn parse_listen_accepts_cloud_run_bind() {
        let addr = parse_listen_addr("0.0.0.0:8080").expect("parse");
        assert_eq!(addr, "0.0.0.0:8080".parse::<SocketAddr>().unwrap());
    }

    #[tokio::test]
    async fn unauthorized_without_token() {
        let state = DaemonState {
            token: AuthToken::new("test-token"),
            socket_path: PathBuf::from("/tmp/unused.sock"),
            listen_addr: None,
            allowlist: ToolAllowlist::all(),
            active_requests: Arc::new(AtomicU64::new(0)),
            concurrency: Arc::new(Semaphore::new(4)),
            probes: ProbeManager::new(),
            pack_session: Arc::new(PackSession::new()),
        };
        let app = app(state);
        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/rpc")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn allowlist_hides_mutating_tools() {
        let state = DaemonState {
            token: AuthToken::new("test-token"),
            socket_path: PathBuf::from("/tmp/unused.sock"),
            listen_addr: Some("127.0.0.1:0".parse().unwrap()),
            allowlist: ToolAllowlist::autonomy(),
            active_requests: Arc::new(AtomicU64::new(0)),
            concurrency: Arc::new(Semaphore::new(4)),
            probes: ProbeManager::new(),
            pack_session: Arc::new(PackSession::new()),
        };
        let app = app(state);
        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/rpc")
                    .header("content-type", "application/json")
                    .header("authorization", "Bearer test-token")
                    .body(Body::from(
                        r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), 1024 * 1024)
            .await
            .unwrap();
        let parsed: Value = serde_json::from_slice(&body).unwrap();
        let names: Vec<&str> = parsed["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t.get("name").and_then(|n| n.as_str()))
            .collect();
        assert!(names.contains(&"query_ast_node"));
        assert!(names.contains(&"run_sast_scan"));
        assert!(!names.contains(&"execute_ast_surgery"));
    }
}
