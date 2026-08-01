//! Embedded SQLite AST hash cache (CACHE-201 / CACHE-202 baseline).
//!
//! Stores Merkle-style structural hashes with WAL mode enabled.

use anyhow::{Context, Result};
use regex::Regex;
use rusqlite::{params, Connection, OptionalExtension};
use symbotree_core::{AstNode, NodeHash, ParseResult};
use tracing::debug;

const SCHEMA: &str = r#"
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;

CREATE TABLE IF NOT EXISTS files (
    path TEXT PRIMARY KEY,
    language TEXT NOT NULL,
    source_hash TEXT NOT NULL,
    root_hash TEXT NOT NULL,
    node_count INTEGER NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS nodes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    path TEXT NOT NULL,
    node_id INTEGER NOT NULL,
    parent_node_id INTEGER,
    kind TEXT NOT NULL,
    start_byte INTEGER NOT NULL,
    end_byte INTEGER NOT NULL,
    hash TEXT NOT NULL,
    named INTEGER NOT NULL,
    UNIQUE(path, node_id),
    FOREIGN KEY(path) REFERENCES files(path) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_nodes_hash ON nodes(hash);
CREATE INDEX IF NOT EXISTS idx_nodes_path ON nodes(path);
"#;

pub struct AstCache {
    conn: Connection,
}

impl AstCache {
    pub fn open(path: &str) -> Result<Self> {
        let conn = Connection::open(path).with_context(|| format!("opening sqlite db {path}"))?;
        conn.execute_batch(SCHEMA)?;
        Ok(Self { conn })
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(SCHEMA)?;
        Ok(Self { conn })
    }

    pub fn upsert_parse(&mut self, parsed: &ParseResult) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM nodes WHERE path = ?1", params![parsed.path])?;
        tx.execute("DELETE FROM files WHERE path = ?1", params![parsed.path])?;

        tx.execute(
            "INSERT INTO files (path, language, source_hash, root_hash, node_count)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                parsed.path,
                parsed.language.as_str(),
                parsed.source_hash.as_str(),
                parsed.root.hash.as_str(),
                parsed.node_count as i64
            ],
        )?;

        insert_node(&tx, &parsed.path, &parsed.root, None)?;
        tx.commit()?;
        debug!(path = %parsed.path, nodes = parsed.node_count, "cache upsert complete");
        Ok(())
    }

    pub fn root_hash(&self, path: &str) -> Result<Option<NodeHash>> {
        let hash: Option<String> = self
            .conn
            .query_row(
                "SELECT root_hash FROM files WHERE path = ?1",
                params![path],
                |row| row.get(0),
            )
            .optional()?;
        Ok(hash.map(NodeHash))
    }

    pub fn node_hashes(&self, path: &str) -> Result<Vec<(u64, String, NodeHash)>> {
        let mut stmt = self.conn.prepare(
            "SELECT node_id, kind, hash FROM nodes WHERE path = ?1 ORDER BY node_id ASC",
        )?;
        let rows = stmt.query_map(params![path], |row| {
            Ok((
                row.get::<_, i64>(0)? as u64,
                row.get::<_, String>(1)?,
                NodeHash(row.get(2)?),
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Mask obvious credential-like literals with deterministic `#CRED_*` tokens.
    pub fn mask_secrets(source: &str) -> String {
        let re = credential_regex();
        re.replace_all(source, |caps: &regex::Captures| {
            format!("#CRED_{}", short_hash(&caps[0]))
        })
        .into_owned()
    }
}

fn insert_node(
    tx: &rusqlite::Transaction<'_>,
    path: &str,
    node: &AstNode,
    parent: Option<u64>,
) -> Result<()> {
    tx.execute(
        "INSERT INTO nodes (path, node_id, parent_node_id, kind, start_byte, end_byte, hash, named)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            path,
            node.id as i64,
            parent.map(|p| p as i64),
            node.kind,
            node.start_byte as i64,
            node.end_byte as i64,
            node.hash.as_str(),
            node.named as i64
        ],
    )?;
    for child in &node.children {
        insert_node(tx, path, child, Some(node.id))?;
    }
    Ok(())
}

fn short_hash(value: &str) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(value.as_bytes());
    hex::encode(&digest[..3])
}

fn credential_regex() -> Regex {
    // Common cloud/API key shapes intercepted at the parser boundary (CACHE-203).
    Regex::new(r#"(?i)(?:api[_-]?key|secret|token|password)\s*[:=]\s*['"][^'"]{8,}['"]"#)
        .expect("valid credential regex")
}

#[cfg(test)]
mod tests {
    use super::*;
    use symbotree_core::{Language, NodeHash};

    fn sample_parse() -> ParseResult {
        let child = AstNode {
            id: 1,
            kind: "identifier".into(),
            start_byte: 4,
            end_byte: 7,
            start_row: 0,
            start_column: 4,
            end_row: 0,
            end_column: 7,
            named: true,
            children: vec![],
            hash: NodeHash::from_bytes(b"identifier"),
        };
        let root = AstNode {
            id: 0,
            kind: "module".into(),
            start_byte: 0,
            end_byte: 10,
            start_row: 0,
            start_column: 0,
            end_row: 0,
            end_column: 10,
            named: true,
            children: vec![child],
            hash: NodeHash::from_bytes(b"module"),
        };
        ParseResult {
            path: "sample.py".into(),
            language: Language::Python,
            root,
            node_count: 2,
            source_hash: NodeHash::from_bytes(b"source"),
        }
    }

    #[test]
    fn upsert_and_read_root_hash() {
        let mut cache = AstCache::open_in_memory().unwrap();
        let parsed = sample_parse();
        cache.upsert_parse(&parsed).unwrap();
        let hash = cache.root_hash("sample.py").unwrap().unwrap();
        assert_eq!(hash, parsed.root.hash);
        assert_eq!(cache.node_hashes("sample.py").unwrap().len(), 2);
    }

    #[test]
    fn masks_api_keys() {
        let src = r#"api_key = "sk-live-abcdefghijklmnopqrstuvwxyz""#;
        let masked = AstCache::mask_secrets(src);
        assert!(masked.contains("#CRED_"));
        assert!(!masked.contains("sk-live-"));
    }
}
