//! WORLD-4011 second-pass: resolve call/import names into other files.
//!
//! Does **not** parse. Walks the cached ident index + parent links
//! (KERNEL-4201 one-parse-per-epoch). 0 hits drop; 1 unique other-file hit
//! is INFERRED (EXTRACTED when an import AST names that module); N>1 is
//! AMBIGUOUS and never a surgery or roam hop.

use anyhow::{Context, Result};
use rusqlite::params;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use symbotree_core::{AsgEdgeType, EdgeConfidence};

use crate::{AstCache, CachedAsgEdge, IDENT_CALL_KINDS, IDENT_DECL_KINDS, IDENT_LEAF_KINDS};

const USE_KINDS: &[&str] = &[
    "use_declaration",
    "use_as_clause",
    "import_statement",
    "import_from_statement",
    "import_declaration",
    "using_directive",
];

/// Reply honesty parallel to `context_loss`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct EdgeHonesty {
    pub extracted_n: usize,
    pub inferred_n: usize,
    pub ambiguous_n: usize,
}

impl EdgeHonesty {
    pub fn to_json(self) -> serde_json::Value {
        serde_json::json!({
            "extracted_n": self.extracted_n,
            "inferred_n": self.inferred_n,
            "ambiguous_n": self.ambiguous_n,
        })
    }
}

#[derive(Clone)]
struct FlatNode {
    node_id: u64,
    parent: Option<u64>,
    kind: String,
    ident: Option<String>,
}

#[derive(Clone)]
struct DeclHit {
    path: String,
    node_id: u64,
}

/// Import of `name` whose use/import tree also mentioned these path stems.
struct ImportedName {
    name: String,
    stems: HashSet<String>,
    use_node_id: u64,
}

/// Second pass over cached files. No Tree-sitter. Fail-closed on bad confidence.
pub fn resolve_cross_file_edges(cache: &mut AstCache) -> Result<EdgeHonesty> {
    cache.resolve_cross_file_edges()
}

impl AstCache {
    /// Resolve unresolved call/import identifiers against the named-decl index.
    pub fn resolve_cross_file_edges(&mut self) -> Result<EdgeHonesty> {
        let files = self.cached_file_paths()?;
        let mut by_path: HashMap<String, Vec<FlatNode>> = HashMap::new();
        for path in &files {
            by_path.insert(path.clone(), self.flat_nodes(path)?);
        }

        let mut decls_by_ident: HashMap<String, Vec<DeclHit>> = HashMap::new();
        for (path, nodes) in &by_path {
            for n in nodes {
                if let Some(ident) = n.ident.as_deref() {
                    if IDENT_DECL_KINDS.iter().any(|k| n.kind == *k) {
                        decls_by_ident
                            .entry(ident.to_string())
                            .or_default()
                            .push(DeclHit {
                                path: path.clone(),
                                node_id: n.node_id,
                            });
                    }
                }
            }
        }

        let mut planned: Vec<PlannedEdge> = Vec::new();
        let mut ordinal = 0i64;
        for (path, nodes) in &by_path {
            let by_id: HashMap<u64, &FlatNode> = nodes.iter().map(|n| (n.node_id, n)).collect();
            let local_decls: HashSet<&str> = nodes
                .iter()
                .filter(|n| IDENT_DECL_KINDS.iter().any(|k| n.kind == *k))
                .filter_map(|n| n.ident.as_deref())
                .collect();
            let imports = collect_imports(nodes, &by_id);

            for n in nodes {
                if !IDENT_CALL_KINDS.iter().any(|k| n.kind == *k) {
                    continue;
                }
                let Some(name) = n.ident.as_deref() else {
                    continue;
                };
                if local_decls.contains(name) {
                    continue;
                }
                let foreign: Vec<&DeclHit> = decls_by_ident
                    .get(name)
                    .map(|hits| hits.iter().filter(|d| d.path != *path).collect())
                    .unwrap_or_default();

                let import = imports.iter().find(|im| im.name == name);
                match (foreign.len(), import) {
                    (0, _) => {}
                    (1, Some(im)) => {
                        let hit = foreign[0];
                        planned.push(plan_edge(
                            path,
                            n,
                            hit,
                            AsgEdgeType::Calls,
                            EdgeConfidence::Extracted,
                            ordinal,
                        ));
                        ordinal += 1;
                        planned.push(plan_edge(
                            path,
                            by_id.get(&im.use_node_id).copied().unwrap_or(n),
                            hit,
                            AsgEdgeType::Imports,
                            EdgeConfidence::Extracted,
                            ordinal,
                        ));
                        ordinal += 1;
                    }
                    (1, None) => {
                        planned.push(plan_edge(
                            path,
                            n,
                            foreign[0],
                            AsgEdgeType::Calls,
                            EdgeConfidence::Inferred,
                            ordinal,
                        ));
                        ordinal += 1;
                    }
                    (_, Some(im)) => {
                        let matched: Vec<&DeclHit> = foreign
                            .iter()
                            .copied()
                            .filter(|d| stem_matches(&d.path, &im.stems))
                            .collect();
                        if matched.len() == 1 {
                            let hit = matched[0];
                            planned.push(plan_edge(
                                path,
                                n,
                                hit,
                                AsgEdgeType::Calls,
                                EdgeConfidence::Extracted,
                                ordinal,
                            ));
                            ordinal += 1;
                            planned.push(plan_edge(
                                path,
                                by_id.get(&im.use_node_id).copied().unwrap_or(n),
                                hit,
                                AsgEdgeType::Imports,
                                EdgeConfidence::Extracted,
                                ordinal,
                            ));
                            ordinal += 1;
                        } else {
                            planned.push(ambiguous_stub(path, n, ordinal));
                            ordinal += 1;
                        }
                    }
                    (_, None) => {
                        planned.push(ambiguous_stub(path, n, ordinal));
                        ordinal += 1;
                    }
                }
            }
        }

        let mut seen: HashSet<(String, u64, String, u64, &'static str)> = HashSet::new();
        planned.retain(|e| {
            seen.insert((
                e.from_path.clone(),
                e.from_node_id,
                e.to_path.clone(),
                e.to_node_id,
                e.edge_type.as_str(),
            ))
        });

        self.persist_cross_file_edges(&planned)?;
        self.edge_honesty()
    }

    pub fn edge_honesty(&self) -> Result<EdgeHonesty> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT COALESCE(confidence, 'EXTRACTED'), COUNT(*)
            FROM edges
            WHERE edge_type != 'ast_child'
            GROUP BY COALESCE(confidence, 'EXTRACTED')
            "#,
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? as usize))
        })?;
        let mut honesty = EdgeHonesty::default();
        for row in rows {
            let (conf, n) = row?;
            match EdgeConfidence::parse(&conf) {
                Some(EdgeConfidence::Extracted) => honesty.extracted_n += n,
                Some(EdgeConfidence::Inferred) => honesty.inferred_n += n,
                Some(EdgeConfidence::Ambiguous) => honesty.ambiguous_n += n,
                None => anyhow::bail!("WORLD-4011 fail-closed: unknown edges.confidence `{conf}`"),
            }
        }
        Ok(honesty)
    }

    pub fn cached_file_paths(&self) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare("SELECT path FROM files ORDER BY path")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    fn flat_nodes(&self, path: &str) -> Result<Vec<FlatNode>> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT node_id, parent_node_id, kind, ident
            FROM nodes
            WHERE path = ?1
            ORDER BY node_id ASC
            "#,
        )?;
        let rows = stmt.query_map(params![path], |row| {
            Ok(FlatNode {
                node_id: row.get::<_, i64>(0)? as u64,
                parent: row.get::<_, Option<i64>>(1)?.map(|p| p as u64),
                kind: row.get(2)?,
                ident: row.get(3)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    fn persist_cross_file_edges(&mut self, edges: &[PlannedEdge]) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM edges WHERE edge_type IN ('calls', 'inherits', 'mixes_in')",
            [],
        )?;
        // Same-language imports are WORLD-4011; PARSER-104 FFI imports are
        // cross-language and must survive.
        tx.execute(
            r#"
            DELETE FROM edges
            WHERE id IN (
                SELECT e.id FROM edges e
                JOIN nodes p ON p.id = e.parent_id
                JOIN files pf ON pf.path = p.path
                JOIN nodes c ON c.id = e.child_id
                JOIN files cf ON cf.path = c.path
                WHERE e.edge_type = 'imports' AND pf.language = cf.language
            )
            "#,
            [],
        )?;

        {
            let mut insert = tx.prepare(
                "INSERT INTO edges (path, parent_id, child_id, ordinal, edge_type, confidence)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for edge in edges {
                if edge.edge_type.as_str() == AsgEdgeType::AST_CHILD {
                    anyhow::bail!("refusing to store ast_child via cross-file resolver");
                }
                let parent_id: i64 = tx
                    .query_row(
                        "SELECT id FROM nodes INDEXED BY idx_nodes_path_node_id
                         WHERE path = ?1 AND node_id = ?2",
                        params![edge.from_path, edge.from_node_id as i64],
                        |row| row.get(0),
                    )
                    .with_context(|| {
                        format!(
                            "cross-file edge from {}.{} missing from cache",
                            edge.from_path, edge.from_node_id
                        )
                    })?;
                let child_id: i64 = tx
                    .query_row(
                        "SELECT id FROM nodes INDEXED BY idx_nodes_path_node_id
                         WHERE path = ?1 AND node_id = ?2",
                        params![edge.to_path, edge.to_node_id as i64],
                        |row| row.get(0),
                    )
                    .with_context(|| {
                        format!(
                            "cross-file edge to {}.{} missing from cache",
                            edge.to_path, edge.to_node_id
                        )
                    })?;
                insert.execute(params![
                    edge.from_path,
                    parent_id,
                    child_id,
                    edge.ordinal,
                    edge.edge_type.as_str(),
                    edge.confidence.as_str()
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }
}

struct PlannedEdge {
    edge_type: AsgEdgeType,
    from_path: String,
    from_node_id: u64,
    to_path: String,
    to_node_id: u64,
    ordinal: i64,
    confidence: EdgeConfidence,
}

fn plan_edge(
    from_path: &str,
    from: &FlatNode,
    to: &DeclHit,
    edge_type: AsgEdgeType,
    confidence: EdgeConfidence,
    ordinal: i64,
) -> PlannedEdge {
    PlannedEdge {
        edge_type,
        from_path: from_path.to_string(),
        from_node_id: from.node_id,
        to_path: to.path.clone(),
        to_node_id: to.node_id,
        ordinal,
        confidence,
    }
}

fn ambiguous_stub(from_path: &str, from: &FlatNode, ordinal: i64) -> PlannedEdge {
    PlannedEdge {
        edge_type: AsgEdgeType::Calls,
        from_path: from_path.to_string(),
        from_node_id: from.node_id,
        to_path: from_path.to_string(),
        to_node_id: from.node_id,
        ordinal,
        confidence: EdgeConfidence::Ambiguous,
    }
}

fn collect_imports(nodes: &[FlatNode], by_id: &HashMap<u64, &FlatNode>) -> Vec<ImportedName> {
    let mut out = Vec::new();
    for n in nodes {
        if !USE_KINDS.iter().any(|k| n.kind == *k) {
            continue;
        }
        let mut idents: Vec<(u64, String)> = Vec::new();
        collect_descendant_idents(n.node_id, nodes, &mut idents);
        if idents.is_empty() {
            continue;
        }
        let stems: HashSet<String> = idents.iter().map(|(_, s)| s.clone()).collect();
        // Last identifier in a `use crate::b::foo` tree is the imported name.
        if let Some((_, name)) = idents.last() {
            let mut name_stems = stems.clone();
            name_stems.remove(name);
            out.push(ImportedName {
                name: name.clone(),
                stems: name_stems,
                use_node_id: n.node_id,
            });
        }
        // `use crate::b::{foo, bar}` — every leaf ident is imported.
        for (_, name) in &idents {
            if IDENT_LEAF_KINDS
                .iter()
                .any(|k| by_id.get(&n.node_id).map(|u| u.kind == *k).unwrap_or(false))
            {
                continue;
            }
            let mut name_stems = stems.clone();
            name_stems.remove(name);
            if !out
                .iter()
                .any(|im| im.name == *name && im.use_node_id == n.node_id)
            {
                out.push(ImportedName {
                    name: name.clone(),
                    stems: name_stems,
                    use_node_id: n.node_id,
                });
            }
        }
    }
    out
}

fn collect_descendant_idents(root: u64, nodes: &[FlatNode], out: &mut Vec<(u64, String)>) {
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        for n in nodes {
            if n.parent == Some(id) {
                if IDENT_LEAF_KINDS.iter().any(|k| n.kind == *k) {
                    if let Some(ident) = n.ident.as_ref() {
                        out.push((n.node_id, ident.clone()));
                    }
                }
                stack.push(n.node_id);
            }
        }
    }
    out.sort_by_key(|(id, _)| *id);
}

fn stem_matches(path: &str, stems: &HashSet<String>) -> bool {
    let stem = Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if stem.is_empty() {
        return false;
    }
    stems.iter().any(|s| s == stem)
}

/// Compact STREAM markers for roam/quest/travel. Never emits AMBIGUOUS hops.
pub fn compact_cross_file_markers(
    edges: &[CachedAsgEdge],
    include_inferred: bool,
    cap: usize,
) -> serde_json::Value {
    let mut out = Vec::new();
    for e in edges {
        if !e.is_traversable(include_inferred) {
            continue;
        }
        if e.edge_type != AsgEdgeType::Calls.as_str()
            && e.edge_type != AsgEdgeType::Imports.as_str()
            && e.edge_type != AsgEdgeType::Inherits.as_str()
            && e.edge_type != AsgEdgeType::MixesIn.as_str()
        {
            continue;
        }
        out.push(serde_json::json!({
            "op": format!("op[{}]", e.edge_type),
            "confidence": e.confidence,
            "from": {
                "path": e.from_path,
                "node_id": e.from_node_id,
                "hash": e.from_hash,
            },
            "to": {
                "path": e.to_path,
                "node_id": e.to_node_id,
                "hash": e.to_hash,
            },
        }));
        if out.len() >= cap {
            break;
        }
    }
    serde_json::Value::Array(out)
}
