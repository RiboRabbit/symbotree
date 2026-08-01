//! High-risk AST site classification for selective probe targeting.
//!
//! Reuses STREAM-303 memory-allocation heuristics and extends them with
//! database-query and crypto-operation identifiers so INSTRUMENT-601 never
//! falls back to full-binary instrumentation.

use serde::{Deserialize, Serialize};
use symbotree_stream::is_memory_allocation_name;

/// Category of high-risk AST node eligible for a userspace probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HighRiskKind {
    MemoryAllocation,
    DatabaseQuery,
    CryptoOperation,
}

impl HighRiskKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MemoryAllocation => "memory_allocation",
            Self::DatabaseQuery => "database_query",
            Self::CryptoOperation => "crypto_operation",
        }
    }
}

fn callee_basename(name: &str) -> &str {
    let after_colon = name.rsplit("::").next().unwrap_or(name);
    after_colon.rsplit('.').next().unwrap_or(after_colon)
}

/// True when `name` denotes a JIT-language heap / buffer allocation helper
/// (Java `allocateBuffer`, Node `Buffer.alloc`, …) beyond the STREAM-303
/// native allocators already covered by [`is_memory_allocation_name`].
pub fn is_jit_allocation_name(name: &str) -> bool {
    let base = callee_basename(name);
    let lower = base.to_ascii_lowercase();
    matches!(
        base,
        "allocateBuffer"
            | "allocate_buffer"
            | "AllocateBuffer"
            | "alloc"
            | "allocUnsafe"
            | "allocShared"
            | "ByteBuffer_allocate"
    ) || lower == "allocatebuffer"
        || lower.starts_with("allocate_buffer")
        || lower.starts_with("allocatebuffer")
        || name.contains("Buffer.alloc")
        || name.ends_with(".alloc")
        || name.ends_with(".allocUnsafe")
}

/// True when `name` denotes a database / query execution API.
pub fn is_database_query_name(name: &str) -> bool {
    let base = callee_basename(name);
    let lower = base.to_ascii_lowercase();
    matches!(
        base,
        "execute_sql"
            | "ExecuteSQL"
            | "executeSql"
            | "execute_query"
            | "ExecuteQuery"
            | "executeQuery"
            | "mysql_query"
            | "PQexec"
            | "PQexecParams"
            | "sqlite3_exec"
            | "sqlite3_prepare_v2"
            | "RawSQLExecution"
            | "run_query"
            | "RunQuery"
    ) || lower.contains("execute_sql")
        || lower.contains("executesql")
        || lower.ends_with("_query")
        || (lower.ends_with("query") && lower.contains("execute"))
        || lower.starts_with("sql_")
        || lower.contains("prepare_statement")
}

/// True when `name` denotes a cryptographic primitive / TLS / digest API.
pub fn is_crypto_operation_name(name: &str) -> bool {
    let base = callee_basename(name);
    let lower = base.to_ascii_lowercase();
    matches!(
        base,
        "AES_encrypt"
            | "AES_decrypt"
            | "EVP_EncryptUpdate"
            | "EVP_DecryptUpdate"
            | "SHA256_Update"
            | "SHA256"
            | "HMAC"
            | "RSA_public_encrypt"
            | "RSA_private_decrypt"
            | "crypto_sign"
            | "crypto_verify"
            | "encrypt_buffer"
            | "decrypt_buffer"
            | "sign_payload"
            | "verify_payload"
            | "CryptoSeal"
            | "crypto_seal"
    ) || lower.starts_with("aes_")
        || lower.starts_with("sha")
        || lower.starts_with("hmac")
        || lower.contains("encrypt")
        || lower.contains("decrypt")
        || lower.contains("crypto_")
}

/// Classify a callable / declaration name into at most one high-risk kind.
///
/// Precedence: memory allocation (STREAM-303 + JIT helpers) → database →
/// crypto. A name that matches none of the heuristics returns `None`, so
/// ordinary helpers never receive probes.
pub fn classify_risk_name(name: &str) -> Option<HighRiskKind> {
    if is_memory_allocation_name(name) || is_jit_allocation_name(name) {
        return Some(HighRiskKind::MemoryAllocation);
    }
    if is_database_query_name(name) {
        return Some(HighRiskKind::DatabaseQuery);
    }
    if is_crypto_operation_name(name) {
        return Some(HighRiskKind::CryptoOperation);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_memory_db_crypto_and_ignores_helpers() {
        assert_eq!(
            classify_risk_name("malloc"),
            Some(HighRiskKind::MemoryAllocation)
        );
        assert_eq!(
            classify_risk_name("AllocateSharedMemory"),
            Some(HighRiskKind::MemoryAllocation)
        );
        assert_eq!(
            classify_risk_name("execute_sql"),
            Some(HighRiskKind::DatabaseQuery)
        );
        assert_eq!(
            classify_risk_name("encrypt_buffer"),
            Some(HighRiskKind::CryptoOperation)
        );
        assert_eq!(
            classify_risk_name("allocateBuffer"),
            Some(HighRiskKind::MemoryAllocation)
        );
        assert_eq!(
            classify_risk_name("executeSql"),
            Some(HighRiskKind::DatabaseQuery)
        );
        assert_eq!(
            classify_risk_name("Buffer.alloc"),
            Some(HighRiskKind::MemoryAllocation)
        );
        assert_eq!(classify_risk_name("util_helper"), None);
        assert_eq!(classify_risk_name("main"), None);
    }
}
