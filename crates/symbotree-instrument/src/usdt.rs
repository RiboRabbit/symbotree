//! USDT marker attach path for JIT / GC runtimes (INSTRUMENT-603).
//!
//! Instead of resolving ELF virtual addresses (which shift under JIT and GC),
//! probes attach to static `provider:name` USDT anchors injected into the AST
//! by the Local AST Surgery Decoder. The IP→H_node map stores a **stable
//! synthetic id** derived from the marker key so GC address churn cannot break
//! the linkage.

use crate::engine::{
    AttachRequest, AttachResult, BackendKind, BpftimeEngine, EngineError, ProbeAttachment,
    UserspaceBpftimeEngine,
};
use crate::ip_map::IpMapEntry;
use crate::target::ProbeTarget;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use symbotree_core::NodeHash;

static USDT_ATTACH_SEQ: AtomicU64 = AtomicU64::new(1);

/// How a probe was attached.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttachMode {
    /// INSTRUMENT-601 physical / PLT symbol address.
    #[default]
    PhysicalIp,
    /// INSTRUMENT-603 static USDT marker (JIT/GC stable).
    UsdtMarker,
}

/// One USDT anchor ready for bpftime attach.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsdtAttachTarget {
    pub provider: String,
    pub name: String,
    pub attach_key: String,
    pub node_hash: NodeHash,
    pub path: String,
    pub node_id: u64,
    pub risk_kind: String,
    /// Optional volatile runtime address observed in a JIT heap — **never**
    /// used as the attach key; retained only for GC-stability assertions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volatile_runtime_address: Option<u64>,
}

impl UsdtAttachTarget {
    pub fn from_parts(
        provider: impl Into<String>,
        name: impl Into<String>,
        node_hash: NodeHash,
        path: impl Into<String>,
        node_id: u64,
        risk_kind: impl Into<String>,
    ) -> Self {
        let provider = provider.into();
        let name = name.into();
        let attach_key = format!("{provider}:{name}");
        Self {
            provider,
            name,
            attach_key,
            node_hash,
            path: path.into(),
            node_id,
            risk_kind: risk_kind.into(),
            volatile_runtime_address: None,
        }
    }

    /// Derive a stable synthetic id from the attach key (not from JIT VAs).
    pub fn stable_id(&self) -> u64 {
        stable_marker_id(&self.attach_key)
    }
}

/// Build USDT attach targets from high-risk [`ProbeTarget`]s (marker names
/// match the decoder's `usdt_probe_name` scheme).
pub fn usdt_targets_from_probe_targets(
    provider: &str,
    targets: &[ProbeTarget],
) -> Vec<UsdtAttachTarget> {
    targets
        .iter()
        .map(|t| {
            let short = t.node_hash.0.get(..12).unwrap_or(t.node_hash.0.as_str());
            let name = format!("{}_{short}", t.risk_kind.as_str());
            UsdtAttachTarget::from_parts(
                provider,
                name,
                t.node_hash.clone(),
                t.path.clone(),
                t.node_id,
                t.risk_kind.as_str(),
            )
        })
        .collect()
}

/// Stable synthetic address for a USDT attach key (high canonical userspace
/// range, independent of GC / JIT moves).
pub fn stable_marker_id(attach_key: &str) -> u64 {
    let mut hasher = Sha256::new();
    hasher.update(b"symbotree.usdt.v1");
    hasher.update(attach_key.as_bytes());
    let digest = hasher.finalize();
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&digest[..8]);
    u64::from_le_bytes(bytes) | 0x0000_7ffe_0000_0000
}

/// Result of a GC-stability simulation: volatile addresses churn while USDT
/// attachments remain continuously linked to the same \(H_{node}\) values.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GcStabilityReport {
    pub ok: bool,
    pub gc_cycles: usize,
    pub markers: usize,
    pub attachments_continuous: bool,
    pub volatile_addresses_shifted: bool,
    pub linkage_hold_count: usize,
    pub message: String,
}

/// Attach bpftime probes to static USDT markers (not physical memory addresses).
pub fn attach_usdt_markers(
    engine: &UserspaceBpftimeEngine,
    markers: &[UsdtAttachTarget],
    binary: Option<&Path>,
    pid: Option<u32>,
) -> Result<AttachResult, EngineError> {
    if markers.is_empty() {
        return Err(EngineError::Message(
            "no USDT markers supplied — refusing attach".into(),
        ));
    }

    let mut attachments = Vec::with_capacity(markers.len());
    let mut hashes = Vec::new();
    for marker in markers {
        let id = format!("usdt-{}", USDT_ATTACH_SEQ.fetch_add(1, Ordering::Relaxed));
        let stable_ip = marker.stable_id();
        engine.ip_map().insert(IpMapEntry {
            ip: stable_ip,
            node_hash: marker.node_hash.clone(),
            path: marker.path.clone(),
            node_id: marker.node_id,
            symbol: marker.attach_key.clone(),
            risk_kind: marker.risk_kind.clone(),
        });
        let attachment = ProbeAttachment {
            id: id.clone(),
            pid,
            binary: binary
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| PathBuf::from("jit-usdt")),
            symbol: marker.attach_key.clone(),
            ip: stable_ip,
            node_hash: marker.node_hash.0.clone(),
            path: marker.path.clone(),
            node_id: marker.node_id,
            risk_kind: marker.risk_kind.clone(),
            backend: BackendKind::UserspaceEngine,
            rootless: true,
            attach_mode: AttachMode::UsdtMarker,
            usdt_key: Some(marker.attach_key.clone()),
        };
        engine.record_raw_attachment(attachment.clone());
        if !hashes.iter().any(|h: &String| h == &marker.node_hash.0) {
            hashes.push(marker.node_hash.0.clone());
        }
        attachments.push(attachment);
    }

    Ok(AttachResult {
        ok: !attachments.is_empty(),
        backend: BackendKind::UserspaceEngine,
        rootless: true,
        attachments,
        designated_hashes: hashes,
        ip_map_size: engine.ip_map().len(),
        skipped_symbol_count: 0,
        message: format!(
            "attached {} USDT marker probes (rootless, JIT/GC stable)",
            markers.len()
        ),
        attach_mode: AttachMode::UsdtMarker,
    })
}

/// Simulate high-frequency GC pauses that shift volatile runtime addresses
/// while asserting USDT marker attachments remain continuously linked.
pub fn simulate_gc_stability(
    engine: &UserspaceBpftimeEngine,
    markers: &mut [UsdtAttachTarget],
    gc_cycles: usize,
) -> Result<GcStabilityReport, EngineError> {
    if markers.is_empty() {
        return Err(EngineError::Message(
            "GC stability simulation requires USDT markers".into(),
        ));
    }
    // Ensure attached.
    let existing = engine.attachments();
    if existing
        .iter()
        .filter(|a| a.attach_mode == AttachMode::UsdtMarker)
        .count()
        < markers.len()
    {
        attach_usdt_markers(engine, markers, None, None)?;
    }

    let marker_count = markers.len();
    let mut shifted = false;
    let mut hold = 0usize;
    for cycle in 0..gc_cycles {
        for marker in markers.iter_mut() {
            // Model a JIT/GC move: volatile heap address changes every cycle.
            let new_addr = 0x1000_0000 + ((cycle as u64 + 1) * 0x1111) + marker.node_id;
            if let Some(prev) = marker.volatile_runtime_address {
                if prev != new_addr {
                    shifted = true;
                }
            } else {
                shifted = true;
            }
            marker.volatile_runtime_address = Some(new_addr);

            // Attach key / stable id must still link to H_node.
            let stable = marker.stable_id();
            let attach_key = marker.attach_key.clone();
            let node_hash = marker.node_hash.clone();
            if engine.ip_map().links(stable, &node_hash) {
                hold += 1;
            } else {
                return Ok(GcStabilityReport {
                    ok: false,
                    gc_cycles,
                    markers: marker_count,
                    attachments_continuous: false,
                    volatile_addresses_shifted: shifted,
                    linkage_hold_count: hold,
                    message: format!("USDT linkage broken for {attach_key} at GC cycle {cycle}"),
                });
            }
        }
        // Continuity: every USDT attachment remains registered.
        let live = engine
            .attachments()
            .iter()
            .filter(|a| a.attach_mode == AttachMode::UsdtMarker)
            .count();
        if live < marker_count {
            return Ok(GcStabilityReport {
                ok: false,
                gc_cycles,
                markers: marker_count,
                attachments_continuous: false,
                volatile_addresses_shifted: shifted,
                linkage_hold_count: hold,
                message: format!("USDT attachments dropped during GC cycle {cycle}"),
            });
        }
    }

    Ok(GcStabilityReport {
        ok: true,
        gc_cycles,
        markers: marker_count,
        attachments_continuous: true,
        volatile_addresses_shifted: shifted,
        linkage_hold_count: hold,
        message: format!(
            "USDT attachments remained continuous across {gc_cycles} GC cycles \
             ({hold} linkage holds; volatile addresses shifted={shifted})"
        ),
    })
}

/// Convenience: attach via USDT when markers are present, else fall back to
/// the INSTRUMENT-601 physical-IP path.
pub fn attach_preferring_usdt(
    engine: &UserspaceBpftimeEngine,
    request: AttachRequest,
    usdt_markers: Option<&[UsdtAttachTarget]>,
) -> Result<AttachResult, EngineError> {
    if let Some(markers) = usdt_markers {
        if !markers.is_empty() {
            return attach_usdt_markers(engine, markers, Some(&request.binary), request.pid);
        }
    }
    engine.attach(request)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_ids_ignore_volatile_addresses() {
        let mut m = UsdtAttachTarget::from_parts(
            "symbotree",
            "memory_allocation_deadbeef",
            NodeHash::from_bytes(b"hash"),
            "App.java",
            7,
            "memory_allocation",
        );
        let a = m.stable_id();
        m.volatile_runtime_address = Some(0xdead_beef);
        let b = m.stable_id();
        assert_eq!(a, b);
        m.volatile_runtime_address = Some(0xcafe_babe);
        assert_eq!(a, m.stable_id());
    }
}
