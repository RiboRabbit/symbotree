//! CLOUD-1607 / E4: filesystem identity for agent ↔ MCP plane.
//!
//! Every MCP tool reply should declare how path arguments were resolved so
//! agents never pretend a remote plane saw agent-local `/workspace` bytes.
//!
//! Backends (ADR §6):
//! - `local` — daemon OS FS is the agent workspace (co-located / stdio bridge)
//! - `plane_split` — daemon FS is a distinct checkout (sticky/remote); honesty required
//! - `session` — CLOUD-1609 workspace.fs RPC when `SYMBOTREE_WORKSPACE_SESSION` is set
//!
//! Override: `SYMBOTREE_FS_IDENTITY=local|plane_split|session`.
//! Agent marker: `SYMBOTREE_AGENT_WORKSPACE` (absolute path the agent edits).
//! Session: `SYMBOTREE_WORKSPACE_SESSION` activates Option B PathResolver.

use serde::Serialize;
use serde_json::{json, Value};
use std::env;
use std::path::{Path, PathBuf};

/// Normative wire values (ADR §6 / §10).
pub const FS_IDENTITY_LOCAL: &str = "local";
pub const FS_IDENTITY_PLANE_SPLIT: &str = "plane_split";
pub const FS_IDENTITY_SESSION: &str = "session";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FsIdentity {
    Local,
    PlaneSplit,
    Session,
}

impl FsIdentity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Local => FS_IDENTITY_LOCAL,
            Self::PlaneSplit => FS_IDENTITY_PLANE_SPLIT,
            Self::Session => FS_IDENTITY_SESSION,
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "local" => Some(Self::Local),
            "plane_split" | "split" | "plane" => Some(Self::PlaneSplit),
            "session" => Some(Self::Session),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct FsIdentityReport {
    pub fs_identity: FsIdentity,
    /// Redacted daemon process CWD (last two components only).
    pub plane_root_redacted: String,
    /// Redacted agent workspace hint when known.
    pub agent_workspace_redacted: Option<String>,
    /// How the identity was chosen.
    pub detection: &'static str,
}

fn redact_path(path: &Path) -> String {
    let parts: Vec<_> = path
        .components()
        .filter_map(|c| c.as_os_str().to_str())
        .collect();
    match parts.as_slice() {
        [] => "∅".into(),
        [only] => (*only).into(),
        [.., a, b] => format!("…/{a}/{b}"),
    }
}

fn env_path(key: &str) -> Option<PathBuf> {
    let raw = env::var(key).ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(PathBuf::from(trimmed))
}

fn paths_equal(a: &Path, b: &Path) -> bool {
    if let (Ok(ca), Ok(cb)) = (a.canonicalize(), b.canonicalize()) {
        return ca == cb;
    }
    a == b
}

/// Detect FS identity for this daemon process.
///
/// Order:
/// 1. Explicit `SYMBOTREE_FS_IDENTITY`
/// 2. `SYMBOTREE_WORKSPACE_SESSION` set → `session` (CLOUD-1609 Option B)
/// 3. `SYMBOTREE_AGENT_WORKSPACE` equals process CWD → `local`
/// 4. CWD looks like Cursor Cloud `/workspace` → `local`
/// 5. Else → `plane_split` (honest default for sticky/remote)
pub fn detect_fs_identity() -> FsIdentityReport {
    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let plane_root_redacted = redact_path(&cwd);
    let agent_ws =
        env_path("SYMBOTREE_AGENT_WORKSPACE").or_else(|| env_path("SYMBOTREE_WORKSPACE"));
    let agent_workspace_redacted = agent_ws.as_ref().map(|p| redact_path(p));

    // Avoid naming the binding `raw`: `&raw` is a Rust 2024 raw-borrow form and
    // tree-sitter-rust emits an ERROR node on `&raw` (BOOTSTRAP-701 host_parse).
    if let Ok(override_val) = env::var("SYMBOTREE_FS_IDENTITY") {
        if let Some(id) = FsIdentity::parse(&override_val) {
            return FsIdentityReport {
                fs_identity: id,
                plane_root_redacted,
                agent_workspace_redacted,
                detection: "env_override",
            };
        }
    }

    // CLOUD-1609: session FS-RPC is explicit honesty — never pretend-local.
    if crate::workspace_fs::session_active() {
        return FsIdentityReport {
            fs_identity: FsIdentity::Session,
            plane_root_redacted,
            agent_workspace_redacted,
            detection: "workspace_session",
        };
    }

    if let Some(agent) = agent_ws.as_ref() {
        if paths_equal(&cwd, agent) {
            return FsIdentityReport {
                fs_identity: FsIdentity::Local,
                plane_root_redacted,
                agent_workspace_redacted,
                detection: "agent_workspace_matches_cwd",
            };
        }
    }

    // Cursor Cloud Agents use `/workspace` as the checkout root.
    let looks_like_cursor_workspace = cwd
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n == "workspace")
        && cwd
            .parent()
            .is_some_and(|p| p == Path::new("/") || p.as_os_str().is_empty());
    if cwd == Path::new("/workspace") || looks_like_cursor_workspace {
        return FsIdentityReport {
            fs_identity: FsIdentity::Local,
            plane_root_redacted,
            agent_workspace_redacted,
            detection: "cursor_workspace_cwd",
        };
    }

    FsIdentityReport {
        fs_identity: FsIdentity::PlaneSplit,
        plane_root_redacted,
        agent_workspace_redacted,
        detection: "default_plane_split",
    }
}

/// Stamp `fs_identity` (+ redacted roots) onto an MCP tool reply object.
///
/// No-op for non-objects. Does not overwrite an existing `fs_identity` key
/// (callers / tests may set it explicitly).
///
/// When a session PathResolver read used plane-checkout fallback (or a staged
/// hit), also stamps `bytes_source` once from the thread-local note — never
/// overwrites an explicit caller value.
pub fn attach_fs_identity(payload: &mut Value) {
    let Some(obj) = payload.as_object_mut() else {
        return;
    };
    if !obj.contains_key("fs_identity") {
        let report = detect_fs_identity();
        obj.insert("fs_identity".into(), json!(report.fs_identity.as_str()));
        obj.insert(
            "plane_root_redacted".into(),
            json!(report.plane_root_redacted),
        );
        if let Some(agent) = report.agent_workspace_redacted {
            obj.insert("agent_workspace_redacted".into(), json!(agent));
        }
        obj.insert("fs_identity_detection".into(), json!(report.detection));
    }
    if !obj.contains_key("bytes_source") {
        if let Some(src) = crate::workspace_fs::take_last_bytes_source() {
            obj.insert("bytes_source".into(), json!(src.as_str()));
        }
    }
}

/// Convenience: attach identity and return owned value.
pub fn with_fs_identity(mut payload: Value) -> Value {
    attach_fs_identity(&mut payload);
    payload
}

/// CLOUD-1611 R11: strip `root` prefixes from every string in a JSON DAG so
/// MCP replies never leak plane absolute paths (e.g. `/home/runner/work/...`).
///
/// Full-string paths under `root` become repo-relative; embedded absolute
/// prefixes inside prose (`detail`, stage messages) are rewritten in place.
pub fn relativize_paths_in_json(value: &mut Value, root: &Path) {
    let root = match root.canonicalize() {
        Ok(c) => c,
        Err(_) => root.to_path_buf(),
    };
    let prefixes = path_redact_prefixes(&root);
    relativize_paths_in_json_with(&prefixes, value);
}

fn path_redact_prefixes(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let root_s = root.to_string_lossy().trim_end_matches('/').to_string();
    if !root_s.is_empty() {
        out.push(root_s);
    }
    // Common CI plane layout even when canonicalize differs slightly.
    out.push("/home/runner/work".into());
    out.sort_by_key(|s| std::cmp::Reverse(s.len()));
    out.dedup();
    out
}

fn relativize_paths_in_json_with(prefixes: &[String], value: &mut Value) {
    match value {
        Value::Object(map) => {
            for v in map.values_mut() {
                relativize_paths_in_json_with(prefixes, v);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                relativize_paths_in_json_with(prefixes, v);
            }
        }
        Value::String(s) => {
            *s = redact_path_prefixes(prefixes, s);
        }
        _ => {}
    }
}

fn redact_path_prefixes(prefixes: &[String], input: &str) -> String {
    let mut out = input.to_string();
    for prefix in prefixes {
        if out == *prefix {
            out = ".".into();
            continue;
        }
        let with_slash = format!("{prefix}/");
        while let Some(idx) = out.find(&with_slash) {
            out.replace_range(idx..idx + with_slash.len(), "");
        }
        if out.starts_with(prefix) && out.len() == prefix.len() {
            out = ".".into();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// Env mutation is process-global; serialize tests that touch it.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn parse_wire_values() {
        assert_eq!(FsIdentity::parse("local"), Some(FsIdentity::Local));
        assert_eq!(
            FsIdentity::parse("plane_split"),
            Some(FsIdentity::PlaneSplit)
        );
        assert_eq!(FsIdentity::parse("session"), Some(FsIdentity::Session));
        assert_eq!(FsIdentity::parse("nope"), None);
    }

    #[test]
    fn redact_keeps_tail() {
        let p = Path::new("/home/runner/work/tinf/tinf/work");
        assert_eq!(redact_path(p), "…/tinf/work");
    }

    #[test]
    fn attach_does_not_overwrite() {
        let mut v = json!({"ok": true, "fs_identity": "session"});
        attach_fs_identity(&mut v);
        assert_eq!(v["fs_identity"], "session");
    }

    #[test]
    fn env_override_local() {
        let _g = ENV_LOCK.lock().unwrap();
        env::set_var("SYMBOTREE_FS_IDENTITY", "local");
        let report = detect_fs_identity();
        env::remove_var("SYMBOTREE_FS_IDENTITY");
        assert_eq!(report.fs_identity, FsIdentity::Local);
        assert_eq!(report.detection, "env_override");
    }

    #[test]
    fn env_override_plane_split() {
        let _g = ENV_LOCK.lock().unwrap();
        env::set_var("SYMBOTREE_FS_IDENTITY", "plane_split");
        let report = detect_fs_identity();
        env::remove_var("SYMBOTREE_FS_IDENTITY");
        assert_eq!(report.fs_identity, FsIdentity::PlaneSplit);
    }

    #[test]
    fn with_fs_identity_stamps_object() {
        let _g = ENV_LOCK.lock().unwrap();
        env::set_var("SYMBOTREE_FS_IDENTITY", "plane_split");
        let v = with_fs_identity(json!({"ok": true, "tool": "pack_context"}));
        env::remove_var("SYMBOTREE_FS_IDENTITY");
        assert_eq!(v["fs_identity"], "plane_split");
        assert!(v.get("plane_root_redacted").is_some());
        assert_eq!(v["fs_identity_detection"], "env_override");
    }

    #[test]
    fn workspace_session_activates_session_identity() {
        let _g = ENV_LOCK.lock().unwrap();
        env::remove_var("SYMBOTREE_FS_IDENTITY");
        env::set_var("SYMBOTREE_WORKSPACE_SESSION", "sess-cloud-1609");
        let report = detect_fs_identity();
        env::remove_var("SYMBOTREE_WORKSPACE_SESSION");
        assert_eq!(report.fs_identity, FsIdentity::Session);
        assert_eq!(report.detection, "workspace_session");
    }

    #[test]
    fn relativize_strips_runner_work_and_root_prefixes() {
        let root = PathBuf::from("/home/runner/work/tinf/tinf/work");
        let mut v = json!({
            "status_path": ".symbotree/promote-status.json",
            "detail": "plan at /home/runner/work/tinf/tinf/work/.symbotree/sandbox/plan.json",
            "pr_artifact_path": "/home/runner/work/tinf/tinf/work/.symbotree/sandbox/plan.json",
            "nested": {
                "artifact_path": "/home/runner/work/tinf/tinf/work/.symbotree/heal/out.c",
                "queue_path": "/home/runner/work/tinf/tinf/work/.symbotree/heal-queue.json"
            }
        });
        relativize_paths_in_json(&mut v, &root);
        let s = v.to_string();
        assert!(
            !s.contains("/home/runner/work/"),
            "leaked absolute plane path: {s}"
        );
        assert_eq!(
            v["pr_artifact_path"].as_str().unwrap(),
            ".symbotree/sandbox/plan.json"
        );
        assert!(v["detail"]
            .as_str()
            .unwrap()
            .contains(".symbotree/sandbox/plan.json"));
    }
}
