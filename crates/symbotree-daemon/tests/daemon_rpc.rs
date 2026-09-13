//! CLI-1102 DoD: concurrent MCP/JSON-RPC over a token-authenticated UNIX socket.

use assert_cmd::cargo::cargo_bin;
use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command as StdCommand, Stdio};
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::{Duration, Instant};
use tempfile::TempDir;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

struct DaemonGuard {
    child: Child,
    socket: PathBuf,
    token: String,
    _dir: TempDir,
}

impl Drop for DaemonGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(&self.socket);
    }
}

fn spawn_daemon() -> DaemonGuard {
    let dir = TempDir::new().expect("tempdir");
    let socket = dir.path().join("symbotree.sock");
    let token_file = dir.path().join("symbotree.token");
    let token = "cli-1102-test-token".to_string();
    std::fs::write(&token_file, format!("{token}\n")).unwrap();

    let bin = cargo_bin("symbotreed");
    let mut child = StdCommand::new(&bin)
        .args([
            "--socket",
            socket.to_str().unwrap(),
            "--token",
            &token,
            "--token-file",
            token_file.to_str().unwrap(),
            "--max-concurrent",
            "64",
        ])
        .current_dir(workspace_root())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn symbotreed");

    let deadline = Instant::now() + Duration::from_secs(30);
    let ready = loop {
        if socket.exists() {
            if let Ok(mut stream) = UnixStream::connect(&socket) {
                let _ = rpc_call(&mut stream, &token, 0, "ping", json!({}));
                break true;
            }
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                panic!("symbotreed exited early: {status}");
            }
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
        panic!(
            "timed out waiting for symbotreed socket {}",
            socket.display()
        );
    }

    DaemonGuard {
        child,
        socket,
        token,
        _dir: dir,
    }
}

fn http_exchange(stream: &mut UnixStream, request: &str) -> String {
    stream
        .set_read_timeout(Some(Duration::from_secs(60)))
        .unwrap();
    stream
        .set_write_timeout(Some(Duration::from_secs(60)))
        .unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    stream.flush().unwrap();

    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end;
    loop {
        let n = stream.read(&mut chunk).expect("read unix response");
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(pos) = find_header_end(&buf) {
            header_end = pos;
            let headers = std::str::from_utf8(&buf[..header_end]).unwrap_or("");
            let content_length = parse_content_length(headers).unwrap_or(0);
            while buf.len() < header_end + content_length {
                let n = stream.read(&mut chunk).expect("read body");
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&chunk[..n]);
            }
            let body = &buf[header_end..header_end + content_length.min(buf.len() - header_end)];
            return String::from_utf8_lossy(body).into_owned();
        }
        if buf.len() > 1024 * 1024 {
            panic!("response too large without header terminator");
        }
    }
    String::from_utf8_lossy(&buf).into_owned()
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n").map(|p| p + 4)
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

fn rpc_call(stream: &mut UnixStream, token: &str, id: u64, method: &str, params: Value) -> Value {
    let payload = json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": method,
        "params": params,
    });
    let body = payload.to_string();
    let request = format!(
        "POST /rpc HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {token}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let response_body = http_exchange(stream, &request);
    serde_json::from_str(&response_body)
        .unwrap_or_else(|err| panic!("invalid JSON-RPC body: {err}; body={response_body}"))
}

fn structured_content(response: &Value) -> &Value {
    response
        .pointer("/result/structuredContent")
        .or_else(|| response.get("result"))
        .expect("missing result")
}

#[test]
fn help_mentions_daemon() {
    let mut cmd = Command::cargo_bin("symbotreed").unwrap();
    cmd.arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("socket"))
        .stdout(predicate::str::contains("token"));
}

#[test]
fn mcp_initialize_and_tools_list() {
    let daemon = spawn_daemon();
    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let init = rpc_call(
        &mut stream,
        &daemon.token,
        1,
        "initialize",
        json!({ "protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": {"name": "test", "version": "0"} }),
    );
    assert_eq!(init["result"]["serverInfo"]["name"], "symbotreed");

    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let tools = rpc_call(&mut stream, &daemon.token, 2, "tools/list", json!({}));
    let names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t.get("name").and_then(|n| n.as_str()))
        .collect();
    assert!(names.contains(&"execute_ast_surgery"));
    assert!(names.contains(&"query_ast_node"));
    assert!(names.contains(&"run_sast_scan"));
    assert!(names.contains(&"attach_bpftime_probes"));
    assert!(names.contains(&"list_probe_targets"));
    assert!(names.contains(&"detach_bpftime_probes"));
    assert!(names.contains(&"trace_object_staleness"));
    assert!(names.contains(&"list_stale_objects"));
    assert!(names.contains(&"inject_usdt_markers"));
    assert!(names.contains(&"attach_usdt_probes"));
}

#[test]
fn attach_bpftime_probes_rootless_via_mcp() {
    let daemon = spawn_daemon();
    let root = workspace_root();
    let fixture = root.join("samples/instrument/risk_sites.cpp");
    let dir = TempDir::new().unwrap();
    let bin = dir.path().join("risk_sites.bin");
    let status = StdCommand::new("g++")
        .args([
            "-O0",
            "-g",
            fixture.to_str().unwrap(),
            "-o",
            bin.to_str().unwrap(),
        ])
        .status()
        .expect("g++");
    assert!(status.success(), "g++ failed to compile risk fixture");

    let cache_dir = TempDir::new().unwrap();
    let cache = cache_dir.path().join("cache.db");

    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let response = rpc_call(
        &mut stream,
        &daemon.token,
        10,
        "tools/call",
        json!({
            "name": "attach_bpftime_probes",
            "arguments": {
                "binary": bin.to_str().unwrap(),
                "path": fixture.to_str().unwrap(),
                "cache": cache.to_str().unwrap(),
            }
        }),
    );
    let content = structured_content(&response);
    assert_eq!(content["ok"], true, "response={response}");
    assert_eq!(content["tool"], "attach_bpftime_probes");
    assert_eq!(content["rootless"], true);
    assert_eq!(content["full_binary_avoided"], true);
    assert!(content["attachment_count"].as_u64().unwrap_or(0) >= 1);
    assert!(content["ip_map_size"].as_u64().unwrap_or(0) >= 1);

    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let listed = rpc_call(
        &mut stream,
        &daemon.token,
        11,
        "list_probe_targets",
        json!({
            "path": fixture.to_str().unwrap(),
            "include_session": true,
            "cache": cache.to_str().unwrap(),
        }),
    );
    assert_eq!(listed["result"]["ok"], true, "listed={listed}");
    assert!(listed["result"]["selective"].as_bool().unwrap_or(false));
    assert!(
        listed["result"]["session"]["attachment_count"]
            .as_u64()
            .unwrap_or(0)
            >= 1
    );

    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let detached = rpc_call(
        &mut stream,
        &daemon.token,
        12,
        "detach_bpftime_probes",
        json!({}),
    );
    assert_eq!(detached["result"]["ok"], true, "detached={detached}");
}

#[test]
fn trace_object_staleness_via_mcp() {
    let daemon = spawn_daemon();
    let root = workspace_root();
    let fixture = root.join("samples/instrument/exception_leak.cpp");
    let cache_dir = TempDir::new().unwrap();
    let cache = cache_dir.path().join("staleness-cache.db");

    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let response = rpc_call(
        &mut stream,
        &daemon.token,
        30,
        "tools/call",
        json!({
            "name": "trace_object_staleness",
            "arguments": {
                "path": fixture.to_str().unwrap(),
                "cache": cache.to_str().unwrap(),
            }
        }),
    );
    let content = structured_content(&response);
    assert_eq!(content["ok"], true, "response={response}");
    assert_eq!(content["tool"], "trace_object_staleness");
    assert!(
        content["orphan_count"].as_u64().unwrap_or(0) >= 1,
        "expected orphaned objects: {content}"
    );
    let orphaned = content["orphaned"].as_array().expect("orphaned array");
    let hit = orphaned.iter().any(|o| {
        o.get("object_id").and_then(|v| v.as_str()) == Some("#OBJ_SessionContext")
            && o.get("ast_path")
                .and_then(|v| v.as_str())
                .is_some_and(|p| p.contains("catch_clause"))
    });
    assert!(
        hit,
        "expected #OBJ_SessionContext with catch_clause AST path: {content}"
    );

    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let listed = rpc_call(
        &mut stream,
        &daemon.token,
        31,
        "list_stale_objects",
        json!({}),
    );
    assert_eq!(listed["result"]["ok"], true, "listed={listed}");
    assert!(listed["result"]["orphan_count"].as_u64().unwrap_or(0) >= 1);
}

#[test]
fn drain_probe_telemetry_via_mcp() {
    let daemon = spawn_daemon();
    let root = workspace_root();
    let fixture = root.join("samples/instrument/exception_leak.cpp");
    let cache_dir = TempDir::new().unwrap();
    let cache = cache_dir.path().join("ring-cache.db");

    // Produce INSTRUMENT-602 staleness traces into the lock-free ring.
    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let traced = rpc_call(
        &mut stream,
        &daemon.token,
        40,
        "tools/call",
        json!({
            "name": "trace_object_staleness",
            "arguments": {
                "path": fixture.to_str().unwrap(),
                "cache": cache.to_str().unwrap(),
            }
        }),
    );
    let traced_content = structured_content(&traced);
    assert_eq!(traced_content["ok"], true, "traced={traced}");

    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let listed = rpc_call(
        &mut stream,
        &daemon.token,
        41,
        "tools/call",
        json!({
            "name": "list_telemetry_events",
            "arguments": { "drain": false }
        }),
    );
    let listed_content = structured_content(&listed);
    assert_eq!(listed_content["ok"], true, "listed={listed}");
    assert_eq!(listed_content["lock_free"], true);
    let pending = listed_content["stats"]["pending"].as_u64().unwrap_or(0);
    assert!(
        pending >= 1,
        "expected pending≥1 after staleness before drain: {listed_content}"
    );

    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let drained = rpc_call(
        &mut stream,
        &daemon.token,
        42,
        "tools/call",
        json!({
            "name": "drain_probe_telemetry",
            "arguments": {}
        }),
    );
    let drain = structured_content(&drained);
    assert_eq!(drain["ok"], true, "drained={drained}");
    assert_eq!(drain["tool"], "drain_probe_telemetry");
    assert_eq!(drain["lock_free"], true);
    let drained_n = drain["drained"].as_u64().unwrap_or(0);
    assert!(
        drained_n >= 1 && drained_n >= pending,
        "drain_probe_telemetry must return the events list claimed pending \
         (pending={pending}, drained={drained_n}): {drain}"
    );
    let events = drain["events"].as_array().expect("events");
    let hit = events.iter().any(|e| {
        matches!(
            e.get("kind").and_then(|v| v.as_str()),
            Some("staleness_orphan") | Some("h_node_failure")
        )
    });
    assert!(
        hit,
        "expected staleness_orphan or h_node_failure in drain: {drain}"
    );

    // Second drain must be empty (shared queue emptied).
    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let drained2 = rpc_call(
        &mut stream,
        &daemon.token,
        43,
        "tools/call",
        json!({
            "name": "drain_probe_telemetry",
            "arguments": {}
        }),
    );
    let drain2 = structured_content(&drained2);
    assert_eq!(
        drain2["drained"].as_u64().unwrap_or(1),
        0,
        "drain2={drain2}"
    );
    assert_eq!(
        drain2["stats_after"]["pending"].as_u64().unwrap_or(1),
        0,
        "drain2={drain2}"
    );
}

#[test]
fn mcpops_3004_probe_telemetry_honesty_when_bpftime_unavailable() {
    // Default daemon forces userspace engine; without a bpftime CLI on PATH,
    // replies must hard-declare live=false (no false-live empty ring).
    let daemon = spawn_daemon();

    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let listed = rpc_call(
        &mut stream,
        &daemon.token,
        50,
        "tools/call",
        json!({
            "name": "list_probe_targets",
            "arguments": { "include_session": true }
        }),
    );
    let probes = structured_content(&listed);
    assert_eq!(probes["ok"], true, "probes={probes}");
    assert_eq!(probes["tool"], "list_probe_targets");
    if probes["bpftime_available"] == false {
        assert_eq!(probes["live"], false, "probes={probes}");
        assert_eq!(probes["unavailable"], true, "probes={probes}");
        assert!(
            probes["detail"]
                .as_str()
                .unwrap_or("")
                .contains("unavailable"),
            "probes={probes}"
        );
        assert_eq!(probes["session"]["live"], false, "probes={probes}");
        assert_eq!(probes["session"]["unavailable"], true, "probes={probes}");
    } else {
        assert_eq!(probes["live"], true, "probes={probes}");
        assert_eq!(probes["unavailable"], false, "probes={probes}");
    }

    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let telem = rpc_call(
        &mut stream,
        &daemon.token,
        51,
        "tools/call",
        json!({
            "name": "list_telemetry_events",
            "arguments": { "drain": false }
        }),
    );
    let events = structured_content(&telem);
    assert_eq!(events["ok"], true, "events={events}");
    assert!(events.get("bpftime_available").is_some(), "events={events}");
    assert!(events.get("live").is_some(), "events={events}");
    assert_eq!(
        events["live"], events["bpftime_available"],
        "events={events}"
    );
    assert_eq!(
        events["unavailable"],
        !events["bpftime_available"].as_bool().unwrap_or(true),
        "events={events}"
    );

    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let drained = rpc_call(
        &mut stream,
        &daemon.token,
        52,
        "tools/call",
        json!({
            "name": "drain_probe_telemetry",
            "arguments": {}
        }),
    );
    let drain = structured_content(&drained);
    assert_eq!(drain["ok"], true, "drain={drain}");
    assert_eq!(drain["live"], drain["bpftime_available"], "drain={drain}");
}

#[test]
fn attach_usdt_probes_for_java_jit_via_mcp() {
    let daemon = spawn_daemon();
    let root = workspace_root();
    let fixture = root.join("samples/instrument/GcHeavyApp.java");
    let cache_dir = TempDir::new().unwrap();
    let cache = cache_dir.path().join("usdt-cache.db");

    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let response = rpc_call(
        &mut stream,
        &daemon.token,
        20,
        "tools/call",
        json!({
            "name": "attach_usdt_probes",
            "arguments": {
                "path": fixture.to_str().unwrap(),
                "inject": true,
                "cache": cache.to_str().unwrap(),
            }
        }),
    );
    let content = structured_content(&response);
    assert_eq!(content["ok"], true, "response={response}");
    assert_eq!(content["tool"], "attach_usdt_probes");
    assert_eq!(content["attach_mode"], "usdt_marker");
    assert_eq!(content["rootless"], true);
    assert_eq!(content["zero_logic_change"], true);
    assert!(content["attachment_count"].as_u64().unwrap_or(0) >= 1);
    assert!(content["markers"]
        .as_array()
        .map(|a| !a.is_empty())
        .unwrap_or(false));
}

#[test]
fn live_0008_inject_usdt_allowlisted_jit_fixture_via_mcp() {
    let daemon = spawn_daemon();
    let root = workspace_root();
    let fixture = root.join(".symbotree/fixtures/gc_heavy_app.js");
    assert!(
        fixture.is_file(),
        "LIVE-0008 fixture missing: {}",
        fixture.display()
    );
    let cache_dir = TempDir::new().unwrap();
    let cache = cache_dir.path().join("usdt-live-0008.db");

    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let inject = rpc_call(
        &mut stream,
        &daemon.token,
        80,
        "tools/call",
        json!({
            "name": "inject_usdt_markers",
            "arguments": {
                "path": fixture.to_str().unwrap(),
                "write": false,
                "cache": cache.to_str().unwrap(),
            }
        }),
    );
    let inject_content = structured_content(&inject);
    assert_eq!(inject_content["ok"], true, "inject={inject}");
    assert_eq!(inject_content["tool"], "inject_usdt_markers");
    assert_eq!(inject_content["language"], "javascript");
    assert_eq!(inject_content["wrote"], false);
    assert!(
        inject_content["marker_count"].as_u64().unwrap_or(0) >= 1,
        "inject={inject}"
    );

    // Connection: close — open a fresh stream for the second tools/call.
    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let attach = rpc_call(
        &mut stream,
        &daemon.token,
        81,
        "tools/call",
        json!({
            "name": "attach_usdt_probes",
            "arguments": {
                "path": fixture.to_str().unwrap(),
                "inject": true,
                "cache": cache.to_str().unwrap(),
            }
        }),
    );
    let attach_content = structured_content(&attach);
    assert_eq!(attach_content["ok"], true, "attach={attach}");
    assert_eq!(attach_content["attach_mode"], "usdt_marker");
    assert!(
        attach_content["attachment_count"].as_u64().unwrap_or(0) >= 1,
        "attach={attach}"
    );
}

/// LIVE-0007: allowlisted debug ELF under `.symbotree/fixtures/` attaches via MCP.
#[test]
fn live_0007_attach_allowlisted_debug_binary_via_mcp() {
    let daemon = spawn_daemon();
    let root = workspace_root();
    let binary = root.join(".symbotree/fixtures/bpftime_attach_victim");
    let source = root.join(".symbotree/fixtures/raw_sql.c");
    assert!(
        binary.is_file(),
        "LIVE-0007 binary missing: {}",
        binary.display()
    );
    assert!(
        source.is_file(),
        "LIVE-0007 source missing: {}",
        source.display()
    );
    let magic = std::fs::read(&binary).expect("read LIVE-0007 binary");
    assert!(
        magic.len() >= 4 && &magic[..4] == b"\x7fELF",
        "LIVE-0007 fixture must be ELF"
    );

    let cache_dir = TempDir::new().unwrap();
    let cache = cache_dir.path().join("bpftime-live-0007.db");

    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let response = rpc_call(
        &mut stream,
        &daemon.token,
        82,
        "tools/call",
        json!({
            "name": "attach_bpftime_probes",
            "arguments": {
                "binary": binary.to_str().unwrap(),
                "path": source.to_str().unwrap(),
                "cache": cache.to_str().unwrap(),
            }
        }),
    );
    let content = structured_content(&response);
    assert_eq!(content["ok"], true, "response={response}");
    assert_eq!(content["tool"], "attach_bpftime_probes");
    assert_eq!(content["rootless"], true);
    assert!(
        content["attachment_count"].as_u64().unwrap_or(0) >= 1,
        "response={response}"
    );
    let attachments = content["attachments"].as_array().expect("attachments");
    assert!(!attachments.is_empty());
    let attached_binary = attachments[0]["binary"].as_str().unwrap_or("");
    assert!(
        attached_binary == binary.to_str().unwrap()
            || attached_binary.ends_with(".symbotree/fixtures/bpftime_attach_victim")
            || attached_binary == ".symbotree/fixtures/bpftime_attach_victim",
        "attachment binary must be allowlisted LIVE-0007 ELF, got {attached_binary}"
    );

    // Missing-binary refuse non-regress (LIVE-0011) still structured.
    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let miss = rpc_call(
        &mut stream,
        &daemon.token,
        83,
        "tools/call",
        json!({
            "name": "attach_bpftime_probes",
            "arguments": {
                "binary": ".symbotree/fixtures/does_not_exist_live0007_mcp",
                "path": source.to_str().unwrap(),
            }
        }),
    );
    let miss_content = structured_content(&miss);
    assert_eq!(miss_content["ok"], false, "miss={miss}");
    assert_eq!(miss_content["refuse_code"], "probe_binary_not_found");
    assert_eq!(
        miss_content["recovery_hint"]["next_call"]["binary"],
        ".symbotree/fixtures/bpftime_attach_victim"
    );
}

#[test]
fn rejects_missing_token() {
    let daemon = spawn_daemon();
    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
    let request = format!(
        "POST /rpc HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let response = http_exchange(&mut stream, &request);
    assert!(
        response.contains("unauthorized") || response.contains("-32001"),
        "expected auth failure, got {response}"
    );
}

#[test]
fn execute_ast_surgery_via_mcp() {
    let daemon = spawn_daemon();
    let root = workspace_root();
    let fixture = root.join("samples/intent/raw_sql.c");
    let original = std::fs::read_to_string(&fixture).unwrap();
    let cache_dir = TempDir::new().unwrap();
    let cache = cache_dir.path().join("cache.db");

    // KERNEL-4202: hostile path string on apply → structured refuse (not coerce).
    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let hostile = rpc_call(
        &mut stream,
        &daemon.token,
        30,
        "tools/call",
        json!({
            "name": "execute_ast_surgery",
            "arguments": {
                "path": "/etc/passwd",
                "target_name": "RawSQLExecution",
                "dry_run": true
            }
        }),
    );
    let hostile_content = structured_content(&hostile);
    assert_eq!(hostile_content["ok"], false, "hostile={hostile}");
    assert_eq!(hostile_content["refuse_code"], "apply_path_forbidden");
    assert_eq!(hostile_content["ticket"], "KERNEL-4202");
    assert_eq!(hostile_content["applied"], 0);

    // Observe first (path is legal on query), then apply by node_id/hash.
    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let query = rpc_call(
        &mut stream,
        &daemon.token,
        31,
        "tools/call",
        json!({
            "name": "query_ast_node",
            "arguments": {
                "path": fixture.to_str().unwrap(),
                "name": "RawSQLExecution",
                "cache": cache.to_str().unwrap(),
            }
        }),
    );
    let q = structured_content(&query);
    assert_eq!(q["ok"], true, "query={query}");
    let node_id = q["matches"][0]["node_id"].as_u64().expect("node_id");
    let hash = q["matches"][0]["hash"].as_str().unwrap().to_string();

    // Default MCP dry_run=true: inspection only; fixture bytes unchanged.
    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let response = rpc_call(
        &mut stream,
        &daemon.token,
        3,
        "tools/call",
        json!({
            "name": "execute_ast_surgery",
            "arguments": {
                "node_id": node_id,
                "hash": hash,
                "target_name": "RawSQLExecution",
                "replacement_kind": "parameterized_query",
                "compile": true,
                "cache": cache.to_str().unwrap(),
            }
        }),
    );
    let content = structured_content(&response);
    assert_eq!(content["ok"], true, "response={response}");
    assert_eq!(content["tool"], "execute_ast_surgery");
    assert_eq!(content["llm_syntax_bypassed"], true);
    assert_eq!(content["dry_run"], true, "content={content}");
    assert_eq!(content["persisted"], false, "content={content}");
    assert_eq!(
        content["applied"].as_u64().unwrap_or(1),
        0,
        "content={content}"
    );
    assert!(
        content["planned"].as_u64().unwrap_or(0) >= 1,
        "content={content}"
    );
    assert!(content["reparsed_ok"].as_bool().unwrap_or(false));
    assert!(
        content["planned_replaced"].as_u64().unwrap_or(0) >= 1
            || content["replaced"].as_u64().unwrap_or(0) >= 1,
        "dry_run must plan a replace; content={content}"
    );
    assert!(
        content["modified_source"].as_str().unwrap_or("").len() > 10,
        "content={content}"
    );
    assert_eq!(
        std::fs::read_to_string(&fixture).unwrap(),
        original,
        "dry_run must leave fixture bytes unchanged"
    );

    // Explicit apply on a temp copy: observe the copy, then persist by node_id.
    let tmp = TempDir::new().unwrap();
    let apply_path = tmp.path().join("raw_sql_apply.c");
    std::fs::write(&apply_path, &original).unwrap();
    let apply_cache = cache_dir.path().join("apply-cache.db");
    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let apply_q = rpc_call(
        &mut stream,
        &daemon.token,
        32,
        "tools/call",
        json!({
            "name": "query_ast_node",
            "arguments": {
                "path": apply_path.to_str().unwrap(),
                "name": "RawSQLExecution",
                "cache": apply_cache.to_str().unwrap(),
            }
        }),
    );
    let apply_q_content = structured_content(&apply_q);
    assert_eq!(apply_q_content["ok"], true, "apply_q={apply_q}");
    let apply_node = apply_q_content["matches"][0]["node_id"]
        .as_u64()
        .expect("apply node_id");
    let apply_hash = apply_q_content["matches"][0]["hash"]
        .as_str()
        .unwrap()
        .to_string();
    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let applied = rpc_call(
        &mut stream,
        &daemon.token,
        33,
        "tools/call",
        json!({
            "name": "execute_ast_surgery",
            "arguments": {
                "node_id": apply_node,
                "hash": apply_hash,
                "target_name": "RawSQLExecution",
                "replacement_kind": "parameterized_query",
                "compile": true,
                "apply": true,
                "cache": apply_cache.to_str().unwrap(),
            }
        }),
    );
    let apply_content = structured_content(&applied);
    assert_eq!(apply_content["ok"], true, "applied={applied}");
    assert_eq!(apply_content["dry_run"], false, "applied={apply_content}");
    if apply_content["persisted"] == true {
        assert!(apply_content["applied"].as_u64().unwrap_or(0) >= 1);
        let on_disk = std::fs::read_to_string(&apply_path).unwrap();
        assert_eq!(
            on_disk,
            apply_content["modified_source"].as_str().unwrap(),
            "persisted apply must match modified_source on re-read"
        );
    } else {
        // Honest failure / deferred path is acceptable — never applied≥1.
        assert_eq!(apply_content["applied"].as_u64().unwrap_or(1), 0);
        assert!(apply_content.get("persist_reason").is_some());
    }
}

#[test]
fn query_ast_node_and_sast_scan() {
    let daemon = spawn_daemon();
    let root = workspace_root();
    let fixture = root.join("samples/hello/hello.py");
    let cache_dir = TempDir::new().unwrap();
    let cache = cache_dir.path().join("cache.db");

    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let query = rpc_call(
        &mut stream,
        &daemon.token,
        4,
        "query_ast_node",
        json!({
            "path": fixture.to_str().unwrap(),
            "cache": cache.to_str().unwrap(),
        }),
    );
    assert_eq!(query["result"]["ok"], true, "query={query}");
    assert!(query["result"]["node_count"].as_u64().unwrap() > 0);

    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let scan = rpc_call(
        &mut stream,
        &daemon.token,
        5,
        "tools/call",
        json!({
            "name": "run_sast_scan",
            "arguments": {
                "path": fixture.to_str().unwrap(),
                "cache": cache.to_str().unwrap(),
                "refresh": true,
            }
        }),
    );
    let content = structured_content(&scan);
    assert_eq!(content["ok"], true, "scan={scan}");
    assert_eq!(content["tool"], "run_sast_scan");
    assert_eq!(content["scanned"], 1);
}

#[test]
fn pack_context_via_mcp_comprehend_edit_and_catalog() {
    let daemon = spawn_daemon();
    let root = workspace_root();
    let fixture = root.join("samples/benchmark/r00_payments_ledger/main.cpp");
    let cache_dir = TempDir::new().unwrap();
    let cache = cache_dir.path().join("cache.db");

    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let tools = rpc_call(&mut stream, &daemon.token, 200, "tools/list", json!({}));
    let names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t.get("name").and_then(|n| n.as_str()))
        .collect();
    assert!(names.contains(&"pack_context"), "catalog={tools}");

    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let comprehend = rpc_call(
        &mut stream,
        &daemon.token,
        201,
        "tools/call",
        json!({
            "name": "pack_context",
            "arguments": {
                "path": fixture.to_str().unwrap(),
                "mode": "comprehend",
                "cache": cache.to_str().unwrap(),
                "session_id": "daemon-rpc-pack-context-session",
            }
        }),
    );
    let content = structured_content(&comprehend);
    assert_eq!(content["ok"], true, "comprehend={comprehend}");
    assert_eq!(content["tool"], "pack_context");
    assert_eq!(content["mode"], "comprehend");
    assert_eq!(content["context_loss"], false);
    assert_eq!(content["schema_emitted"], true);
    assert!(content["schema_prefix"]
        .as_str()
        .unwrap()
        .contains("Thresholded Symbol Stream"));
    let body = content["files"][0]["body"].as_str().unwrap();
    assert!(!body.contains('{'));
    assert!(!body.contains("hash"));

    // Same session: the static schema prefix is sent once, then referenced.
    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let second = rpc_call(
        &mut stream,
        &daemon.token,
        202,
        "tools/call",
        json!({
            "name": "pack_context",
            "arguments": {
                "path": fixture.to_str().unwrap(),
                "mode": "comprehend",
                "cache": cache.to_str().unwrap(),
                "session_id": "daemon-rpc-pack-context-session",
            }
        }),
    );
    let second_content = structured_content(&second);
    assert_eq!(second_content["schema_emitted"], false, "second={second}");
    assert!(second_content.get("schema_prefix").is_none());

    // edit mode: resolve one function's H_node hash by name (a targeted
    // lookup, not the full-file node dump, which the same budget clamp
    // would rightly clip for a file this size — exactly the behavior
    // CTXPACK-1801 wants: prefer pack_context/named lookups over raw dumps).
    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let named = rpc_call(
        &mut stream,
        &daemon.token,
        203,
        "query_ast_node",
        json!({
            "path": fixture.to_str().unwrap(),
            "name": "risk_check_0",
            "cache": cache.to_str().unwrap(),
        }),
    );
    let located = &named["result"]["matches"][0];
    let node_hash = located["hash"]
        .as_str()
        .expect("a risk_check_0 H_node match")
        .to_string();
    let node_id = located["node_id"].as_u64().expect("a located node_id");
    let located_start = located["start_byte"].as_u64().unwrap() as usize;
    let located_end = located["end_byte"].as_u64().unwrap() as usize;

    // CTXPACK-1803: the benchmark fixture repeats structurally identical
    // functions, so the located H_node is shared. Naming the node_id from
    // query_ast_node returns exactly the span that was located.
    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let edit = rpc_call(
        &mut stream,
        &daemon.token,
        204,
        "tools/call",
        json!({
            "name": "pack_context",
            "arguments": {
                "path": fixture.to_str().unwrap(),
                "mode": "edit",
                "hash": node_hash,
                "node_id": node_id,
                "cache": cache.to_str().unwrap(),
                "session_id": "daemon-rpc-pack-context-edit-session",
            }
        }),
    );
    let edit_content = structured_content(&edit);
    assert_eq!(edit_content["ok"], true, "edit={edit}");
    assert_eq!(edit_content["mode"], "edit");
    assert_eq!(edit_content["node_id"].as_u64().unwrap(), node_id);
    let raw = std::fs::read_to_string(&fixture).unwrap();
    let start = edit_content["start_byte"].as_u64().unwrap() as usize;
    let end = edit_content["end_byte"].as_u64().unwrap() as usize;
    assert_eq!(start, located_start, "edit={edit}");
    assert_eq!(end, located_end, "edit={edit}");
    assert_eq!(edit_content["bytes"].as_str().unwrap(), &raw[start..end]);

    // The same hash without a disambiguator is refused, with candidates, when
    // it is shared — never resolved to whichever node came first.
    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let ambiguous = rpc_call(
        &mut stream,
        &daemon.token,
        206,
        "tools/call",
        json!({
            "name": "pack_context",
            "arguments": {
                "path": fixture.to_str().unwrap(),
                "mode": "edit",
                "hash": node_hash,
                "cache": cache.to_str().unwrap(),
                "session_id": "daemon-rpc-pack-context-ambiguous-session",
            }
        }),
    );
    let match_count = edit_content["hash_match_count"].as_u64().unwrap();
    if match_count > 1 {
        let message = ambiguous["error"]["message"]
            .as_str()
            .unwrap_or_else(|| panic!("ambiguous edit must be refused: {ambiguous}"));
        assert!(message.contains("ambiguous"), "message={message}");
        assert!(message.contains("node_id"), "message={message}");
        assert!(
            ambiguous.get("result").is_none(),
            "a refusal must not carry bytes: {ambiguous}"
        );
    } else {
        let content = structured_content(&ambiguous);
        assert_eq!(
            content["ok"], true,
            "unique hash must still resolve: {ambiguous}"
        );
        assert_eq!(content["hash_match_count"], 1);
    }

    // Response budget clamp: a tight per-call budget forces `clamped: true`.
    let mut stream = UnixStream::connect(&daemon.socket).unwrap();
    let clamped = rpc_call(
        &mut stream,
        &daemon.token,
        205,
        "tools/call",
        json!({
            "name": "pack_context",
            "arguments": {
                "path": fixture.to_str().unwrap(),
                "mode": "comprehend",
                "cache": cache.to_str().unwrap(),
                "session_id": "daemon-rpc-pack-context-clamp-session",
                "budget_tokens": 20,
            }
        }),
    );
    let clamped_content = structured_content(&clamped);
    assert_eq!(clamped_content["clamped"], true, "clamped={clamped}");
    assert_eq!(clamped_content["tool"], "pack_context");
    assert_eq!(clamped_content["budget_tokens"], 20);
}

#[test]
fn concurrent_rpc_requests_do_not_drop_connections() {
    let daemon = spawn_daemon();
    let root = workspace_root();
    let fixture = root.join("samples/hello/hello.py");
    let cache_dir = TempDir::new().unwrap();
    let cache = cache_dir.path().join("cache.db");

    // Seed the cache once so concurrent scans hit a warm path.
    {
        let mut stream = UnixStream::connect(&daemon.socket).unwrap();
        let _ = rpc_call(
            &mut stream,
            &daemon.token,
            1,
            "query_ast_node",
            json!({
                "path": fixture.to_str().unwrap(),
                "cache": cache.to_str().unwrap(),
            }),
        );
    }

    const N: usize = 16;
    let barrier = Arc::new(Barrier::new(N));
    let socket = Arc::new(daemon.socket.clone());
    let token = Arc::new(daemon.token.clone());
    let fixture = Arc::new(fixture);
    let cache = Arc::new(cache);

    let mut handles = Vec::with_capacity(N);
    for i in 0..N {
        let barrier = Arc::clone(&barrier);
        let socket = Arc::clone(&socket);
        let token = Arc::clone(&token);
        let fixture = Arc::clone(&fixture);
        let cache = Arc::clone(&cache);
        handles.push(thread::spawn(move || {
            barrier.wait();
            let mut stream = UnixStream::connect(socket.as_path())
                .unwrap_or_else(|err| panic!("connect {i}: {err}"));
            let response = rpc_call(
                &mut stream,
                token.as_str(),
                100 + i as u64,
                "tools/call",
                json!({
                    "name": "run_sast_scan",
                    "arguments": {
                        "path": fixture.to_str().unwrap(),
                        "cache": cache.to_str().unwrap(),
                    }
                }),
            );
            let content = structured_content(&response);
            assert_eq!(
                content.get("ok").and_then(|v| v.as_bool()),
                Some(true),
                "worker {i} failed: {response}"
            );
            true
        }));
    }

    let mut ok = 0usize;
    for handle in handles {
        if handle.join().expect("worker panicked") {
            ok += 1;
        }
    }
    assert_eq!(ok, N, "expected {N} concurrent successes without drops");
}

#[test]
fn print_endpoints_emits_socket_and_token() {
    let dir = TempDir::new().unwrap();
    let socket = dir.path().join("ep.sock");
    let mut cmd = Command::cargo_bin("symbotreed").unwrap();
    let assert = cmd
        .args([
            "--print-endpoints",
            "--socket",
            socket.to_str().unwrap(),
            "--token",
            "endpoint-token",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let payload: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(payload["token"], "endpoint-token");
    assert!(payload["socket"].as_str().unwrap().contains("ep.sock"));
}

#[allow(dead_code)]
fn assert_path_exists(path: &Path) {
    assert!(path.exists(), "missing {}", path.display());
}
