//! Probe session manager embedded in the Symbotree monitoring daemon.

use crate::engine::{
    AttachRequest, AttachResult, BackendKind, BpftimeEngine, DetachResult, ProbeAttachment,
    UserspaceBpftimeEngine,
};
use crate::ip_map::{IpHashMap, IpLookup};
use crate::target::{discover_high_risk_targets_from_cache, ProbeTarget, TargetDiscovery};
use crate::usdt::{attach_usdt_markers, AttachMode, UsdtAttachTarget};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use symbotree_cache::AstCache;
use symbotree_core::NodeHash;

/// Shared probe manager held by `DaemonState` (INSTRUMENT-601 / INSTRUMENT-603).
#[derive(Clone)]
pub struct ProbeManager {
    engine: Arc<UserspaceBpftimeEngine>,
}

impl Default for ProbeManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ProbeManager {
    pub fn new() -> Self {
        // Prefer userspace engine in CI/dev unless a real bpftime CLI is
        // explicitly requested via SYMBOTREE_BPFTIME / ~/.bpftime. The engine
        // still auto-detects bpftime when present and force_userspace is off.
        let engine = if std::env::var("SYMBOTREE_BPFTIME_CLI").ok().as_deref() == Some("1") {
            UserspaceBpftimeEngine::new()
        } else {
            UserspaceBpftimeEngine::new().with_forced_userspace()
        };
        Self {
            engine: Arc::new(engine),
        }
    }

    pub fn engine(&self) -> &UserspaceBpftimeEngine {
        &self.engine
    }

    pub fn ip_map(&self) -> &IpHashMap {
        self.engine.ip_map()
    }

    pub fn backend_kind(&self) -> BackendKind {
        self.engine.backend_kind()
    }

    pub fn bpftime_available(&self) -> bool {
        self.engine.bpftime_available()
    }

    /// Parse sources into `cache`, discover high-risk AST hashes, and attach
    /// selective userspace probes to `binary`.
    pub fn attach_for_sources(
        &self,
        cache: &mut AstCache,
        sources: &[PathBuf],
        binary: &Path,
        pid: Option<u32>,
    ) -> Result<AttachResult, String> {
        let mut targets: Vec<ProbeTarget> = Vec::new();
        for source in sources {
            let discovery = discover_high_risk_targets_from_cache(cache, source)
                .map_err(|err| err.to_string())?;
            targets.extend(discovery.targets);
        }
        if targets.is_empty() {
            return Err(
                "no high-risk AST targets discovered — refusing full-binary instrumentation".into(),
            );
        }
        self.engine
            .attach(AttachRequest {
                binary: binary.to_path_buf(),
                targets,
                pid,
                require_rootless: true,
            })
            .map_err(|err| err.to_string())
    }

    pub fn attach_targets(
        &self,
        binary: &Path,
        targets: Vec<ProbeTarget>,
        pid: Option<u32>,
    ) -> Result<AttachResult, String> {
        self.engine
            .attach(AttachRequest {
                binary: binary.to_path_buf(),
                targets,
                pid,
                require_rootless: true,
            })
            .map_err(|err| err.to_string())
    }

    /// INSTRUMENT-603: attach bpftime probes to static USDT markers (JIT/GC
    /// stable) rather than physical instruction pointers.
    pub fn attach_usdt(
        &self,
        markers: &[UsdtAttachTarget],
        binary: Option<&Path>,
        pid: Option<u32>,
    ) -> Result<AttachResult, String> {
        attach_usdt_markers(&self.engine, markers, binary, pid).map_err(|err| err.to_string())
    }

    pub fn detach_all(&self) -> Result<DetachResult, String> {
        self.engine.detach_all().map_err(|err| err.to_string())
    }

    pub fn attachments(&self) -> Vec<ProbeAttachment> {
        self.engine.attachments()
    }

    pub fn lookup_ip(&self, ip: u64) -> Option<IpLookup> {
        self.ip_map().lookup(ip)
    }

    pub fn lookup_hash(&self, hash: &NodeHash) -> Vec<IpLookup> {
        self.ip_map().by_node_hash(hash)
    }

    pub fn snapshot(&self) -> ProbeSessionSnapshot {
        let attachments = self.attachments();
        let usdt_attachment_count = attachments
            .iter()
            .filter(|a| a.attach_mode == AttachMode::UsdtMarker)
            .count();
        ProbeSessionSnapshot {
            backend: self.backend_kind(),
            bpftime_available: self.bpftime_available(),
            rootless: true,
            attachment_count: attachments.len(),
            ip_map_size: self.ip_map().len(),
            attachments,
            ip_entries: self.ip_map().entries(),
            usdt_attachment_count,
        }
    }

    /// Discover-only helper (no attach) for MCP `list_probe_targets`.
    pub fn discover(&self, cache: &mut AstCache, source: &Path) -> Result<TargetDiscovery, String> {
        discover_high_risk_targets_from_cache(cache, source).map_err(|err| err.to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeSessionSnapshot {
    pub backend: BackendKind,
    pub bpftime_available: bool,
    pub rootless: bool,
    pub attachment_count: usize,
    pub ip_map_size: usize,
    pub attachments: Vec<ProbeAttachment>,
    pub ip_entries: Vec<crate::ip_map::IpMapEntry>,
    /// Count of INSTRUMENT-603 USDT-marker attachments in the live session.
    #[serde(default)]
    pub usdt_attachment_count: usize,
}
