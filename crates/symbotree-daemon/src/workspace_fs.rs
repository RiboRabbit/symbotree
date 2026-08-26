//! CLOUD-1609 — Workspace FS session protocol + PathResolver (Option B).
//!
//! When `SYMBOTREE_WORKSPACE_SESSION` is set, path opens for MCP tools resolve
//! through an in-daemon session mirror populated by
//! `workspace.fs.{stat,read,write,list}` RPCs from `cursor_remote_mcp.py`
//! (agent `/workspace` bytes), instead of the plane's distinct checkout.
//!
//! Cloud Agents / bare HTTP MCP often enable session on the daemon without a
//! staging bridge. Reads then prefer staged bytes, and — unless
//! `SYMBOTREE_SESSION_PLANE_FALLBACK=0` — fall back to the plane checkout with
//! an honest `bytes_source=plane_checkout` stamp (never pretend-local).
//!
//! Write allowlist (plane-initiated → agent): `.symbotree/**`, `artifacts/**`.
//! Hard deny: `crates/**`, `agents/**`, `.git/**` unless `admitted_surgery`.
//! Byte budgets on **chunked** `workspace.fs.read` / stage / write align with the
//! platform response clamp (8000 tokens × ~4 bytes ≈ 32KB). AST tools use
//! [`PathResolver::read_full`] / [`PathResolver::read_text`] and must never
//! silently truncate plane-checkout source (COGARCH-3524 / LIVE-0001).

use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::cell::Cell;
use std::collections::HashMap;
use std::env;
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

/// Env flag that activates the session PathResolver + `fs_identity=session`.
pub const ENV_WORKSPACE_SESSION: &str = "SYMBOTREE_WORKSPACE_SESSION";

/// Opt out of plane-checkout fallback on session cache miss (`0`/`false`/`off`).
/// Default: fallback **enabled** so Cloud Agents without a staging bridge can
/// still comprehend/query against the plane checkout (honestly stamped).
pub const ENV_SESSION_PLANE_FALLBACK: &str = "SYMBOTREE_SESSION_PLANE_FALLBACK";

/// Where the last PathResolver read obtained bytes (thread-local; for MCP stamps).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BytesSource {
    /// Session mirror hit (bridge staged agent bytes).
    SessionStaged,
    /// Session miss → plane OS checkout under workspace_root.
    PlaneCheckout,
    /// Session inactive; plain OS read.
    OsDirect,
}

impl BytesSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SessionStaged => "session_staged",
            Self::PlaneCheckout => "plane_checkout",
            Self::OsDirect => "os_direct",
        }
    }
}

thread_local! {
    static LAST_BYTES_SOURCE: Cell<Option<BytesSource>> = const { Cell::new(None) };
}

/// Record the source of the most recent resolver read on this thread.
pub fn note_bytes_source(source: BytesSource) {
    LAST_BYTES_SOURCE.with(|c| c.set(Some(source)));
}

/// Take (and clear) the last noted bytes source, if any.
pub fn take_last_bytes_source() -> Option<BytesSource> {
    LAST_BYTES_SOURCE.with(|c| c.take())
}

fn plane_fallback_enabled() -> bool {
    match env::var(ENV_SESSION_PLANE_FALLBACK) {
        Ok(v) => {
            let t = v.trim().to_ascii_lowercase();
            !(t == "0" || t == "false" || t == "off" || t == "no")
        }
        Err(_) => true,
    }
}

/// Aligned with `platform::DEFAULT_RESPONSE_BUDGET_TOKENS` (8000) × ~4 bytes/token.
pub const DEFAULT_FS_BYTE_BUDGET: usize = 32_000;

/// Max bytes per `workspace.fs.read` / staged content.
pub fn max_fs_bytes() -> usize {
    DEFAULT_FS_BYTE_BUDGET
}

/// Max directory entries returned by a single `workspace.fs.list`.
pub const MAX_LIST_ENTRIES: usize = 256;

const WRITE_ALLOW_PREFIXES: &[&str] = &[".symbotree/", "artifacts/"];
const WRITE_DENY_PREFIXES: &[&str] = &["crates/", "agents/", ".git/"];
const READ_DENY_PREFIXES: &[&str] = &[".git/", "target/"];

#[derive(Debug, Clone)]
pub struct FsError {
    pub message: String,
    pub code: i64,
}

impl FsError {
    pub fn new(code: i64, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn to_rpc_error(&self) -> Value {
        json!({ "code": self.code, "message": self.message })
    }
}

impl std::fmt::Display for FsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for FsError {}

#[derive(Debug, Clone, Serialize)]
pub struct FsStat {
    pub path: String,
    pub exists: bool,
    pub is_dir: bool,
    pub size: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mtime_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    /// CLOUD-1611 R7: session apply also wrote the plane OS checkout (allowlisted).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plane_persisted: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FsListEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
}

#[derive(Debug, Clone)]
struct SessionFile {
    is_dir: bool,
    bytes: Vec<u8>,
    mtime_ms: u64,
}

#[derive(Debug, Default)]
struct SessionStore {
    /// Repo-relative path → staged / written content.
    files: HashMap<String, SessionFile>,
    /// Plane-initiated writes waiting for the agent bridge to apply.
    pending_writes: Vec<(String, Vec<u8>)>,
}

fn global_sessions() -> &'static Mutex<HashMap<String, SessionStore>> {
    static SESSIONS: OnceLock<Mutex<HashMap<String, SessionStore>>> = OnceLock::new();
    SESSIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Active session id from the environment, if any.
pub fn session_id_from_env() -> Option<String> {
    let raw = env::var(ENV_WORKSPACE_SESSION).ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.to_string())
}

pub fn session_active() -> bool {
    session_id_from_env().is_some()
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn workspace_root() -> PathBuf {
    env::var("SYMBOTREE_AGENT_WORKSPACE")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            env::var("SYMBOTREE_WORKSPACE")
                .ok()
                .filter(|s| !s.trim().is_empty())
        })
        .map(PathBuf::from)
        .unwrap_or_else(|| env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

/// Normalize a tool path to a repo-relative POSIX-ish key (no leading `./`).
pub fn rewrite_path(path: &str) -> Result<String, FsError> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(FsError::new(-32041, "empty path"));
    }
    let raw = Path::new(trimmed);
    if raw.is_absolute() {
        let root = workspace_root();
        let rel = raw.strip_prefix(&root).map_err(|_| {
            FsError::new(
                -32042,
                format!("absolute path escapes workspace root: {}", root.display()),
            )
        })?;
        return rewrite_path(&rel.to_string_lossy());
    }
    let mut out = PathBuf::new();
    for comp in raw.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    return Err(FsError::new(-32042, "path escapes workspace via .."));
                }
            }
            Component::Normal(s) => out.push(s),
            Component::RootDir | Component::Prefix(_) => {
                return Err(FsError::new(-32042, "unexpected path component"));
            }
        }
    }
    let key = out
        .components()
        .filter_map(|c| c.as_os_str().to_str())
        .collect::<Vec<_>>()
        .join("/");
    if key.is_empty() {
        return Err(FsError::new(-32041, "path resolves to workspace root"));
    }
    Ok(key)
}

fn starts_with_prefix(path: &str, prefix: &str) -> bool {
    path == prefix.trim_end_matches('/') || path.starts_with(prefix)
}

/// Read denylist (DoS / secrets): `.git/**`, `target/**`.
pub fn read_allowed(path: &str) -> Result<(), FsError> {
    for deny in READ_DENY_PREFIXES {
        if starts_with_prefix(path, deny) {
            return Err(FsError::new(
                -32043,
                format!("read denied for prefix {deny}: {path}"),
            ));
        }
    }
    Ok(())
}

/// Write allowlist for plane-initiated session writes.
pub fn write_allowed(path: &str, admitted_surgery: bool) -> Result<(), FsError> {
    for deny in WRITE_DENY_PREFIXES {
        if starts_with_prefix(path, deny) {
            if admitted_surgery {
                // Admitted surgery may touch crates/, but never .git/ or agents/.
                if *deny == "crates/" {
                    return Ok(());
                }
            }
            return Err(FsError::new(
                -32044,
                format!("write denied for prefix {deny}: {path}"),
            ));
        }
    }
    if WRITE_ALLOW_PREFIXES
        .iter()
        .any(|p| starts_with_prefix(path, p))
    {
        return Ok(());
    }
    Err(FsError::new(
        -32044,
        format!("write outside allowlist (.symbotree/**, artifacts/**): {path}"),
    ))
}

fn refuse_whole_tree_list(prefix: &str) -> Result<(), FsError> {
    let t = prefix.trim().trim_end_matches('/');
    if t.is_empty() || t == "." || t == "/" || t == "*" {
        return Err(FsError::new(
            -32045,
            "workspace.fs.list refuses whole-tree listings; pass a subdirectory prefix",
        ));
    }
    Ok(())
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

fn with_session<R>(
    session_id: &str,
    f: impl FnOnce(&mut SessionStore) -> Result<R, FsError>,
) -> Result<R, FsError> {
    let mut guard = global_sessions()
        .lock()
        .map_err(|_| FsError::new(-32046, "session store lock poisoned"))?;
    let store = guard.entry(session_id.to_string()).or_default();
    f(store)
}

/// PathResolver — session mirror when active, else OS filesystem.
#[derive(Debug, Clone)]
pub struct PathResolver {
    pub session_id: Option<String>,
    pub workspace_root: PathBuf,
}

impl PathResolver {
    pub fn from_env() -> Self {
        Self {
            session_id: session_id_from_env(),
            workspace_root: workspace_root(),
        }
    }

    pub fn is_session(&self) -> bool {
        self.session_id.is_some()
    }

    pub fn resolve_key(&self, path: &str) -> Result<String, FsError> {
        rewrite_path(path)
    }

    pub fn os_path(&self, key: &str) -> PathBuf {
        self.workspace_root.join(key)
    }

    pub fn stat(&self, path: &str) -> Result<FsStat, FsError> {
        let key = self.resolve_key(path)?;
        read_allowed(&key)?;
        if let Some(sid) = &self.session_id {
            return with_session(sid, |store| match store.files.get(&key) {
                Some(file) => Ok(FsStat {
                    path: key.clone(),
                    exists: true,
                    is_dir: file.is_dir,
                    size: file.bytes.len() as u64,
                    mtime_ms: Some(file.mtime_ms),
                    sha256: if file.is_dir {
                        None
                    } else {
                        Some(sha256_hex(&file.bytes))
                    },
                    plane_persisted: None,
                }),
                None => Ok(FsStat {
                    path: key,
                    exists: false,
                    is_dir: false,
                    size: 0,
                    mtime_ms: None,
                    sha256: None,
                    plane_persisted: None,
                }),
            });
        }
        let os = self.os_path(&key);
        if !os.exists() {
            return Ok(FsStat {
                path: key,
                exists: false,
                is_dir: false,
                size: 0,
                mtime_ms: None,
                sha256: None,
                plane_persisted: None,
            });
        }
        let meta = std::fs::metadata(&os).map_err(|e| FsError::new(-32047, e.to_string()))?;
        let is_dir = meta.is_dir();
        let size = if is_dir { 0 } else { meta.len() };
        let mtime_ms = meta.modified().ok().and_then(|t| {
            t.duration_since(UNIX_EPOCH)
                .ok()
                .map(|d| d.as_millis() as u64)
        });
        let sha256 = if is_dir {
            None
        } else {
            let bytes = std::fs::read(&os).map_err(|e| FsError::new(-32047, e.to_string()))?;
            if bytes.len() > max_fs_bytes() {
                None
            } else {
                Some(sha256_hex(&bytes))
            }
        };
        Ok(FsStat {
            path: key,
            exists: true,
            is_dir,
            size,
            mtime_ms,
            sha256,
            plane_persisted: None,
        })
    }

    pub fn read(
        &self,
        path: &str,
        offset: u64,
        max_len: Option<usize>,
    ) -> Result<Vec<u8>, FsError> {
        // Chunked `workspace.fs.read` RPC path: honor DEFAULT_FS_BYTE_BUDGET.
        // AST tools must use [`Self::read_full`] / [`Self::read_text`] — never
        // this budgeted slice — so files >32KB do not silently become ERROR ASTs
        // (COGARCH-3524 / LIVE-0001).
        let key = self.resolve_key(path)?;
        read_allowed(&key)?;
        let budget = max_len.unwrap_or_else(max_fs_bytes).min(max_fs_bytes());
        if let Some(sid) = &self.session_id {
            let staged = with_session(sid, |store| match store.files.get(&key) {
                Some(file) if file.is_dir => {
                    Err(FsError::new(-32049, format!("is a directory: {key}")))
                }
                Some(file) => {
                    let start = (offset as usize).min(file.bytes.len());
                    let end = (start + budget).min(file.bytes.len());
                    Ok(Some(file.bytes[start..end].to_vec()))
                }
                None => Ok(None),
            })?;
            if let Some(bytes) = staged {
                note_bytes_source(BytesSource::SessionStaged);
                return Ok(bytes);
            }
            // Session miss: prefer plane checkout when fallback is enabled
            // (Cloud Agent / bare-HTTP clients without workspace.fs staging).
            if plane_fallback_enabled() {
                let os = self.os_path(&key);
                if os.is_file() {
                    let bytes = std::fs::read(&os)
                        .map_err(|e| FsError::new(-32047, format!("reading {key}: {e}")))?;
                    let start = (offset as usize).min(bytes.len());
                    let end = (start + budget).min(bytes.len());
                    note_bytes_source(BytesSource::PlaneCheckout);
                    return Ok(bytes[start..end].to_vec());
                }
                if os.is_dir() {
                    return Err(FsError::new(-32049, format!("is a directory: {key}")));
                }
            }
            return Err(FsError::new(
                -32048,
                format!(
                    "session cache miss: path={key} \
                     allowlist=[.symbotree/**,artifacts/**] \
                     hint=\"stage with workspace.fs.read then apply; samples/** always denied on session plane\""
                ),
            ));
        }
        let bytes = std::fs::read(self.os_path(&key))
            .map_err(|e| FsError::new(-32047, format!("reading {key}: {e}")))?;
        let start = (offset as usize).min(bytes.len());
        let end = (start + budget).min(bytes.len());
        note_bytes_source(BytesSource::OsDirect);
        Ok(bytes[start..end].to_vec())
    }

    /// Full-file read for AST / surgery / pack_context (COGARCH-3524 LIVE-0001).
    ///
    /// Unlike [`Self::read`], this never applies `DEFAULT_FS_BYTE_BUDGET` to
    /// plane-checkout or OS-direct bytes. Session-staged content is returned in
    /// full (stage admission already enforces the RPC budget).
    ///
    /// Complexity: \(O(B)\) in file bytes \(B\). The chunked RPC path stays
    /// \(O(\min(B, \mathrm{budget}))\).
    pub fn read_full(&self, path: &str) -> Result<Vec<u8>, FsError> {
        let key = self.resolve_key(path)?;
        read_allowed(&key)?;
        if let Some(sid) = &self.session_id {
            let staged = with_session(sid, |store| match store.files.get(&key) {
                Some(file) if file.is_dir => {
                    Err(FsError::new(-32049, format!("is a directory: {key}")))
                }
                Some(file) => Ok(Some(file.bytes.clone())),
                None => Ok(None),
            })?;
            if let Some(bytes) = staged {
                note_bytes_source(BytesSource::SessionStaged);
                return Ok(bytes);
            }
            if plane_fallback_enabled() {
                let os = self.os_path(&key);
                if os.is_file() {
                    let bytes = std::fs::read(&os)
                        .map_err(|e| FsError::new(-32047, format!("reading {key}: {e}")))?;
                    note_bytes_source(BytesSource::PlaneCheckout);
                    return Ok(bytes);
                }
                if os.is_dir() {
                    return Err(FsError::new(-32049, format!("is a directory: {key}")));
                }
            }
            return Err(FsError::new(
                -32048,
                format!(
                    "session cache miss: path={key} \
                     allowlist=[.symbotree/**,artifacts/**] \
                     hint=\"stage with workspace.fs.read then apply; samples/** always denied on session plane\""
                ),
            ));
        }
        let bytes = std::fs::read(self.os_path(&key))
            .map_err(|e| FsError::new(-32047, format!("reading {key}: {e}")))?;
        note_bytes_source(BytesSource::OsDirect);
        Ok(bytes)
    }

    /// UTF-8 full-file read used by MCP AST tools (`query_ast_node`,
    /// `pack_context`, surgery, SAST). Must not silently truncate.
    pub fn read_text(&self, path: &str) -> Result<String, FsError> {
        let bytes = self.read_full(path)?;
        String::from_utf8(bytes)
            .map_err(|e| FsError::new(-32050, format!("utf-8 decode for {path}: {e}")))
    }

    /// Stage agent bytes into the session cache (bridge → daemon). Not a
    /// plane-initiated write; does not enqueue pending agent apply.
    pub fn stage_bytes(&self, path: &str, bytes: Vec<u8>, is_dir: bool) -> Result<FsStat, FsError> {
        let sid = self
            .session_id
            .as_deref()
            .ok_or_else(|| FsError::new(-32051, "SYMBOTREE_WORKSPACE_SESSION not set"))?;
        let key = self.resolve_key(path)?;
        read_allowed(&key)?;
        if !is_dir && bytes.len() > max_fs_bytes() {
            return Err(FsError::new(
                -32052,
                format!("content exceeds byte budget {} for {key}", max_fs_bytes()),
            ));
        }
        let mtime_ms = now_ms();
        with_session(sid, |store| {
            store.files.insert(
                key.clone(),
                SessionFile {
                    is_dir,
                    bytes: if is_dir { Vec::new() } else { bytes.clone() },
                    mtime_ms,
                },
            );
            Ok(FsStat {
                path: key,
                exists: true,
                is_dir,
                size: if is_dir { 0 } else { bytes.len() as u64 },
                mtime_ms: Some(mtime_ms),
                sha256: if is_dir {
                    None
                } else {
                    Some(sha256_hex(&bytes))
                },
                plane_persisted: None,
            })
        })
    }

    /// Plane-initiated write: allowlist + session pending for agent apply.
    ///
    /// CLOUD-1611 R7: when session mode + plane fallback are on **and** the
    /// path is under the write allowlist (`.symbotree/**`, `artifacts/**`),
    /// also mirror bytes to the plane OS checkout. That makes fixture
    /// dry-run→apply durable on the plane without requiring `workspace.fs`
    /// staging. Admitted surgery into `crates/` stays session-pending only.
    pub fn write_bytes(
        &self,
        path: &str,
        bytes: &[u8],
        admitted_surgery: bool,
    ) -> Result<FsStat, FsError> {
        let key = self.resolve_key(path)?;
        write_allowed(&key, admitted_surgery)?;
        if bytes.len() > max_fs_bytes() {
            return Err(FsError::new(
                -32052,
                format!("write exceeds byte budget {} for {key}", max_fs_bytes()),
            ));
        }
        if let Some(sid) = &self.session_id {
            let allowlisted = WRITE_ALLOW_PREFIXES
                .iter()
                .any(|p| starts_with_prefix(&key, p));
            // Mirror before session insert so a failed OS write does not leave
            // a half-applied "durable" stamp.
            let plane_persisted = if allowlisted && plane_fallback_enabled() {
                let os = self.os_path(&key);
                if let Some(parent) = os.parent() {
                    std::fs::create_dir_all(parent)
                        .map_err(|e| FsError::new(-32047, format!("mkdir: {e}")))?;
                }
                std::fs::write(&os, bytes)
                    .map_err(|e| FsError::new(-32047, format!("plane mirror write: {e}")))?;
                Some(true)
            } else {
                Some(false)
            };
            let mtime_ms = now_ms();
            return with_session(sid, |store| {
                store.files.insert(
                    key.clone(),
                    SessionFile {
                        is_dir: false,
                        bytes: bytes.to_vec(),
                        mtime_ms,
                    },
                );
                store.pending_writes.push((key.clone(), bytes.to_vec()));
                Ok(FsStat {
                    path: key,
                    exists: true,
                    is_dir: false,
                    size: bytes.len() as u64,
                    mtime_ms: Some(mtime_ms),
                    sha256: Some(sha256_hex(bytes)),
                    plane_persisted,
                })
            });
        }
        let os = self.os_path(&key);
        if let Some(parent) = os.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| FsError::new(-32047, format!("mkdir: {e}")))?;
        }
        std::fs::write(&os, bytes).map_err(|e| FsError::new(-32047, format!("write: {e}")))?;
        let mut st = self.stat(&key)?;
        st.plane_persisted = Some(true);
        Ok(st)
    }

    pub fn list(&self, prefix: &str) -> Result<Vec<FsListEntry>, FsError> {
        refuse_whole_tree_list(prefix)?;
        let key = self.resolve_key(prefix)?;
        read_allowed(&key)?;
        if let Some(sid) = &self.session_id {
            return with_session(sid, |store| {
                let mut entries = Vec::new();
                let prefix_slash = format!("{key}/");
                for (path, file) in &store.files {
                    let under = path == &key
                        || path.starts_with(&prefix_slash)
                        || (file.is_dir && path.starts_with(&key));
                    if !under {
                        continue;
                    }
                    // Immediate children only when listing a directory key.
                    let rest = if path == &key {
                        continue; // skip the dir itself
                    } else if let Some(stripped) = path.strip_prefix(&prefix_slash) {
                        stripped
                    } else {
                        continue;
                    };
                    if rest.contains('/') {
                        // deeper — expose only first segment as dir entry
                        let name = rest.split('/').next().unwrap_or(rest);
                        let child = format!("{key}/{name}");
                        if entries.iter().any(|e: &FsListEntry| e.path == child) {
                            continue;
                        }
                        entries.push(FsListEntry {
                            name: name.to_string(),
                            path: child,
                            is_dir: true,
                            size: 0,
                        });
                    } else {
                        entries.push(FsListEntry {
                            name: rest.to_string(),
                            path: path.clone(),
                            is_dir: file.is_dir,
                            size: file.bytes.len() as u64,
                        });
                    }
                    if entries.len() >= MAX_LIST_ENTRIES {
                        break;
                    }
                }
                entries.sort_by(|a, b| a.path.cmp(&b.path));
                Ok(entries)
            });
        }
        let os = self.os_path(&key);
        let meta = std::fs::metadata(&os).map_err(|e| FsError::new(-32047, e.to_string()))?;
        if !meta.is_dir() {
            return Err(FsError::new(-32049, format!("not a directory: {key}")));
        }
        let mut entries = Vec::new();
        for ent in std::fs::read_dir(&os).map_err(|e| FsError::new(-32047, e.to_string()))? {
            let ent = ent.map_err(|e| FsError::new(-32047, e.to_string()))?;
            let name = ent.file_name().to_string_lossy().into_owned();
            let child_key = format!("{key}/{name}");
            let file_type = ent
                .file_type()
                .map_err(|e| FsError::new(-32047, e.to_string()))?;
            let size = if file_type.is_file() {
                ent.metadata().map(|m| m.len()).unwrap_or(0)
            } else {
                0
            };
            entries.push(FsListEntry {
                name,
                path: child_key,
                is_dir: file_type.is_dir(),
                size,
            });
            if entries.len() >= MAX_LIST_ENTRIES {
                break;
            }
        }
        entries.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(entries)
    }

    pub fn drain_pending_writes(&self) -> Result<Vec<(String, Vec<u8>)>, FsError> {
        let sid = self
            .session_id
            .as_deref()
            .ok_or_else(|| FsError::new(-32051, "SYMBOTREE_WORKSPACE_SESSION not set"))?;
        with_session(sid, |store| Ok(std::mem::take(&mut store.pending_writes)))
    }

    pub fn pending_write_count(&self) -> usize {
        let Some(sid) = &self.session_id else {
            return 0;
        };
        with_session(sid, |store| Ok(store.pending_writes.len())).unwrap_or(0)
    }

    /// After a plane-local persist, mirror bytes into session pending so the
    /// agent bridge can apply them under the write allowlist.
    pub fn mirror_plane_file_to_pending(&self, path: &str) -> Result<(), FsError> {
        if self.session_id.is_none() {
            return Ok(());
        }
        let key = self.resolve_key(path)?;
        write_allowed(&key, false)?;
        let os = PathBuf::from(path);
        let os = if os.is_absolute() {
            os
        } else {
            // Prefer plane CWD relative path as written by heal ingest.
            env::current_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .join(&key)
        };
        if !os.is_file() {
            return Ok(());
        }
        let bytes = std::fs::read(&os).map_err(|e| FsError::new(-32047, e.to_string()))?;
        if bytes.len() > max_fs_bytes() {
            return Err(FsError::new(
                -32052,
                format!("mirror exceeds byte budget for {key}"),
            ));
        }
        let _ = self.write_bytes(&key, &bytes, false)?;
        Ok(())
    }
}

fn decode_content(params: &Value) -> Result<Vec<u8>, FsError> {
    if let Some(b64) = params.get("content_b64").and_then(|v| v.as_str()) {
        return decode_b64(b64);
    }
    if let Some(text) = params.get("content").and_then(|v| v.as_str()) {
        return Ok(text.as_bytes().to_vec());
    }
    if let Some(arr) = params.get("content_bytes").and_then(|v| v.as_array()) {
        let mut out = Vec::with_capacity(arr.len());
        for v in arr {
            let n = v.as_u64().ok_or_else(|| {
                FsError::new(-32053, "content_bytes entries must be integers 0..=255")
            })?;
            if n > 255 {
                return Err(FsError::new(-32053, "content_bytes out of range"));
            }
            out.push(n as u8);
        }
        return Ok(out);
    }
    Err(FsError::new(
        -32053,
        "missing content / content_b64 / content_bytes",
    ))
}

fn decode_b64(input: &str) -> Result<Vec<u8>, FsError> {
    // Hand-rolled base64 decode to avoid a new crate dependency.
    fn val(c: u8) -> Result<u8, FsError> {
        match c {
            b'A'..=b'Z' => Ok(c - b'A'),
            b'a'..=b'z' => Ok(c - b'a' + 26),
            b'0'..=b'9' => Ok(c - b'0' + 52),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err(FsError::new(-32053, "invalid base64")),
        }
    }
    let cleaned: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if !cleaned.len().is_multiple_of(4) {
        return Err(FsError::new(-32053, "invalid base64 length"));
    }
    let mut out = Vec::with_capacity(cleaned.len() / 4 * 3);
    for chunk in cleaned.as_chunks::<4>().0 {
        let (a, b, c, d) = (chunk[0], chunk[1], chunk[2], chunk[3]);
        let n0 = val(a)?;
        let n1 = val(b)?;
        let n2 = if c == b'=' { 0 } else { val(c)? };
        let n3 = if d == b'=' { 0 } else { val(d)? };
        let triple = ((n0 as u32) << 18) | ((n1 as u32) << 12) | ((n2 as u32) << 6) | (n3 as u32);
        out.push(((triple >> 16) & 0xff) as u8);
        if c != b'=' {
            out.push(((triple >> 8) & 0xff) as u8);
        }
        if d != b'=' {
            out.push((triple & 0xff) as u8);
        }
    }
    Ok(out)
}

fn require_session_param(params: &Value) -> Result<String, FsError> {
    if let Some(s) = params
        .get("session_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Ok(s.to_string());
    }
    session_id_from_env().ok_or_else(|| {
        FsError::new(
            -32051,
            "workspace.fs.* requires session_id or SYMBOTREE_WORKSPACE_SESSION",
        )
    })
}

fn resolver_for(params: &Value) -> Result<PathResolver, FsError> {
    let sid = require_session_param(params)?;
    // Temporarily honor the request session even if env differs (tests).
    Ok(PathResolver {
        session_id: Some(sid),
        workspace_root: workspace_root(),
    })
}

/// JSON-RPC handlers for `workspace.fs.{stat,read,write,list}`.
pub fn handle_workspace_fs_rpc(method: &str, params: Value) -> Result<Value, Value> {
    let op = method.strip_prefix("workspace.fs.").unwrap_or(method);
    match op {
        "stat" => {
            let resolver = resolver_for(&params).map_err(|e| e.to_rpc_error())?;
            let path = params
                .get("path")
                .and_then(|v| v.as_str())
                .ok_or_else(|| FsError::new(-32602, "missing path").to_rpc_error())?;
            // Optional stage-from-agent: if content present, upsert then stat.
            if params.get("content").is_some()
                || params.get("content_b64").is_some()
                || params.get("content_bytes").is_some()
                || params.get("is_dir").and_then(|v| v.as_bool()) == Some(true)
            {
                let is_dir = params
                    .get("is_dir")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let bytes = if is_dir {
                    Vec::new()
                } else {
                    decode_content(&params).map_err(|e| e.to_rpc_error())?
                };
                let st = resolver
                    .stage_bytes(path, bytes, is_dir)
                    .map_err(|e| e.to_rpc_error())?;
                return Ok(json!({
                    "ok": true,
                    "method": "workspace.fs.stat",
                    "staged": true,
                    "stat": st,
                    "fs_identity": "session",
                }));
            }
            let st = resolver.stat(path).map_err(|e| e.to_rpc_error())?;
            Ok(json!({
                "ok": true,
                "method": "workspace.fs.stat",
                "stat": st,
                "fs_identity": "session",
            }))
        }
        "read" => {
            let resolver = resolver_for(&params).map_err(|e| e.to_rpc_error())?;
            let path = params
                .get("path")
                .and_then(|v| v.as_str())
                .ok_or_else(|| FsError::new(-32602, "missing path").to_rpc_error())?;
            // Bridge staging: content provided → upsert into session cache.
            if params.get("content").is_some()
                || params.get("content_b64").is_some()
                || params.get("content_bytes").is_some()
            {
                let bytes = decode_content(&params).map_err(|e| e.to_rpc_error())?;
                let st = resolver
                    .stage_bytes(path, bytes, false)
                    .map_err(|e| e.to_rpc_error())?;
                return Ok(json!({
                    "ok": true,
                    "method": "workspace.fs.read",
                    "staged": true,
                    "stat": st,
                    "fs_identity": "session",
                }));
            }
            let offset = params.get("offset").and_then(|v| v.as_u64()).unwrap_or(0);
            let max_len = params
                .get("max_bytes")
                .and_then(|v| v.as_u64())
                .map(|v| v as usize);
            let st = resolver.stat(path).map_err(|e| e.to_rpc_error())?;
            let bytes = resolver
                .read(path, offset, max_len)
                .map_err(|e| e.to_rpc_error())?;
            let file_size = st.size;
            let truncated = offset.saturating_add(bytes.len() as u64) < file_size;
            Ok(json!({
                "ok": true,
                "method": "workspace.fs.read",
                "path": rewrite_path(path).unwrap_or_else(|_| path.to_string()),
                "offset": offset,
                "content_b64": encode_b64(&bytes),
                "size": bytes.len(),
                "file_size": file_size,
                "truncated": truncated,
                "budget_bytes": max_fs_bytes(),
                "fs_identity": "session",
            }))
        }
        "write" => {
            let resolver = resolver_for(&params).map_err(|e| e.to_rpc_error())?;
            // Drain/ack mode: return + clear pending writes for the agent.
            if params.get("drain").and_then(|v| v.as_bool()) == Some(true) {
                let pending = resolver
                    .drain_pending_writes()
                    .map_err(|e| e.to_rpc_error())?;
                let writes: Vec<Value> = pending
                    .into_iter()
                    .map(|(path, bytes)| {
                        json!({
                            "path": path,
                            "content_b64": encode_b64(&bytes),
                            "size": bytes.len(),
                        })
                    })
                    .collect();
                return Ok(json!({
                    "ok": true,
                    "method": "workspace.fs.write",
                    "drained": true,
                    "writes": writes,
                    "fs_identity": "session",
                }));
            }
            let path = params
                .get("path")
                .and_then(|v| v.as_str())
                .ok_or_else(|| FsError::new(-32602, "missing path").to_rpc_error())?;
            let bytes = decode_content(&params).map_err(|e| e.to_rpc_error())?;
            let admitted = params
                .get("admitted_surgery")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            // `stage: true` = agent materialization (same as read staging).
            if params.get("stage").and_then(|v| v.as_bool()) == Some(true) {
                let st = resolver
                    .stage_bytes(path, bytes, false)
                    .map_err(|e| e.to_rpc_error())?;
                return Ok(json!({
                    "ok": true,
                    "method": "workspace.fs.write",
                    "staged": true,
                    "stat": st,
                    "fs_identity": "session",
                }));
            }
            let st = resolver
                .write_bytes(path, &bytes, admitted)
                .map_err(|e| e.to_rpc_error())?;
            Ok(json!({
                "ok": true,
                "method": "workspace.fs.write",
                "stat": st,
                "fs_identity": "session",
            }))
        }
        "list" => {
            let resolver = resolver_for(&params).map_err(|e| e.to_rpc_error())?;
            if params.get("pending").and_then(|v| v.as_bool()) == Some(true) {
                let pending = resolver
                    .drain_pending_writes()
                    .map_err(|e| e.to_rpc_error())?;
                let writes: Vec<Value> = pending
                    .into_iter()
                    .map(|(path, bytes)| {
                        json!({
                            "path": path,
                            "content_b64": encode_b64(&bytes),
                            "size": bytes.len(),
                        })
                    })
                    .collect();
                return Ok(json!({
                    "ok": true,
                    "method": "workspace.fs.list",
                    "pending": true,
                    "writes": writes,
                    "fs_identity": "session",
                }));
            }
            let prefix = params
                .get("prefix")
                .or_else(|| params.get("path"))
                .and_then(|v| v.as_str())
                .ok_or_else(|| FsError::new(-32602, "missing prefix").to_rpc_error())?;
            // Optional: stage a listing from the agent.
            if let Some(entries) = params.get("entries").and_then(|v| v.as_array()) {
                let _ = resolver
                    .stage_bytes(prefix, Vec::new(), true)
                    .map_err(|e| e.to_rpc_error())?;
                for ent in entries {
                    let name = ent
                        .get("name")
                        .or_else(|| ent.get("path"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    if name.is_empty() {
                        continue;
                    }
                    let child = if name.contains('/') {
                        name.to_string()
                    } else {
                        format!(
                            "{}/{}",
                            rewrite_path(prefix).unwrap_or_else(|_| prefix.to_string()),
                            name
                        )
                    };
                    let is_dir = ent.get("is_dir").and_then(|v| v.as_bool()).unwrap_or(false);
                    let bytes = if is_dir {
                        Vec::new()
                    } else if ent.get("content").is_some()
                        || ent.get("content_b64").is_some()
                        || ent.get("content_bytes").is_some()
                    {
                        decode_content(ent).unwrap_or_default()
                    } else {
                        Vec::new()
                    };
                    let _ = resolver.stage_bytes(&child, bytes, is_dir);
                }
            }
            let entries = resolver.list(prefix).map_err(|e| e.to_rpc_error())?;
            Ok(json!({
                "ok": true,
                "method": "workspace.fs.list",
                "prefix": rewrite_path(prefix).unwrap_or_else(|_| prefix.to_string()),
                "entries": entries,
                "fs_identity": "session",
            }))
        }
        other => Err(json!({
            "code": -32601,
            "message": format!("method not found: workspace.fs.{other}")
        })),
    }
}

fn encode_b64(bytes: &[u8]) -> String {
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let mut n = (chunk[0] as u32) << 16;
        if chunk.len() > 1 {
            n |= (chunk[1] as u32) << 8;
        }
        if chunk.len() > 2 {
            n |= chunk[2] as u32;
        }
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Clear all sessions (unit tests).
#[cfg(test)]
pub fn clear_sessions_for_test() {
    if let Ok(mut g) = global_sessions().lock() {
        g.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn rewrite_rejects_parent_escape() {
        let err = rewrite_path("../etc/passwd").unwrap_err();
        assert!(err.message.contains("escapes"), "{err}");
    }

    #[test]
    fn rewrite_normalizes_dot_segments() {
        assert_eq!(
            rewrite_path("./.symbotree/heal-queue.json").unwrap(),
            ".symbotree/heal-queue.json"
        );
    }

    #[test]
    fn write_allowlist_symbotree_ok_crates_denied() {
        assert!(write_allowed(".symbotree/heal-queue.json", false).is_ok());
        assert!(write_allowed("artifacts/out.json", false).is_ok());
        assert!(write_allowed("crates/symbotree-daemon/src/lib.rs", false).is_err());
        assert!(write_allowed("agents/tickets.yaml", false).is_err());
        assert!(write_allowed(".git/config", false).is_err());
        assert!(write_allowed("crates/foo/bar.rs", true).is_ok());
        assert!(write_allowed(".git/config", true).is_err());
    }

    #[test]
    fn list_refuses_whole_tree() {
        let _g = ENV_LOCK.lock().unwrap();
        env::set_var(ENV_WORKSPACE_SESSION, "test-list");
        clear_sessions_for_test();
        let r = PathResolver::from_env();
        assert!(r.list("").is_err());
        assert!(r.list(".").is_err());
        assert!(r.list("/").is_err());
        env::remove_var(ENV_WORKSPACE_SESSION);
    }

    #[test]
    fn session_stage_read_roundtrip() {
        let _g = ENV_LOCK.lock().unwrap();
        env::set_var(ENV_WORKSPACE_SESSION, "test-roundtrip");
        clear_sessions_for_test();
        let r = PathResolver::from_env();
        let body = b"fn smoke_1609() {}".to_vec();
        r.stage_bytes(".symbotree/smoke-1609-fixture.rs", body.clone(), false)
            .unwrap();
        let got = r.read_text(".symbotree/smoke-1609-fixture.rs").unwrap();
        assert_eq!(got.as_bytes(), body.as_slice());
        assert_eq!(take_last_bytes_source(), Some(BytesSource::SessionStaged));
        env::remove_var(ENV_WORKSPACE_SESSION);
    }

    #[test]
    fn session_miss_falls_back_to_plane_checkout() {
        let _g = ENV_LOCK.lock().unwrap();
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let root = root.canonicalize().expect("workspace root");
        env::set_var(ENV_WORKSPACE_SESSION, "test-plane-fallback");
        env::set_var("SYMBOTREE_AGENT_WORKSPACE", &root);
        env::remove_var(ENV_SESSION_PLANE_FALLBACK);
        clear_sessions_for_test();
        let r = PathResolver::from_env();
        // Repo-relative fixture present on plane/OS but not staged.
        let got = r
            .read_text("samples/sast/safe_baseline.c")
            .expect("plane fallback read");
        assert!(!got.is_empty());
        assert_eq!(take_last_bytes_source(), Some(BytesSource::PlaneCheckout));
        env::remove_var("SYMBOTREE_AGENT_WORKSPACE");
        env::remove_var(ENV_WORKSPACE_SESSION);
    }

    /// COGARCH-3524 / LIVE-0001: AST `read_text` must return the full plane
    /// checkout file, not the 32KB `workspace.fs.read` RPC budget slice.
    #[test]
    fn plane_checkout_read_text_does_not_truncate_past_fs_byte_budget() {
        let _g = ENV_LOCK.lock().unwrap();
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let root = root.canonicalize().expect("workspace root");
        env::set_var(ENV_WORKSPACE_SESSION, "test-3524-full-read");
        env::set_var("SYMBOTREE_AGENT_WORKSPACE", &root);
        env::remove_var(ENV_SESSION_PLANE_FALLBACK);
        clear_sessions_for_test();
        let r = PathResolver::from_env();
        let rel = "crates/symbotree-daemon/src/platform.rs";
        let os_bytes = std::fs::read(root.join(rel)).expect("os read platform.rs");
        assert!(
            os_bytes.len() > DEFAULT_FS_BYTE_BUDGET,
            "fixture must exceed RPC budget ({} <= {})",
            os_bytes.len(),
            DEFAULT_FS_BYTE_BUDGET
        );
        let full = r.read_text(rel).expect("full AST read");
        assert_eq!(full.as_bytes(), os_bytes.as_slice());
        assert_eq!(take_last_bytes_source(), Some(BytesSource::PlaneCheckout));
        // Chunked RPC path still budgets.
        let chunk = r.read(rel, 0, None).expect("budgeted read");
        assert_eq!(chunk.len(), DEFAULT_FS_BYTE_BUDGET);
        env::remove_var("SYMBOTREE_AGENT_WORKSPACE");
        env::remove_var(ENV_WORKSPACE_SESSION);
    }

    #[test]
    fn session_miss_respects_fallback_opt_out() {
        let _g = ENV_LOCK.lock().unwrap();
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let root = root.canonicalize().expect("workspace root");
        env::set_var(ENV_WORKSPACE_SESSION, "test-plane-fallback-off");
        env::set_var("SYMBOTREE_AGENT_WORKSPACE", &root);
        env::set_var(ENV_SESSION_PLANE_FALLBACK, "0");
        clear_sessions_for_test();
        let r = PathResolver::from_env();
        let err = r
            .read_text("samples/sast/safe_baseline.c")
            .expect_err("must miss without fallback");
        assert!(
            err.message.contains("session cache miss"),
            "err={}",
            err.message
        );
        env::remove_var(ENV_SESSION_PLANE_FALLBACK);
        env::remove_var("SYMBOTREE_AGENT_WORKSPACE");
        env::remove_var(ENV_WORKSPACE_SESSION);
    }

    #[test]
    fn session_write_deny_crates_and_pending_drain() {
        let _g = ENV_LOCK.lock().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        env::set_var(ENV_WORKSPACE_SESSION, "test-write");
        env::set_var("SYMBOTREE_AGENT_WORKSPACE", tmp.path());
        env::remove_var(ENV_SESSION_PLANE_FALLBACK);
        clear_sessions_for_test();
        let r = PathResolver::from_env();
        assert!(r.write_bytes("crates/x.rs", b"nope", false).is_err());
        let st = r
            .write_bytes(".symbotree/q.json", b"{\"ok\":true}", false)
            .unwrap();
        assert_eq!(st.plane_persisted, Some(true));
        let on_disk = std::fs::read(tmp.path().join(".symbotree/q.json")).unwrap();
        assert_eq!(on_disk, b"{\"ok\":true}");
        let pending = r.drain_pending_writes().unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].0, ".symbotree/q.json");
        env::remove_var("SYMBOTREE_AGENT_WORKSPACE");
        env::remove_var(ENV_WORKSPACE_SESSION);
    }

    #[test]
    fn cloud_1611_r7_allowlisted_mirror_opt_out_and_crates_session_only() {
        let _g = ENV_LOCK.lock().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        // Opt out: allowlisted write stays session-pending only.
        env::set_var(ENV_WORKSPACE_SESSION, "test-r7-optout");
        env::set_var("SYMBOTREE_AGENT_WORKSPACE", tmp.path());
        env::set_var(ENV_SESSION_PLANE_FALLBACK, "0");
        clear_sessions_for_test();
        let r = PathResolver::from_env();
        let st = r
            .write_bytes(".symbotree/fixtures/r7-optout.c", b"int x;", false)
            .unwrap();
        assert_eq!(st.plane_persisted, Some(false));
        assert!(!tmp.path().join(".symbotree/fixtures/r7-optout.c").exists());

        // Admitted crates surgery: never OS-mirror even with fallback on.
        env::remove_var(ENV_SESSION_PLANE_FALLBACK);
        clear_sessions_for_test();
        env::set_var(ENV_WORKSPACE_SESSION, "test-r7-crates");
        let r = PathResolver::from_env();
        std::fs::create_dir_all(tmp.path().join("crates")).unwrap();
        let st = r
            .write_bytes("crates/r7_probe.rs", b"fn r7() {}", true)
            .unwrap();
        assert_eq!(st.plane_persisted, Some(false));
        assert!(!tmp.path().join("crates/r7_probe.rs").exists());
        env::remove_var("SYMBOTREE_AGENT_WORKSPACE");
        env::remove_var(ENV_WORKSPACE_SESSION);
        env::remove_var(ENV_SESSION_PLANE_FALLBACK);
    }

    #[test]
    fn rpc_read_stages_and_stat() {
        let _g = ENV_LOCK.lock().unwrap();
        env::set_var(ENV_WORKSPACE_SESSION, "test-rpc");
        clear_sessions_for_test();
        let staged = handle_workspace_fs_rpc(
            "workspace.fs.read",
            json!({
                "session_id": "test-rpc",
                "path": "samples/hello.rs",
                "content": "fn hello() {}",
            }),
        )
        .unwrap();
        assert_eq!(staged["ok"], true);
        assert_eq!(staged["fs_identity"], "session");
        let st = handle_workspace_fs_rpc(
            "workspace.fs.stat",
            json!({"session_id": "test-rpc", "path": "samples/hello.rs"}),
        )
        .unwrap();
        assert_eq!(st["stat"]["exists"], true);
        env::remove_var(ENV_WORKSPACE_SESSION);
    }
}
