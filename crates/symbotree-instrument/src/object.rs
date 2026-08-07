//! Heap object identity & lifecycle tracking (INSTRUMENT-602).
//!
//! Maps raw heap addresses (e.g. `0x7f8a90…`) onto structural AST identifiers
//! (`#OBJ_SessionContext` / `H_node`) and monitors whether the object is freed
//! before its structural lifecycle ends.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use symbotree_core::NodeHash;

/// Runtime / simulated state of a tracked heap object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObjectState {
    /// Allocation observed; free not yet seen.
    Live,
    /// Matching free observed within the structural lifecycle.
    Freed,
    /// Remained un-freed past the structural lifecycle (orphaned / leaked).
    Orphaned,
}

/// Classification of a heap lifecycle event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObjectEventKind {
    Alloc,
    Free,
    LifecycleEnd,
}

/// One heap lifecycle event linked back to an AST site.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectEvent {
    pub kind: ObjectEventKind,
    pub heap_addr: u64,
    pub object_id: String,
    pub node_hash: NodeHash,
    pub path: String,
    pub node_id: u64,
    pub symbol: String,
    /// Instruction pointer that produced the event (when known).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip: Option<u64>,
}

/// Tracked heap object with structural AST identity.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeapObject {
    /// Raw heap address (e.g. `0x7f8a901234`).
    pub heap_addr: u64,
    /// Structural object identifier (e.g. `#OBJ_SessionContext`).
    pub object_id: String,
    /// Allocation-site `H_node` from CACHE-201 / CACHE-202.
    pub alloc_node_hash: NodeHash,
    pub path: String,
    pub alloc_node_id: u64,
    pub alloc_symbol: String,
    /// Probe IP that recorded the allocation, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alloc_ip: Option<u64>,
    pub state: ObjectState,
    /// Structural node whose exit closes the object's lifecycle
    /// (typically a `try_statement` or enclosing function).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lifecycle_node_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lifecycle_node_hash: Option<NodeHash>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lifecycle_kind: Option<String>,
}

impl HeapObject {
    pub fn is_orphaned(&self) -> bool {
        self.state == ObjectState::Orphaned
    }
}

/// Concurrent heap-address → structural object store.
#[derive(Debug, Default, Clone)]
pub struct ObjectTraceStore {
    inner: Arc<RwLock<HashMap<u64, HeapObject>>>,
    events: Arc<RwLock<Vec<ObjectEvent>>>,
}

impl ObjectTraceStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.inner.read().map(|g| g.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn clear(&self) {
        if let Ok(mut guard) = self.inner.write() {
            guard.clear();
        }
        if let Ok(mut guard) = self.events.write() {
            guard.clear();
        }
    }

    /// Record an allocation at `heap_addr` linked to structural identity.
    pub fn record_alloc(&self, object: HeapObject) {
        let event = ObjectEvent {
            kind: ObjectEventKind::Alloc,
            heap_addr: object.heap_addr,
            object_id: object.object_id.clone(),
            node_hash: object.alloc_node_hash.clone(),
            path: object.path.clone(),
            node_id: object.alloc_node_id,
            symbol: object.alloc_symbol.clone(),
            ip: object.alloc_ip,
        };
        if let Ok(mut guard) = self.inner.write() {
            guard.insert(object.heap_addr, object);
        }
        if let Ok(mut guard) = self.events.write() {
            guard.push(event);
        }
    }

    /// Record a free for `heap_addr`. Returns true when a live object was freed.
    pub fn record_free(
        &self,
        heap_addr: u64,
        node_hash: NodeHash,
        path: &str,
        node_id: u64,
        symbol: &str,
        ip: Option<u64>,
    ) -> bool {
        let mut freed = false;
        let mut object_id = String::new();
        if let Ok(mut guard) = self.inner.write() {
            if let Some(obj) = guard.get_mut(&heap_addr) {
                if obj.state == ObjectState::Live {
                    obj.state = ObjectState::Freed;
                    object_id = obj.object_id.clone();
                    freed = true;
                }
            }
        }
        if freed {
            if let Ok(mut guard) = self.events.write() {
                guard.push(ObjectEvent {
                    kind: ObjectEventKind::Free,
                    heap_addr,
                    object_id,
                    node_hash,
                    path: path.to_string(),
                    node_id,
                    symbol: symbol.to_string(),
                    ip,
                });
            }
        }
        freed
    }

    /// Close the structural lifecycle for objects bound to `lifecycle_node_id`.
    /// Live objects become [`ObjectState::Orphaned`].
    /// CLOUD-1611 R5: keep one orphan per `(object_id, alloc_node_hash)`.
    pub fn end_lifecycle(&self, lifecycle_node_id: u64) -> Vec<HeapObject> {
        let mut orphaned = Vec::new();
        if let Ok(mut guard) = self.inner.write() {
            let mut newly: Vec<(u64, HeapObject)> = Vec::new();
            for (addr, obj) in guard.iter_mut() {
                if obj.state == ObjectState::Live
                    && obj.lifecycle_node_id == Some(lifecycle_node_id)
                {
                    obj.state = ObjectState::Orphaned;
                    newly.push((*addr, obj.clone()));
                }
            }
            for (addr, obj) in &newly {
                // Drop prior orphans with the same structural identity.
                let drop_keys: Vec<u64> = guard
                    .iter()
                    .filter(|(a, o)| {
                        **a != *addr
                            && o.state == ObjectState::Orphaned
                            && o.object_id == obj.object_id
                            && o.alloc_node_hash == obj.alloc_node_hash
                    })
                    .map(|(a, _)| *a)
                    .collect();
                for k in drop_keys {
                    guard.remove(&k);
                }
                orphaned.push(obj.clone());
                if let Ok(mut events) = self.events.write() {
                    events.push(ObjectEvent {
                        kind: ObjectEventKind::LifecycleEnd,
                        heap_addr: obj.heap_addr,
                        object_id: obj.object_id.clone(),
                        node_hash: obj
                            .lifecycle_node_hash
                            .clone()
                            .unwrap_or_else(|| obj.alloc_node_hash.clone()),
                        path: obj.path.clone(),
                        node_id: lifecycle_node_id,
                        symbol: obj
                            .lifecycle_kind
                            .clone()
                            .unwrap_or_else(|| "lifecycle_end".into()),
                        ip: None,
                    });
                }
            }
        }
        orphaned
    }

    /// Force-mark a live object orphaned (exception-path leak).
    /// CLOUD-1611 R5: upsert by `(object_id, alloc_node_hash)`.
    pub fn mark_orphaned(&self, heap_addr: u64) -> Option<HeapObject> {
        let Ok(mut guard) = self.inner.write() else {
            return None;
        };
        let obj = guard.get_mut(&heap_addr)?;
        if obj.state == ObjectState::Live {
            obj.state = ObjectState::Orphaned;
        }
        let identity = (obj.object_id.clone(), obj.alloc_node_hash.clone());
        let snap = obj.clone();
        let drop_keys: Vec<u64> = guard
            .iter()
            .filter(|(a, o)| {
                **a != heap_addr
                    && o.state == ObjectState::Orphaned
                    && o.object_id == identity.0
                    && o.alloc_node_hash == identity.1
            })
            .map(|(a, _)| *a)
            .collect();
        for k in drop_keys {
            guard.remove(&k);
        }
        Some(snap)
    }

    pub fn lookup(&self, heap_addr: u64) -> Option<HeapObject> {
        self.inner.read().ok()?.get(&heap_addr).cloned()
    }

    pub fn by_object_id(&self, object_id: &str) -> Vec<HeapObject> {
        let Ok(guard) = self.inner.read() else {
            return Vec::new();
        };
        guard
            .values()
            .filter(|o| o.object_id == object_id)
            .cloned()
            .collect()
    }

    pub fn orphaned(&self) -> Vec<HeapObject> {
        let Ok(guard) = self.inner.read() else {
            return Vec::new();
        };
        guard
            .values()
            .filter(|o| o.state == ObjectState::Orphaned)
            .cloned()
            .collect()
    }

    /// CLOUD-1611 R5: orphans deduped by structural identity
    /// `(object_id, alloc_node_hash)`, keeping the first observed heap_addr.
    pub fn orphaned_deduped(&self) -> Vec<HeapObject> {
        let mut by_key: HashMap<(String, String), HeapObject> = HashMap::new();
        for orphan in self.orphaned() {
            let key = (orphan.object_id.clone(), orphan.alloc_node_hash.0.clone());
            by_key.entry(key).or_insert(orphan);
        }
        let mut out: Vec<_> = by_key.into_values().collect();
        out.sort_by(|a, b| {
            a.object_id
                .cmp(&b.object_id)
                .then_with(|| a.alloc_node_hash.0.cmp(&b.alloc_node_hash.0))
        });
        out
    }

    pub fn objects(&self) -> Vec<HeapObject> {
        let Ok(guard) = self.inner.read() else {
            return Vec::new();
        };
        guard.values().cloned().collect()
    }

    pub fn events(&self) -> Vec<ObjectEvent> {
        self.events.read().map(|g| g.clone()).unwrap_or_default()
    }
}

/// Build a structural object id such as `#OBJ_SessionContext`.
pub fn object_id_for(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.starts_with("#OBJ_") {
        return trimmed.to_string();
    }
    let base = trimmed
        .rsplit("::")
        .next()
        .unwrap_or(trimmed)
        .trim_start_matches('#');
    // allocate_SessionContext / AllocateSessionContext → SessionContext
    let stripped = base
        .strip_prefix("allocate_")
        .or_else(|| base.strip_prefix("Allocate"))
        .or_else(|| base.strip_prefix("allocate"))
        .or_else(|| base.strip_prefix("new_"))
        .or_else(|| base.strip_prefix("create_"))
        .unwrap_or(base);
    let cleaned = stripped.trim_matches('_');
    if cleaned.is_empty() {
        format!("#OBJ_{base}")
    } else {
        // Prefer PascalCase type tokens (SessionContext) over buffer helpers.
        format!("#OBJ_{cleaned}")
    }
}

/// Prefer a typed structural name over a generic allocator helper.
pub fn prefer_typed_object_id(type_name: Option<&str>, alloc_symbol: &str) -> String {
    if let Some(ty) = type_name.map(str::trim).filter(|s| !s.is_empty()) {
        if !matches!(
            ty,
            "void" | "auto" | "int" | "char" | "size_t" | "unsigned" | "long"
        ) {
            return object_id_for(ty);
        }
    }
    let id = object_id_for(alloc_symbol);
    // allocate_buffer alone is too generic — keep it, callers may override.
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn object_id_formats_session_context() {
        assert_eq!(object_id_for("SessionContext"), "#OBJ_SessionContext");
        assert_eq!(
            object_id_for("allocate_SessionContext"),
            "#OBJ_SessionContext"
        );
        assert_eq!(object_id_for("#OBJ_Foo"), "#OBJ_Foo");
    }

    #[test]
    fn traces_alloc_free_and_orphan() {
        let store = ObjectTraceStore::new();
        let hash = NodeHash::from_bytes(b"alloc-site");
        store.record_alloc(HeapObject {
            heap_addr: 0x7f8a_9012_3400,
            object_id: "#OBJ_SessionContext".into(),
            alloc_node_hash: hash.clone(),
            path: "samples/instrument/exception_leak.cpp".into(),
            alloc_node_id: 10,
            alloc_symbol: "allocate_buffer".into(),
            alloc_ip: Some(0x401000),
            state: ObjectState::Live,
            lifecycle_node_id: Some(148),
            lifecycle_node_hash: Some(NodeHash::from_bytes(b"try")),
            lifecycle_kind: Some("try_statement".into()),
        });
        assert_eq!(
            store.lookup(0x7f8a_9012_3400).unwrap().state,
            ObjectState::Live
        );
        let orphaned = store.end_lifecycle(148);
        assert_eq!(orphaned.len(), 1);
        assert!(orphaned[0].is_orphaned());
        assert_eq!(orphaned[0].object_id, "#OBJ_SessionContext");
        assert_eq!(orphaned[0].alloc_node_hash, hash);
    }
}
