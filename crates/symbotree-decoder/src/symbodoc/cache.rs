//! ClaimCache — SQLite persistence dual of AstCache (SYMBODOC-3802).
//!
//! [Algorithmic Master]: insert/lookup \(O(1)\) expected via primary key +
//! `h_claim` index (hash map semantics on SQLite). Ambiguity enumeration
//! \(O(k)\) for \(k\) matches. Evidence stored as offsets only.

use rusqlite::{params, Connection, OptionalExtension};
use thiserror::Error;

use super::claim::{Claim, ClaimModality, EvidenceSpan, SourceKind};

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS claim_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS claims (
    id INTEGER PRIMARY KEY,
    path TEXT NOT NULL,
    version_pin TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    h_claim TEXT NOT NULL,
    modality TEXT NOT NULL,
    source_kind TEXT NOT NULL,
    pred TEXT NOT NULL,
    args_json TEXT NOT NULL,
    compact TEXT NOT NULL,
    evidence_start INTEGER NOT NULL,
    evidence_end INTEGER NOT NULL,
    token_cost INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_claims_h_claim ON claims(h_claim);
CREATE INDEX IF NOT EXISTS idx_claims_corpus ON claims(path, version_pin, content_hash);
"#;

const SCHEMA_VERSION: &str = "1";

#[derive(Debug, Error)]
pub enum ClaimCacheError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("unknown modality {0}")]
    UnknownModality(String),
    #[error("unknown source_kind {0}")]
    UnknownSourceKind(String),
}

/// EC10 / CTXPACK-1803 dual: ambiguous \(H_{claim}\) without `node_id`.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CiteError {
    #[error("ambiguous H_claim {h_claim}: {match_count} matches; pass node_id to select")]
    Ambiguous {
        h_claim: String,
        match_count: usize,
        candidates: Vec<u64>,
    },
    #[error("H_claim {h_claim} not found")]
    NotFound { h_claim: String },
}

/// Content-addressed claim store keyed by `(path, version_pin, content_hash)`.
pub struct ClaimCache {
    conn: Connection,
}

type ClaimRowParts = (
    u64,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    usize,
    usize,
    usize,
);

impl ClaimCache {
    pub fn open(path: &str) -> Result<Self, ClaimCacheError> {
        let conn = Connection::open(path)?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> Result<Self, ClaimCacheError> {
        let conn = Connection::open_in_memory()?;
        Self::init(conn)
    }

    fn init(conn: Connection) -> Result<Self, ClaimCacheError> {
        conn.execute_batch(SCHEMA)?;
        conn.execute(
            "INSERT INTO claim_meta (key, value) VALUES ('schema_version', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![SCHEMA_VERSION],
        )?;
        Ok(Self { conn })
    }

    /// Warm skip: corpus pin already populated ⇒ no re-admit needed.
    pub fn warm_skip(
        &self,
        path: &str,
        version_pin: &str,
        content_hash: &str,
    ) -> Result<bool, ClaimCacheError> {
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM claims
             WHERE path = ?1 AND version_pin = ?2 AND content_hash = ?3",
            params![path, version_pin, content_hash],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }

    /// Upsert one claim. \(O(1)\) expected.
    pub fn upsert(&mut self, claim: &Claim) -> Result<(), ClaimCacheError> {
        let args_json = serde_json::to_string(&claim.args)?;
        self.conn.execute(
            "INSERT INTO claims (
                id, path, version_pin, content_hash, h_claim, modality, source_kind,
                pred, args_json, compact, evidence_start, evidence_end, token_cost
             ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)
             ON CONFLICT(id) DO UPDATE SET
                path=excluded.path,
                version_pin=excluded.version_pin,
                content_hash=excluded.content_hash,
                h_claim=excluded.h_claim,
                modality=excluded.modality,
                source_kind=excluded.source_kind,
                pred=excluded.pred,
                args_json=excluded.args_json,
                compact=excluded.compact,
                evidence_start=excluded.evidence_start,
                evidence_end=excluded.evidence_end,
                token_cost=excluded.token_cost",
            params![
                claim.id as i64,
                claim.evidence.path,
                claim.version_pin,
                claim.evidence.content_hash,
                claim.h_claim,
                claim.modality.as_str(),
                claim.source_kind.as_str(),
                claim.pred,
                args_json,
                claim.compact,
                claim.evidence.start_byte as i64,
                claim.evidence.end_byte as i64,
                claim.token_cost as i64,
            ],
        )?;
        Ok(())
    }

    pub fn get_by_id(&self, id: u64) -> Result<Option<Claim>, ClaimCacheError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, path, version_pin, content_hash, h_claim, modality, source_kind,
                    pred, args_json, compact, evidence_start, evidence_end, token_cost
             FROM claims WHERE id = ?1",
        )?;
        let row = stmt
            .query_row(params![id as i64], |row| Self::row_to_parts(row))
            .optional()?;
        match row {
            Some(parts) => Ok(Some(Self::parts_to_claim(parts)?)),
            None => Ok(None),
        }
    }

    /// Cite by \(H_{claim}\). Ambiguous without `node_id` ⇒ refuse (EC10).
    pub fn cite(&self, h_claim: &str, node_id: Option<u64>) -> Result<Claim, CiteError> {
        let matches = match self.list_by_h_claim(h_claim) {
            Ok(m) => m,
            Err(_) => {
                return Err(CiteError::NotFound {
                    h_claim: h_claim.to_string(),
                })
            }
        };
        if matches.is_empty() {
            return Err(CiteError::NotFound {
                h_claim: h_claim.to_string(),
            });
        }
        if let Some(id) = node_id {
            return matches
                .into_iter()
                .find(|c| c.id == id)
                .ok_or_else(|| CiteError::NotFound {
                    h_claim: format!("{h_claim}#id={id}"),
                });
        }
        if matches.len() == 1 {
            return Ok(matches.into_iter().next().unwrap());
        }
        Err(CiteError::Ambiguous {
            h_claim: h_claim.to_string(),
            match_count: matches.len(),
            candidates: matches.iter().map(|c| c.id).collect(),
        })
    }

    pub fn list_by_h_claim(&self, h_claim: &str) -> Result<Vec<Claim>, ClaimCacheError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, path, version_pin, content_hash, h_claim, modality, source_kind,
                    pred, args_json, compact, evidence_start, evidence_end, token_cost
             FROM claims WHERE h_claim = ?1 ORDER BY id",
        )?;
        let rows = stmt.query_map(params![h_claim], |row| Self::row_to_parts(row))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(Self::parts_to_claim(row?)?);
        }
        Ok(out)
    }

    pub fn list_by_corpus(
        &self,
        path: &str,
        version_pin: &str,
    ) -> Result<Vec<Claim>, ClaimCacheError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, path, version_pin, content_hash, h_claim, modality, source_kind,
                    pred, args_json, compact, evidence_start, evidence_end, token_cost
             FROM claims WHERE path = ?1 AND version_pin = ?2 ORDER BY id",
        )?;
        let rows = stmt.query_map(params![path, version_pin], |row| Self::row_to_parts(row))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(Self::parts_to_claim(row?)?);
        }
        Ok(out)
    }

    fn row_to_parts(row: &rusqlite::Row<'_>) -> rusqlite::Result<ClaimRowParts> {
        Ok((
            row.get::<_, i64>(0)? as u64,
            row.get(1)?,
            row.get(2)?,
            row.get(3)?,
            row.get(4)?,
            row.get(5)?,
            row.get(6)?,
            row.get(7)?,
            row.get(8)?,
            row.get(9)?,
            row.get::<_, i64>(10)? as usize,
            row.get::<_, i64>(11)? as usize,
            row.get::<_, i64>(12)? as usize,
        ))
    }

    fn parts_to_claim(parts: ClaimRowParts) -> Result<Claim, ClaimCacheError> {
        let (
            id,
            path,
            version_pin,
            content_hash,
            h_claim,
            modality,
            source_kind,
            pred,
            args_json,
            compact,
            evidence_start,
            evidence_end,
            token_cost,
        ) = parts;
        let args: Vec<String> = serde_json::from_str(&args_json)?;
        Ok(Claim {
            id,
            modality: parse_modality(&modality)?,
            source_kind: parse_source_kind(&source_kind)?,
            pred,
            args,
            compact,
            version_pin,
            evidence: EvidenceSpan {
                path,
                start_byte: evidence_start,
                end_byte: evidence_end,
                content_hash,
            },
            h_claim,
            token_cost,
        })
    }
}

fn parse_modality(s: &str) -> Result<ClaimModality, ClaimCacheError> {
    match s {
        "MUST" => Ok(ClaimModality::Must),
        "SHOULD" => Ok(ClaimModality::Should),
        "EXAMPLE" => Ok(ClaimModality::Example),
        other => Err(ClaimCacheError::UnknownModality(other.to_string())),
    }
}

fn parse_source_kind(s: &str) -> Result<SourceKind, ClaimCacheError> {
    match s {
        "openapi" => Ok(SourceKind::Openapi),
        "md" => Ok(SourceKind::Md),
        "html" => Ok(SourceKind::Html),
        other => Err(ClaimCacheError::UnknownSourceKind(other.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symbodoc::claim::{
        compute_evidence_content_hash, compute_h_claim, Claim, ClaimModality, EvidenceSpan,
        SourceKind,
    };

    fn claim_with(id: u64, pred: &str, path: &str) -> Claim {
        let body = format!("span for {pred}");
        let ch = compute_evidence_content_hash(&body);
        Claim::new(
            id,
            ClaimModality::Must,
            SourceKind::Openapi,
            pred,
            vec!["id".into()],
            "pin-1",
            EvidenceSpan {
                path: path.into(),
                start_byte: 0,
                end_byte: body.len(),
                content_hash: ch.0,
            },
        )
    }

    #[test]
    fn round_trip_upsert_get() {
        let mut cache = ClaimCache::open_in_memory().unwrap();
        let c = claim_with(1, "POST /orders", "samples/symbodoc/openapi-only.json");
        cache.upsert(&c).unwrap();
        let got = cache.get_by_id(1).unwrap().unwrap();
        assert_eq!(got, c);
        assert!(cache
            .warm_skip(
                "samples/symbodoc/openapi-only.json",
                "pin-1",
                &c.evidence.content_hash
            )
            .unwrap());
    }

    #[test]
    fn ambiguous_h_claim_refuses_without_node_id() {
        let mut cache = ClaimCache::open_in_memory().unwrap();
        // Same structural payload → same H_claim; distinct ids.
        let a = claim_with(10, "POST /dup", "a.json");
        let mut b = claim_with(11, "POST /dup", "b.json");
        // Force identical H_claim (same pred/args/modality/source).
        b.h_claim = a.h_claim.clone();
        assert_eq!(a.h_claim, b.h_claim);
        cache.upsert(&a).unwrap();
        cache.upsert(&b).unwrap();
        let err = cache.cite(&a.h_claim, None).unwrap_err();
        match err {
            CiteError::Ambiguous {
                match_count,
                candidates,
                ..
            } => {
                assert_eq!(match_count, 2);
                assert!(candidates.contains(&10));
                assert!(candidates.contains(&11));
            }
            other => panic!("expected Ambiguous, got {other:?}"),
        }
        let ok = cache.cite(&a.h_claim, Some(11)).unwrap();
        assert_eq!(ok.id, 11);
    }

    #[test]
    fn compute_h_claim_matches_stored() {
        let c = claim_with(5, "GET /health", "x.json");
        let recomputed = compute_h_claim(c.modality, c.source_kind, &c.pred, &c.args);
        assert_eq!(c.h_claim, recomputed.0);
    }

    #[test]
    fn cache_flake_guard_n20() {
        for _ in 0..20 {
            let mut cache = ClaimCache::open_in_memory().unwrap();
            let c = claim_with(1, "POST /orders", "o.json");
            cache.upsert(&c).unwrap();
            let got = cache.get_by_id(1).unwrap().unwrap();
            assert_eq!(got.h_claim, c.h_claim);
        }
    }
}
