//! AUTONOMY-1502 contract tests: authenticated TCP remote MCP/API gateway.
//!
//! Covers auth failure, tool listing under the autonomy allowlist, and a
//! mocked remote HTTP client invoking `query_ast_node` + `run_sast_scan`.

use assert_cmd::cargo::cargo_bin;
use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command as StdCommand, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use tempfile::TempDir;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

struct RemoteDaemon {
    child: Child,
    listen: SocketAddr,
    token: String,
    _dir: TempDir,
}

impl Drop for RemoteDaemon {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn free_listen_addr() -> SocketAddr {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind ephemeral");
    listener.local_addr().expect("local_addr")
}

fn spawn_remote_daemon() -> RemoteDaemon {
    spawn_remote_daemon_with_allowlist("autonomy")
}

fn spawn_remote_daemon_with_allowlist(allow_tools: &str) -> RemoteDaemon {
    let dir = TempDir::new().expect("tempdir");
    let socket = dir.path().join("symbotree.sock");
    let token_file = dir.path().join("symbotree.token");
    let token = "autonomy-1502-test-token".to_string();
    std::fs::write(&token_file, format!("{token}\n")).unwrap();
    let listen = free_listen_addr();

    let bin = cargo_bin("symbotreed");
    let mut child = StdCommand::new(&bin)
        .args([
            "--socket",
            socket.to_str().unwrap(),
            "--listen",
            &listen.to_string(),
            "--token",
            &token,
            "--token-file",
            token_file.to_str().unwrap(),
            "--allow-tools",
            allow_tools,
            "--max-concurrent",
            "32",
        ])
        .current_dir(workspace_root())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn symbotreed");

    let deadline = Instant::now() + Duration::from_secs(30);
    let ready = loop {
        // Retry through connect/reset races while the listener comes up.
        if let Ok(mut stream) = TcpStream::connect(listen) {
            if let Ok((status, _)) = try_http_get(&mut stream, "/health", None) {
                if status == 200 {
                    break true;
                }
            }
        }
        match child.try_wait() {
            Ok(Some(status)) => panic!("symbotreed exited early: {status}"),
            Ok(None) => {}
            Err(err) => {
                let _ = child.kill();
                let _ = child.wait();
                panic!("failed to poll symbotreed: {err}");
            }
        }
        if Instant::now() >= deadline {
            break false;
        }
        thread::sleep(Duration::from_millis(50));
    };

    if !ready {
        let _ = child.kill();
        let _ = child.wait();
        panic!("timed out waiting for remote gateway at {listen}");
    }

    RemoteDaemon {
        child,
        listen,
        token,
        _dir: dir,
    }
}

fn http_exchange(stream: &mut TcpStream, request: &str) -> (u16, String) {
    try_http_exchange(stream, request).unwrap_or_else(|err| panic!("http exchange: {err}"))
}

fn try_http_exchange(stream: &mut TcpStream, request: &str) -> std::io::Result<(u16, String)> {
    stream.set_read_timeout(Some(Duration::from_secs(60)))?;
    stream.set_write_timeout(Some(Duration::from_secs(60)))?;
    stream.write_all(request.as_bytes())?;
    stream.flush()?;

    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let n = match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => n,
            Err(err)
                if err.kind() == std::io::ErrorKind::WouldBlock
                    || err.kind() == std::io::ErrorKind::TimedOut =>
            {
                break;
            }
            Err(err) => return Err(err),
        };
        buf.extend_from_slice(&chunk[..n]);
        if let Some(header_end) = find_header_end(&buf) {
            let headers = std::str::from_utf8(&buf[..header_end]).unwrap_or("");
            let status = parse_status(headers).unwrap_or(0);
            let content_length = parse_content_length(headers).unwrap_or(0);
            while buf.len() < header_end + content_length {
                let n = stream.read(&mut chunk)?;
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&chunk[..n]);
            }
            let body = &buf[header_end..header_end + content_length.min(buf.len() - header_end)];
            return Ok((status, String::from_utf8_lossy(body).into_owned()));
        }
        if buf.len() > 1024 * 1024 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "response too large without header terminator",
            ));
        }
    }
    let text = String::from_utf8_lossy(&buf);
    let status = parse_status(&text).unwrap_or(0);
    Ok((status, text.into_owned()))
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n").map(|p| p + 4)
}

fn parse_status(headers: &str) -> Option<u16> {
    let line = headers.lines().next()?;
    line.split_whitespace().nth(1)?.parse().ok()
}

fn parse_content_length(headers: &str) -> Option<usize> {
    for line in headers.lines() {
        let lower = line.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("content-length:") {
            return rest.trim().parse().ok();
        }
    }
    None
}

fn http_get(stream: &mut TcpStream, path: &str, token: Option<&str>) -> (u16, String) {
    try_http_get(stream, path, token).unwrap_or_else(|err| panic!("http get: {err}"))
}

fn try_http_get(
    stream: &mut TcpStream,
    path: &str,
    token: Option<&str>,
) -> std::io::Result<(u16, String)> {
    let auth = token
        .map(|t| format!("Authorization: Bearer {t}\r\n"))
        .unwrap_or_default();
    let request =
        format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n{auth}Connection: close\r\n\r\n");
    try_http_exchange(stream, &request)
}

fn rpc_call(
    addr: SocketAddr,
    token: Option<&str>,
    id: u64,
    method: &str,
    params: Value,
) -> (u16, Value) {
    let payload = json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": method,
        "params": params,
    });
    let body = payload.to_string();
    let auth = token
        .map(|t| format!("Authorization: Bearer {t}\r\n"))
        .unwrap_or_default();
    let request = format!(
        "POST /rpc HTTP/1.1\r\nHost: localhost\r\n{auth}\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let mut stream = TcpStream::connect(addr).expect("connect remote");
    let (status, response_body) = http_exchange(&mut stream, &request);
    let parsed = serde_json::from_str(&response_body)
        .unwrap_or_else(|err| panic!("invalid JSON-RPC body: {err}; body={response_body}"));
    (status, parsed)
}

#[test]
fn help_mentions_remote_gateway() {
    let mut cmd = Command::cargo_bin("symbotreed").unwrap();
    cmd.arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("listen"))
        .stdout(predicate::str::contains("allow-tools"));
}

#[test]
fn remote_auth_failure_without_token() {
    let daemon = spawn_remote_daemon();
    let (status, body) = rpc_call(daemon.listen, None, 1, "tools/list", json!({}));
    assert_eq!(status, 401, "body={body}");
    assert_eq!(body["error"]["code"], -32001);
}

#[test]
fn remote_auth_failure_with_wrong_token() {
    let daemon = spawn_remote_daemon();
    let (status, body) = rpc_call(
        daemon.listen,
        Some("wrong-token"),
        2,
        "tools/list",
        json!({}),
    );
    assert_eq!(status, 401, "body={body}");
}

#[test]
fn remote_tools_list_respects_autonomy_allowlist() {
    let daemon = spawn_remote_daemon();
    let (status, body) = rpc_call(
        daemon.listen,
        Some(&daemon.token),
        3,
        "tools/list",
        json!({}),
    );
    assert_eq!(status, 200, "body={body}");
    let names: Vec<&str> = body["result"]["tools"]
        .as_array()
        .expect("tools array")
        .iter()
        .filter_map(|t| t.get("name").and_then(|n| n.as_str()))
        .collect();
    assert!(names.contains(&"query_ast_node"), "names={names:?}");
    assert!(names.contains(&"run_sast_scan"), "names={names:?}");
    assert!(names.contains(&"list_heal_queue"), "names={names:?}");
    assert!(names.contains(&"ingest_heal_queue"), "names={names:?}");
    assert!(names.contains(&"run_closed_loop"), "names={names:?}");
    assert!(names.contains(&"list_promote_status"), "names={names:?}");
    assert!(
        !names.contains(&"execute_ast_surgery"),
        "mutating tool leaked: {names:?}"
    );
    assert!(
        !names.contains(&"attach_bpftime_probes"),
        "mutating tool leaked: {names:?}"
    );
}

/// CLOUD-1604: hosted public edge uses `autonomy-edge` — stricter than soak
/// `autonomy`. Mutators + closed-loop apply are hidden and denied (-32003).
#[test]
fn remote_tools_list_respects_autonomy_edge_allowlist() {
    let daemon = spawn_remote_daemon_with_allowlist("autonomy-edge");
    let (status, body) = rpc_call(
        daemon.listen,
        Some(&daemon.token),
        3,
        "tools/list",
        json!({}),
    );
    assert_eq!(status, 200, "body={body}");
    let names: Vec<&str> = body["result"]["tools"]
        .as_array()
        .expect("tools array")
        .iter()
        .filter_map(|t| t.get("name").and_then(|n| n.as_str()))
        .collect();
    assert!(names.contains(&"query_ast_node"), "names={names:?}");
    assert!(names.contains(&"run_sast_scan"), "names={names:?}");
    assert!(names.contains(&"list_heal_queue"), "names={names:?}");
    assert!(names.contains(&"list_promote_status"), "names={names:?}");
    assert!(
        !names.contains(&"execute_ast_surgery"),
        "mutating tool leaked on edge: {names:?}"
    );
    assert!(
        !names.contains(&"attach_bpftime_probes"),
        "probe attach leaked on edge: {names:?}"
    );
    assert!(
        !names.contains(&"inject_usdt_markers"),
        "USDT inject leaked on edge: {names:?}"
    );
    assert!(
        !names.contains(&"run_closed_loop"),
        "closed-loop must stay off public edge: {names:?}"
    );
    assert!(
        !names.contains(&"ingest_heal_queue"),
        "queue ingest must stay off public edge: {names:?}"
    );
    assert!(
        !names.contains(&"dispatch_workflow"),
        "CIOPS tools must stay off public edge: {names:?}"
    );
    assert!(
        !names.contains(&"list_workflow_runs"),
        "CIOPS tools must stay off public edge: {names:?}"
    );
}

#[test]
fn remote_tools_list_respects_ci_ops_allowlist() {
    let daemon = spawn_remote_daemon_with_allowlist("ci-ops");
    let (status, body) = rpc_call(
        daemon.listen,
        Some(&daemon.token),
        3,
        "tools/list",
        json!({}),
    );
    assert_eq!(status, 200, "body={body}");
    let names: Vec<&str> = body["result"]["tools"]
        .as_array()
        .expect("tools array")
        .iter()
        .filter_map(|t| t.get("name").and_then(|n| n.as_str()))
        .collect();
    for expected in [
        "dispatch_workflow",
        "list_workflow_runs",
        "get_workflow_run",
        "get_workflow_logs",
        "cancel_workflow_run",
        "run_local_ci",
        "list_local_ci_runs",
        "get_local_ci_run",
        "get_local_ci_logs",
        "cancel_local_ci_run",
        "get_local_ci_capacity",
    ] {
        assert!(
            names.contains(&expected),
            "missing {expected}; names={names:?}"
        );
    }
    assert!(
        !names.contains(&"query_ast_node"),
        "AST tools must not appear on ci-ops: {names:?}"
    );
    assert!(
        !names.contains(&"execute_ast_surgery"),
        "mutators must not appear on ci-ops: {names:?}"
    );
}

#[test]
fn autonomy_edge_denies_mutators_and_closed_loop_with_32003() {
    let daemon = spawn_remote_daemon_with_allowlist("autonomy-edge");
    let root = workspace_root();
    let fixture = root.join("samples/hello/hello.py");
    assert!(fixture.is_file(), "missing fixture {}", fixture.display());

    for (id, tool) in [
        (20, "execute_ast_surgery"),
        (21, "attach_bpftime_probes"),
        (22, "run_closed_loop"),
        (23, "ingest_heal_queue"),
    ] {
        let (status, denied) = rpc_call(
            daemon.listen,
            Some(&daemon.token),
            id,
            "tools/call",
            json!({
                "name": tool,
                "arguments": { "path": fixture.to_str().unwrap() }
            }),
        );
        assert_eq!(status, 200, "tool={tool} denied={denied}");
        assert_eq!(
            denied["error"]["code"], -32003,
            "tool={tool} expected -32003, got {denied}"
        );
    }
}

#[test]
fn remote_mcp_tools_get_endpoint_requires_auth() {
    let daemon = spawn_remote_daemon();
    let mut stream = TcpStream::connect(daemon.listen).unwrap();
    let (status, _) = http_get(&mut stream, "/mcp/tools", None);
    assert_eq!(status, 401);

    let mut stream = TcpStream::connect(daemon.listen).unwrap();
    let (status, body) = http_get(&mut stream, "/mcp/tools", Some(&daemon.token));
    assert_eq!(status, 200);
    let parsed: Value = serde_json::from_str(&body).unwrap();
    assert!(parsed["tools"].as_array().unwrap().len() >= 2);
}

#[test]
fn mocked_remote_client_query_and_readonly_scan() {
    // Contract DoD: remote client lists tools and invokes query_ast_node +
    // one read-only analysis tool (run_sast_scan) against the gateway.
    let daemon = spawn_remote_daemon();
    let root = workspace_root();
    let fixture = root.join("samples/hello/hello.py");
    assert!(fixture.is_file(), "missing fixture {}", fixture.display());
    let cache_dir = TempDir::new().unwrap();
    let cache = cache_dir.path().join("remote-cache.db");

    let (status, tools) = rpc_call(
        daemon.listen,
        Some(&daemon.token),
        10,
        "tools/list",
        json!({}),
    );
    assert_eq!(status, 200);
    assert!(tools["result"]["tools"].as_array().unwrap().len() >= 2);

    let (status, query) = rpc_call(
        daemon.listen,
        Some(&daemon.token),
        11,
        "tools/call",
        json!({
            "name": "query_ast_node",
            "arguments": {
                "path": fixture.to_str().unwrap(),
                "cache": cache.to_str().unwrap(),
            }
        }),
    );
    assert_eq!(status, 200, "query={query}");
    let structured = &query["result"]["structuredContent"];
    assert_eq!(structured["ok"], true, "query={query}");
    assert!(structured["node_count"].as_u64().unwrap_or(0) > 0);

    let (status, scan) = rpc_call(
        daemon.listen,
        Some(&daemon.token),
        12,
        "tools/call",
        json!({
            "name": "run_sast_scan",
            "arguments": {
                "path": fixture.to_str().unwrap(),
                "cache": cache.to_str().unwrap(),
            }
        }),
    );
    assert_eq!(status, 200, "scan={scan}");
    let structured = &scan["result"]["structuredContent"];
    assert_eq!(structured["ok"], true, "scan={scan}");

    // Mutating tool must be denied under autonomy allowlist.
    let (status, denied) = rpc_call(
        daemon.listen,
        Some(&daemon.token),
        13,
        "tools/call",
        json!({
            "name": "execute_ast_surgery",
            "arguments": { "path": fixture.to_str().unwrap() }
        }),
    );
    assert_eq!(status, 200, "denied={denied}");
    assert_eq!(denied["error"]["code"], -32003);
}

#[test]
fn health_reports_remote_gateway_without_auth() {
    let daemon = spawn_remote_daemon();
    let mut stream = TcpStream::connect(daemon.listen).unwrap();
    let (status, body) = http_get(&mut stream, "/health", None);
    assert_eq!(status, 200);
    let parsed: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(parsed["ok"], true);
    assert_eq!(parsed["remote_gateway"], true);
    assert_eq!(parsed["auth_required"], true);
    assert_eq!(parsed["allowlist_restricted"], true);
}

#[test]
fn print_endpoints_includes_listen() {
    let dir = TempDir::new().unwrap();
    let socket = dir.path().join("s.sock");
    let token_file = dir.path().join("t.token");
    let listen = free_listen_addr();
    let output = StdCommand::new(cargo_bin("symbotreed"))
        .args([
            "--socket",
            socket.to_str().unwrap(),
            "--listen",
            &listen.to_string(),
            "--token",
            "print-token",
            "--token-file",
            token_file.to_str().unwrap(),
            "--print-endpoints",
        ])
        .output()
        .expect("print-endpoints");
    assert!(output.status.success());
    let parsed: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(parsed["listen"].as_str().unwrap().contains("127.0.0.1"));
    assert_eq!(parsed["allowlist_restricted"], true);
    assert!(parsed["rpc_path"].as_str().unwrap() == "/rpc");
}

/// CLOUD-1603: Cloud Run injects `PORT`; daemon binds `0.0.0.0:$PORT` with
/// AUTONOMY-1502 auth contract intact (/health open, /mcp/tools+/rpc gated).
#[test]
fn cloud_run_port_env_binds_and_gates_mcp() {
    let dir = TempDir::new().expect("tempdir");
    let socket = dir.path().join("symbotree.sock");
    let token_file = dir.path().join("symbotree.token");
    let token = "cloud-1603-port-token".to_string();
    std::fs::write(&token_file, format!("{token}\n")).unwrap();
    let probe = free_listen_addr();
    let port = probe.port();

    let bin = cargo_bin("symbotreed");
    let mut child = StdCommand::new(&bin)
        .args([
            "--socket",
            socket.to_str().unwrap(),
            "--token",
            &token,
            "--token-file",
            token_file.to_str().unwrap(),
            "--allow-tools",
            "autonomy",
        ])
        .env("PORT", port.to_string())
        // Ensure SYMBOTREE_LISTEN does not shadow the Cloud Run PORT path.
        .env_remove("SYMBOTREE_LISTEN")
        .current_dir(workspace_root())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn symbotreed with PORT");

    let listen = SocketAddr::from(([127, 0, 0, 1], port));
    let deadline = Instant::now() + Duration::from_secs(30);
    let ready = loop {
        if let Ok(mut stream) = TcpStream::connect(listen) {
            if let Ok((status, _)) = try_http_get(&mut stream, "/health", None) {
                if status == 200 {
                    break true;
                }
            }
        }
        match child.try_wait() {
            Ok(Some(status)) => panic!("symbotreed exited early: {status}"),
            Ok(None) => {}
            Err(err) => {
                let _ = child.kill();
                let _ = child.wait();
                panic!("failed to poll symbotreed: {err}");
            }
        }
        if Instant::now() >= deadline {
            break false;
        }
        thread::sleep(Duration::from_millis(50));
    };
    if !ready {
        let _ = child.kill();
        let _ = child.wait();
        panic!("timed out waiting for PORT-bound gateway on {listen}");
    }

    // /health unauthenticated.
    {
        let mut stream = TcpStream::connect(listen).unwrap();
        let (status, body) = http_get(&mut stream, "/health", None);
        assert_eq!(status, 200);
        let parsed: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(parsed["ok"], true);
        assert_eq!(parsed["remote_gateway"], true);
    }
    // /mcp/tools token-gated.
    {
        let mut stream = TcpStream::connect(listen).unwrap();
        let (status, _) = http_get(&mut stream, "/mcp/tools", None);
        assert_eq!(status, 401);
        let mut stream = TcpStream::connect(listen).unwrap();
        let (status, body) = http_get(&mut stream, "/mcp/tools", Some(&token));
        assert_eq!(status, 200, "body={body}");
    }
    // /rpc token-gated.
    {
        let (status, _) = rpc_call(listen, None, 1, "tools/list", json!({}));
        assert_eq!(status, 401);
        let (status, body) = rpc_call(listen, Some(&token), 2, "tools/list", json!({}));
        assert_eq!(status, 200, "body={body}");
    }

    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn no_unauthenticated_tool_surface() {
    // Guardrail: even /mcp/tools and /rpc refuse anonymous callers.
    let daemon = spawn_remote_daemon();
    for path_method in [("GET", "/mcp/tools"), ("POST", "/rpc"), ("POST", "/")] {
        let mut stream = TcpStream::connect(daemon.listen).unwrap();
        let request = if path_method.0 == "GET" {
            format!(
                "GET {} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
                path_method.1
            )
        } else {
            let body = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
            format!(
                "POST {} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                path_method.1,
                body.len()
            )
        };
        let (status, _) = http_exchange(&mut stream, &request);
        assert_eq!(
            status, 401,
            "unauthenticated access allowed for {:?}",
            path_method
        );
    }
}

/// AUTONOMY-1504: ingest known-bug fixture then query via list_heal_queue MCP/API.
#[test]
fn remote_heal_queue_ingest_and_list() {
    let daemon = spawn_remote_daemon();
    let root = workspace_root();
    let tmp = TempDir::new().unwrap();
    let queue = tmp.path().join("heal-queue.json");

    let (status, ingest) = rpc_call(
        daemon.listen,
        Some(&daemon.token),
        40,
        "tools/call",
        json!({
            "name": "ingest_heal_queue",
            "arguments": {
                "root": root.to_str().unwrap(),
                "queue": queue.to_str().unwrap(),
                "ingest_samples": true,
                "inject_bug": true,
                "persist": true
            }
        }),
    );
    assert_eq!(status, 200, "ingest={ingest}");
    let structured = &ingest["result"]["structuredContent"];
    assert_eq!(structured["ok"], true, "ingest={ingest}");
    assert!(
        structured["item_count"].as_u64().unwrap_or(0) >= 5,
        "ingest={ingest}"
    );

    let (status, listed) = rpc_call(
        daemon.listen,
        Some(&daemon.token),
        41,
        "tools/call",
        json!({
            "name": "list_heal_queue",
            "arguments": {
                "root": root.to_str().unwrap(),
                "queue": queue.to_str().unwrap(),
                "classification": "bug_fix"
            }
        }),
    );
    assert_eq!(status, 200, "list={listed}");
    let structured = &listed["result"]["structuredContent"];
    assert_eq!(structured["ok"], true, "list={listed}");
    let items = structured["items"].as_array().unwrap();
    assert!(!items.is_empty());
    assert!(items.iter().any(|i| {
        i["source"] == "bug_fixture"
            && i["component"] == "bootstrap"
            && i["reproduction"]
                .as_array()
                .map(|a| !a.is_empty())
                .unwrap_or(false)
    }));
}
