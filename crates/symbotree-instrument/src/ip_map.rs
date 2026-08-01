//! Instruction-pointer → `H_node` hash map (INSTRUMENT-601).
//!
//! Dynamically links the physical binary execution address of an attached
//! userspace probe back to the static AST node hash stored in the SQLite
//! AST cache. A single IP (e.g. a shared `malloc` PLT stub) may link to
//! multiple designated AST hashes when several call sites share a symbol.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use symbotree_core::NodeHash;

/// One IP → AST linkage entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IpMapEntry {
    /// Virtual address (instruction pointer) inside the target binary.
    pub ip: u64,
    /// Structural `H_node` from CACHE-201 / CACHE-202.
    pub node_hash: NodeHash,
    /// Source path that owns the AST node.
    pub path: String,
    /// Tree-sitter node id within `path`.
    pub node_id: u64,
    /// ELF / dynamic symbol the probe was attached to.
    pub symbol: String,
    /// High-risk classification label (`memory_allocation`, …).
    pub risk_kind: String,
}

/// Successful lookup payload (borrowed view over [`IpMapEntry`] fields).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IpLookup {
    pub ip: u64,
    pub node_hash: NodeHash,
    pub path: String,
    pub node_id: u64,
    pub symbol: String,
    pub risk_kind: String,
}

impl From<&IpMapEntry> for IpLookup {
    fn from(e: &IpMapEntry) -> Self {
        Self {
            ip: e.ip,
            node_hash: e.node_hash.clone(),
            path: e.path.clone(),
            node_id: e.node_id,
            symbol: e.symbol.clone(),
            risk_kind: e.risk_kind.clone(),
        }
    }
}

/// Concurrent IP → `H_node` map shared by the monitoring daemon / probe engine.
#[derive(Debug, Default, Clone)]
pub struct IpHashMap {
    inner: Arc<RwLock<HashMap<u64, Vec<IpMapEntry>>>>,
}

impl IpHashMap {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.inner
            .read()
            .map(|g| g.values().map(|v| v.len()).sum())
            .unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Insert a linkage for `entry.ip` (multiple AST hashes per IP allowed).
    pub fn insert(&self, entry: IpMapEntry) {
        if let Ok(mut guard) = self.inner.write() {
            let bucket = guard.entry(entry.ip).or_default();
            if !bucket.iter().any(|e| {
                e.node_id == entry.node_id && e.node_hash == entry.node_hash && e.path == entry.path
            }) {
                bucket.push(entry);
            }
        }
    }

    /// Look up the first AST hash for a physical instruction pointer.
    pub fn lookup(&self, ip: u64) -> Option<IpLookup> {
        let guard = self.inner.read().ok()?;
        guard.get(&ip).and_then(|v| v.first()).map(IpLookup::from)
    }

    /// Look up every AST hash linked to `ip`.
    pub fn lookup_all(&self, ip: u64) -> Vec<IpLookup> {
        let Ok(guard) = self.inner.read() else {
            return Vec::new();
        };
        guard
            .get(&ip)
            .map(|v| v.iter().map(IpLookup::from).collect())
            .unwrap_or_default()
    }

    /// Resolve by structural hash (inverse index used by daemon queries).
    pub fn by_node_hash(&self, hash: &NodeHash) -> Vec<IpLookup> {
        let Ok(guard) = self.inner.read() else {
            return Vec::new();
        };
        guard
            .values()
            .flat_map(|v| v.iter())
            .filter(|e| &e.node_hash == hash)
            .map(IpLookup::from)
            .collect()
    }

    pub fn entries(&self) -> Vec<IpMapEntry> {
        let Ok(guard) = self.inner.read() else {
            return Vec::new();
        };
        guard.values().flat_map(|v| v.iter().cloned()).collect()
    }

    pub fn clear(&self) {
        if let Ok(mut guard) = self.inner.write() {
            guard.clear();
        }
    }

    pub fn remove_ips(&self, ips: &[u64]) {
        if let Ok(mut guard) = self.inner.write() {
            for ip in ips {
                guard.remove(ip);
            }
        }
    }

    /// True when `ip` links to the given structural hash.
    pub fn links(&self, ip: u64, hash: &NodeHash) -> bool {
        self.lookup_all(ip).iter().any(|l| &l.node_hash == hash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_ip_to_hash() {
        let map = IpHashMap::new();
        let hash = NodeHash::from_bytes(b"probe-site");
        map.insert(IpMapEntry {
            ip: 0x0040_1230,
            node_hash: hash.clone(),
            path: "samples/instrument/risk_sites.cpp".into(),
            node_id: 42,
            symbol: "malloc".into(),
            risk_kind: "memory_allocation".into(),
        });
        let hit = map.lookup(0x0040_1230).expect("lookup");
        assert_eq!(hit.node_hash, hash);
        assert_eq!(map.by_node_hash(&hash).len(), 1);
    }

    #[test]
    fn allows_multiple_hashes_per_ip() {
        let map = IpHashMap::new();
        let h1 = NodeHash::from_bytes(b"site-a");
        let h2 = NodeHash::from_bytes(b"site-b");
        map.insert(IpMapEntry {
            ip: 0x1000,
            node_hash: h1.clone(),
            path: "a.cpp".into(),
            node_id: 1,
            symbol: "malloc".into(),
            risk_kind: "memory_allocation".into(),
        });
        map.insert(IpMapEntry {
            ip: 0x1000,
            node_hash: h2.clone(),
            path: "a.cpp".into(),
            node_id: 2,
            symbol: "malloc".into(),
            risk_kind: "memory_allocation".into(),
        });
        assert_eq!(map.lookup_all(0x1000).len(), 2);
        assert!(map.links(0x1000, &h1));
        assert!(map.links(0x1000, &h2));
    }
}
