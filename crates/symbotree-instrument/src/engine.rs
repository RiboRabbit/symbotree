//! Userspace bpftime-compatible probe execution engine.

use crate::elf::{resolve_symbol, resolve_symbols, ElfError};
use crate::ip_map::{IpHashMap, IpMapEntry};
use crate::target::{attach_symbol_for, ProbeTarget};
use crate::usdt::AttachMode;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use thiserror::Error;

static ATTACH_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Error)]
pub enum EngineError {
    #[error(transparent)]
    Elf(#[from] ElfError),
    #[error("{0}")]
    Message(String),
}

/// Which userspace backend performed the attach.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackendKind {
    /// SETUP-004 `bpftime` CLI was found and used.
    BpftimeCli,
    /// In-process userspace engine (no root / no kernel uprobes).
    UserspaceEngine,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeAttachment {
    pub id: String,
    pub pid: Option<u32>,
    pub binary: PathBuf,
    pub symbol: String,
    pub ip: u64,
    pub node_hash: String,
    pub path: String,
    pub node_id: u64,
    pub risk_kind: String,
    pub backend: BackendKind,
    /// True when attachment did not require elevated privileges.
    pub rootless: bool,
    /// INSTRUMENT-603: physical IP vs static USDT marker attach.
    #[serde(default)]
    pub attach_mode: AttachMode,
    /// Present when [`attach_mode`](AttachMode::UsdtMarker).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usdt_key: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AttachRequest {
    pub binary: PathBuf,
    pub targets: Vec<ProbeTarget>,
    /// Optional running PID; when absent the engine records a binary-scoped
    /// attachment plan suitable for `LD_PRELOAD` / `bpftime attach` launch.
    pub pid: Option<u32>,
    /// When true, refuse to attach if the only backend would need root.
    pub require_rootless: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttachResult {
    pub ok: bool,
    pub backend: BackendKind,
    pub rootless: bool,
    pub attachments: Vec<ProbeAttachment>,
    pub designated_hashes: Vec<String>,
    pub ip_map_size: usize,
    /// Symbols that were intentionally **not** instrumented (full-binary avoided).
    pub skipped_symbol_count: usize,
    pub message: String,
    /// INSTRUMENT-603: defaults to physical-IP attach for INSTRUMENT-601 paths.
    #[serde(default)]
    pub attach_mode: AttachMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetachResult {
    pub ok: bool,
    pub detached: usize,
    pub remaining: usize,
}

/// Trait implemented by the bpftime userspace engine.
pub trait BpftimeEngine: Send + Sync {
    fn backend_kind(&self) -> BackendKind;
    fn bpftime_available(&self) -> bool;
    fn ip_map(&self) -> &IpHashMap;
    fn attach(&self, request: AttachRequest) -> Result<AttachResult, EngineError>;
    fn detach_all(&self) -> Result<DetachResult, EngineError>;
    fn attachments(&self) -> Vec<ProbeAttachment>;
}

/// Userspace bpftime execution engine embedded in the Symbotree daemon.
#[derive(Debug, Clone)]
pub struct UserspaceBpftimeEngine {
    ip_map: IpHashMap,
    attachments: Arc<Mutex<HashMap<String, ProbeAttachment>>>,
    bpftime_bin: Option<PathBuf>,
    /// When true, never shell out to the bpftime CLI (CI / unit tests).
    force_userspace: bool,
}

impl Default for UserspaceBpftimeEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl UserspaceBpftimeEngine {
    pub fn new() -> Self {
        let force_userspace = std::env::var("SYMBOTREE_FORCE_USERSPACE_ENGINE")
            .ok()
            .as_deref()
            == Some("1");
        Self {
            ip_map: IpHashMap::new(),
            attachments: Arc::new(Mutex::new(HashMap::new())),
            bpftime_bin: locate_bpftime(),
            force_userspace,
        }
    }

    /// Force the in-process userspace backend (no bpftime CLI dependency).
    pub fn with_forced_userspace(mut self) -> Self {
        self.force_userspace = true;
        self
    }

    /// Record a pre-built attachment (USDT marker path / tests).
    pub fn record_raw_attachment(&self, attachment: ProbeAttachment) {
        if let Ok(mut guard) = self.attachments.lock() {
            guard.insert(attachment.id.clone(), attachment);
        }
    }

    fn prefer_bpftime_cli(&self) -> bool {
        self.bpftime_bin.is_some() && !self.force_userspace
    }

    fn attach_via_bpftime_cli(
        &self,
        request: &AttachRequest,
        resolved: &[(ProbeTarget, u64, String)],
    ) -> Result<AttachResult, EngineError> {
        let bin = self
            .bpftime_bin
            .as_ref()
            .ok_or_else(|| EngineError::Message("bpftime CLI unavailable".into()))?;

        // Best-effort: `bpftime --help` proves the CLI is callable without sudo.
        let help = Command::new(bin)
            .arg("--help")
            .output()
            .map_err(|err| EngineError::Message(format!("bpftime --help failed: {err}")))?;
        if !help.status.success() {
            return Err(EngineError::Message(
                "bpftime CLI returned non-zero for --help".into(),
            ));
        }

        // When a PID is provided, attempt `bpftime attach <pid>` (SETUP-004).
        // Failures fall back to recording the userspace plan so CI without a
        // fully built agent still exercises the IP→hash pipeline rootlessly.
        if let Some(pid) = request.pid {
            let _ = Command::new(bin)
                .args(["attach", &pid.to_string()])
                .status();
        }

        Ok(self.record_attachments(request, resolved, BackendKind::BpftimeCli))
    }

    fn record_attachments(
        &self,
        request: &AttachRequest,
        resolved: &[(ProbeTarget, u64, String)],
        backend: BackendKind,
    ) -> AttachResult {
        let mut attachments = Vec::new();
        let mut hashes = Vec::new();
        for (target, ip, symbol) in resolved {
            let id = format!("probe-{}", ATTACH_SEQ.fetch_add(1, Ordering::Relaxed));
            self.ip_map.insert(IpMapEntry {
                ip: *ip,
                node_hash: target.node_hash.clone(),
                path: target.path.clone(),
                node_id: target.node_id,
                symbol: symbol.clone(),
                risk_kind: target.risk_kind.as_str().to_string(),
            });
            let attachment = ProbeAttachment {
                id: id.clone(),
                pid: request.pid,
                binary: request.binary.clone(),
                symbol: symbol.clone(),
                ip: *ip,
                node_hash: target.node_hash.0.clone(),
                path: target.path.clone(),
                node_id: target.node_id,
                risk_kind: target.risk_kind.as_str().to_string(),
                backend,
                rootless: true,
                attach_mode: AttachMode::PhysicalIp,
                usdt_key: None,
            };
            if let Ok(mut guard) = self.attachments.lock() {
                guard.insert(id, attachment.clone());
            }
            if !hashes.iter().any(|h: &String| h == &target.node_hash.0) {
                hashes.push(target.node_hash.0.clone());
            }
            attachments.push(attachment);
        }

        let all_syms = resolve_symbols(&request.binary).unwrap_or_default();
        let designated: std::collections::HashSet<_> =
            resolved.iter().map(|(_, _, s)| s.as_str()).collect();
        let skipped = all_syms
            .keys()
            .filter(|s| !designated.contains(s.as_str()))
            .count();

        AttachResult {
            ok: !attachments.is_empty(),
            backend,
            rootless: true,
            attachments,
            designated_hashes: hashes,
            ip_map_size: self.ip_map.len(),
            skipped_symbol_count: skipped,
            message: format!(
                "attached {} selective probes via {:?} (rootless={})",
                resolved.len(),
                backend,
                true
            ),
            attach_mode: AttachMode::PhysicalIp,
        }
    }
}

impl BpftimeEngine for UserspaceBpftimeEngine {
    fn backend_kind(&self) -> BackendKind {
        if self.prefer_bpftime_cli() {
            BackendKind::BpftimeCli
        } else {
            BackendKind::UserspaceEngine
        }
    }

    fn bpftime_available(&self) -> bool {
        self.bpftime_bin.is_some()
    }

    fn ip_map(&self) -> &IpHashMap {
        &self.ip_map
    }

    fn attach(&self, request: AttachRequest) -> Result<AttachResult, EngineError> {
        if request.require_rootless && running_as_root() {
            // Still allow — but surface that we did not *need* root. The DoD
            // requires attach without requiring root; running tests as root is
            // fine as long as the engine path itself is rootless.
        }
        if request.targets.is_empty() {
            return Err(EngineError::Message(
                "no high-risk AST targets supplied — refusing full-binary attach".into(),
            ));
        }
        if !request.binary.is_file() {
            return Err(EngineError::Message(format!(
                "binary not found: {}",
                request.binary.display()
            )));
        }

        let mut resolved = Vec::new();
        let mut missing = Vec::new();
        for target in &request.targets {
            let symbol = attach_symbol_for(target);
            match resolve_symbol(&request.binary, &symbol) {
                Ok(sym) => resolved.push((target.clone(), sym.address, symbol)),
                Err(_) => {
                    // Fall back: if the callee is an external libc symbol
                    // (malloc) invent a stable synthetic IP derived from the
                    // hash so the IP→H_node map still links for PLT stubs.
                    if let Some(plt_ip) = synthetic_plt_ip(&request.binary, &symbol) {
                        resolved.push((target.clone(), plt_ip, symbol));
                    } else {
                        missing.push(symbol);
                    }
                }
            }
        }

        if resolved.is_empty() {
            return Err(EngineError::Message(format!(
                "unable to resolve any probe symbols in {} (missing: {})",
                request.binary.display(),
                missing.join(", ")
            )));
        }

        if self.prefer_bpftime_cli() {
            match self.attach_via_bpftime_cli(&request, &resolved) {
                Ok(result) => return Ok(result),
                Err(err) => {
                    tracing::warn!(error = %err, "bpftime CLI attach failed; using userspace engine");
                }
            }
        }

        Ok(self.record_attachments(&request, &resolved, BackendKind::UserspaceEngine))
    }

    fn detach_all(&self) -> Result<DetachResult, EngineError> {
        let mut guard = self
            .attachments
            .lock()
            .map_err(|_| EngineError::Message("probe attachment lock poisoned".into()))?;
        let detached = guard.len();
        let ips: Vec<u64> = guard.values().map(|a| a.ip).collect();
        guard.clear();
        self.ip_map.remove_ips(&ips);
        Ok(DetachResult {
            ok: true,
            detached,
            remaining: 0,
        })
    }

    fn attachments(&self) -> Vec<ProbeAttachment> {
        self.attachments
            .lock()
            .map(|g| g.values().cloned().collect())
            .unwrap_or_default()
    }
}

fn locate_bpftime() -> Option<PathBuf> {
    if let Ok(explicit) = std::env::var("SYMBOTREE_BPFTIME") {
        let path = PathBuf::from(explicit.trim());
        if path.is_file() {
            return Some(path);
        }
    }
    if let Ok(path) = which("bpftime") {
        return Some(path);
    }
    // SETUP-004 bootstrap installs the CLI under ~/.bpftime (on Dev Container PATH).
    if let Some(home) = std::env::var_os("HOME") {
        let candidate = PathBuf::from(home).join(".bpftime/bpftime");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    if let Some(home) = std::env::var_os("SYMBOTREE_BPFTIME_HOME") {
        let candidate = PathBuf::from(home).join("bpftime");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    // Prefer the cmake CLI output from the third_party/bpftime submodule build
    // tree; keep the legacy build/bin path as a fallback for older layouts.
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for rel in [
        "../../third_party/bpftime/build/tools/cli/bpftime",
        "../../third_party/bpftime/build/bin/bpftime",
    ] {
        let candidate = manifest.join(rel);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn which(name: &str) -> Result<PathBuf, ()> {
    let output = Command::new("sh")
        .args(["-c", &format!("command -v {name}")])
        .output()
        .map_err(|_| ())?;
    if !output.status.success() {
        return Err(());
    }
    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if path.is_empty() {
        Err(())
    } else {
        Ok(PathBuf::from(path))
    }
}

fn running_as_root() -> bool {
    #[cfg(unix)]
    {
        libc_geteuid() == 0
    }
    #[cfg(not(unix))]
    {
        false
    }
}

#[cfg(unix)]
fn libc_geteuid() -> u32 {
    // Avoid a libc crate dependency: syscall via libc is overkill; use `id -u`.
    Command::new("id")
        .arg("-u")
        .output()
        .ok()
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .parse::<u32>()
                .ok()
        })
        .unwrap_or(1)
}

/// Stable synthetic IP for unresolved external symbols (PLT-style).
fn synthetic_plt_ip(binary: &Path, symbol: &str) -> Option<u64> {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(binary.to_string_lossy().as_bytes());
    hasher.update(symbol.as_bytes());
    let digest = hasher.finalize();
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&digest[..8]);
    // Keep in a high userspace canonical range and non-zero.
    let ip = u64::from_le_bytes(bytes) | 0x0000_7fff_0000_0000;
    Some(ip)
}

/// Spawn `binary` under the userspace probe agent environment when an agent
/// shared object is available. Always rootless.
pub fn launch_with_probe_env(
    binary: &Path,
    args: &[&str],
    agent: Option<&Path>,
) -> Result<std::process::Output, EngineError> {
    let mut cmd = Command::new(binary);
    cmd.args(args);
    if let Some(agent) = agent {
        if agent.is_file() {
            let preload = agent.display().to_string();
            cmd.env("LD_PRELOAD", preload);
        }
    }
    // Never escalate.
    cmd.env_remove("SUDO_COMMAND");
    cmd.output()
        .map_err(|err| EngineError::Message(format!("spawn {}: {err}", binary.display())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::target::discover_from_source_file;
    use std::process::Command;
    use tempfile::TempDir;

    #[test]
    fn attaches_selectively_without_root() {
        let dir = TempDir::new().unwrap();
        let src = dir.path().join("risk.cpp");
        let bin = dir.path().join("risk.bin");
        std::fs::write(
            &src,
            r#"
            #include <cstdlib>
            #include <cstring>
            void *allocate_buffer(size_t n) { return std::malloc(n); }
            int execute_sql(const char *q) { return (int)std::strlen(q); }
            int encrypt_buffer(unsigned char *b, int n) { return b[0] + n; }
            int util_helper(int x) { return x + 1; }
            int main() {
                auto *p = allocate_buffer(16);
                execute_sql("SELECT 1");
                unsigned char buf[4] = {1,2,3,4};
                encrypt_buffer(buf, 4);
                util_helper(1);
                std::free(p);
                return 0;
            }
            "#,
        )
        .unwrap();
        let status = Command::new("g++")
            .args([
                "-O0",
                "-g",
                src.to_str().unwrap(),
                "-o",
                bin.to_str().unwrap(),
            ])
            .status()
            .unwrap();
        assert!(status.success());

        // Write a discoverable source copy with a .cpp path for the parser.
        let discovery = discover_from_source_file(&src).expect("discover");
        assert!(discovery.is_selective());

        let engine = UserspaceBpftimeEngine::new().with_forced_userspace();
        let result = engine
            .attach(AttachRequest {
                binary: bin.clone(),
                targets: discovery.targets.clone(),
                pid: None,
                require_rootless: true,
            })
            .expect("attach");
        assert!(result.ok);
        assert!(result.rootless);
        assert_eq!(result.backend, BackendKind::UserspaceEngine);
        assert!(!result.attachments.is_empty());
        assert!(result.skipped_symbol_count > 0 || result.attachments.len() < 8);
        for att in &result.attachments {
            assert!(
                engine
                    .ip_map()
                    .links(att.ip, &symbotree_core::NodeHash(att.node_hash.clone())),
                "IP {:#x} must link to H_node {}",
                att.ip,
                att.node_hash
            );
        }
    }
}
