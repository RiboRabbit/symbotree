//! Probe session manager embedded in the Symbotree monitoring daemon.

use crate::engine::{
    AttachRequest, AttachResult, BackendKind, BpftimeEngine, DetachResult, ProbeAttachment,
    UserspaceBpftimeEngine,
};
use crate::ip_map::{IpHashMap, IpLookup};
use crate::object::{HeapObject, ObjectTraceStore};
use crate::ringbuf::{
    ensure_global_telemetry_sink, EbpfRingBuffer, RingBufferStats, SharedRingBuffer,
};
use crate::staleness::{trace_object_staleness_from_path, OrphanedObjectReport, StalenessReport};
use crate::target::{discover_high_risk_targets_from_cache, ProbeTarget, TargetDiscovery};
use crate::usdt::{attach_usdt_markers, AttachMode, UsdtAttachTarget};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use symbotree_cache::AstCache;
use symbotree_core::telemetry::TelemetryEvent;
use symbotree_core::NodeHash;

/// Shared probe manager held by `DaemonState` (INSTRUMENT-601 / 602 / 603 / 604).
#[derive(Clone)]
pub struct ProbeManager {
    engine: Arc<UserspaceBpftimeEngine>,
    objects: ObjectTraceStore,
    /// INSTRUMENT-604 lock-free eBPF ring buffer for async telemetry drain.
    ring: SharedRingBuffer,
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
        // Install the process-wide sink so ENGINE-403 Stage 4 Deny emits land
        // in the same ring the daemon drains via MCP.
        let ring = ensure_global_telemetry_sink();
        Self {
            engine: Arc::new(engine),
            objects: ObjectTraceStore::new(),
            ring,
        }
    }

    /// Construct with an explicit ring (tests / custom capacities).
    ///
    /// Installs `ring` as the process-wide telemetry sink when possible. If a
    /// sink is already installed, adopts [`ensure_global_telemetry_sink`] so
    /// emit (`try_emit_telemetry`) and MCP drain/list never diverge (N3).
    pub fn with_ring(ring: SharedRingBuffer) -> Self {
        let ring = match symbotree_core::install_telemetry_sink(ring.clone()) {
            Ok(()) => ring,
            Err(_) => ensure_global_telemetry_sink(),
        };
        let engine = UserspaceBpftimeEngine::new().with_forced_userspace();
        Self {
            engine: Arc::new(engine),
            objects: ObjectTraceStore::new(),
            ring,
        }
    }

    pub fn engine(&self) -> &UserspaceBpftimeEngine {
        &self.engine
    }

    pub fn ip_map(&self) -> &IpHashMap {
        self.engine.ip_map()
    }

    /// INSTRUMENT-602 heap → AST object lifecycle store.
    pub fn objects(&self) -> &ObjectTraceStore {
        &self.objects
    }

    /// INSTRUMENT-604 lock-free telemetry ring.
    pub fn ring_buffer(&self) -> &EbpfRingBuffer {
        &self.ring
    }

    pub fn ring_stats(&self) -> RingBufferStats {
        self.ring.stats()
    }

    /// Non-blocking emit into the session ring (never parks the caller).
    pub fn emit_telemetry(&self, event: TelemetryEvent) -> bool {
        self.ring.try_push(event)
    }

    /// Drain up to `max` telemetry events for offline post-mortem analysis.
    pub fn drain_telemetry(&self, max: usize) -> Vec<TelemetryEvent> {
        self.ring.drain(max)
    }

    /// Drain all currently buffered telemetry events.
    pub fn drain_telemetry_all(&self) -> Vec<TelemetryEvent> {
        self.ring.drain_all()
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

    /// INSTRUMENT-602: map heap activity onto AST identities and extract
    /// exception paths for orphaned objects.
    ///
    /// INSTRUMENT-604: `trace_object_staleness_from_path` routes orphan traces
    /// into the lock-free ring buffer asynchronously.
    pub fn trace_object_staleness(
        &self,
        cache: &mut AstCache,
        source: &Path,
    ) -> Result<StalenessReport, String> {
        trace_object_staleness_from_path(cache, source, Some(self.ip_map()), &self.objects)
            .map_err(|err| err.to_string())
    }

    /// INSTRUMENT-602: list currently orphaned heap objects from the session.
    /// CLOUD-1611 R5: dedupe by `(object_id, alloc_node_hash)`.
    pub fn list_stale_objects(&self) -> Vec<HeapObject> {
        self.objects.orphaned_deduped()
    }

    /// Raw orphan rows before identity dedupe (diagnostics).
    pub fn list_stale_objects_raw(&self) -> Vec<HeapObject> {
        self.objects.orphaned()
    }

    /// INSTRUMENT-602: orphaned objects with the last computed AST paths when
    /// available via a fresh trace of `source`.
    pub fn stale_object_reports(
        &self,
        cache: &mut AstCache,
        source: &Path,
    ) -> Result<Vec<OrphanedObjectReport>, String> {
        Ok(self.trace_object_staleness(cache, source)?.orphaned)
    }

    pub fn detach_all(&self) -> Result<DetachResult, String> {
        let result = self.engine.detach_all().map_err(|err| err.to_string())?;
        self.objects.clear();
        Ok(result)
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

    pub fn lookup_heap(&self, heap_addr: u64) -> Option<HeapObject> {
        self.objects.lookup(heap_addr)
    }

    pub fn snapshot(&self) -> ProbeSessionSnapshot {
        let attachments = self.attachments();
        let usdt_attachment_count = attachments
            .iter()
            .filter(|a| a.attach_mode == AttachMode::UsdtMarker)
            .count();
        let orphaned = self.objects.orphaned();
        let ring = self.ring.stats();
        let bpftime_available = self.bpftime_available();
        ProbeSessionSnapshot {
            backend: self.backend_kind(),
            bpftime_available,
            // MCPOPS-3004: session must not look live when bpftime is absent.
            live: bpftime_available,
            unavailable: !bpftime_available,
            rootless: true,
            attachment_count: attachments.len(),
            ip_map_size: self.ip_map().len(),
            attachments,
            ip_entries: self.ip_map().entries(),
            usdt_attachment_count,
            orphaned_object_count: orphaned.len(),
            orphaned_objects: orphaned,
            tracked_object_count: self.objects.len(),
            telemetry_pending: ring.pending,
            telemetry_emitted: ring.emitted,
            telemetry_dropped: ring.dropped,
            telemetry_capacity: ring.capacity,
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
    /// MCPOPS-3004: true only when the bpftime CLI probe plane is live.
    #[serde(default)]
    pub live: bool,
    /// MCPOPS-3004: hard unavailable when `bpftime_available` is false.
    #[serde(default)]
    pub unavailable: bool,
    pub rootless: bool,
    pub attachment_count: usize,
    pub ip_map_size: usize,
    pub attachments: Vec<ProbeAttachment>,
    pub ip_entries: Vec<crate::ip_map::IpMapEntry>,
    /// Count of INSTRUMENT-603 USDT-marker attachments in the live session.
    #[serde(default)]
    pub usdt_attachment_count: usize,
    /// INSTRUMENT-602: orphaned heap objects in the session store.
    #[serde(default)]
    pub orphaned_object_count: usize,
    #[serde(default)]
    pub orphaned_objects: Vec<HeapObject>,
    #[serde(default)]
    pub tracked_object_count: usize,
    /// INSTRUMENT-604: events waiting in the lock-free ring buffer.
    #[serde(default)]
    pub telemetry_pending: u64,
    #[serde(default)]
    pub telemetry_emitted: u64,
    #[serde(default)]
    pub telemetry_dropped: u64,
    #[serde(default)]
    pub telemetry_capacity: usize,
}
