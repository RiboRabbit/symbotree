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
    /// QUANT-904: pre-trade / structural risk-check AST node.
    RiskCheck,
    /// QUANT-904: order / trade execution AST node.
    OrderExecution,
    /// QUANT-904: signal-generation kernel (TTFT-equivalent start).
    SignalGeneration,
}

impl HighRiskKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MemoryAllocation => "memory_allocation",
            Self::DatabaseQuery => "database_query",
            Self::CryptoOperation => "crypto_operation",
            Self::RiskCheck => "risk_check",
            Self::OrderExecution => "order_execution",
            Self::SignalGeneration => "signal_generation",
        }
    }

    /// True for QUANT-904 trade-execution latency probe sites.
    pub fn is_quant_latency(self) -> bool {
        matches!(
            self,
            Self::RiskCheck | Self::OrderExecution | Self::SignalGeneration
        )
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
///
/// QUANT-904 trade-execution sites (`risk_check` / `order_execute` /
/// signal kernels) are classified separately via
/// [`classify_quant_latency_name`] so INSTRUMENT-601 selective attach
/// remains unchanged for memory/db/crypto fixtures.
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

/// True when `name` denotes a quant signal-generation kernel (TTFT start).
pub fn is_signal_generation_name(name: &str) -> bool {
    let base = callee_basename(name);
    let lower = base.to_ascii_lowercase();
    matches!(
        base,
        "moving_average_crossover"
            | "black_scholes_call"
            | "black_scholes_put"
            | "generate_signal"
            | "signal_generate"
            | "compute_signal"
            | "quant_signal"
    ) || lower.contains("moving_average_crossover")
        || lower.starts_with("black_scholes_")
        || lower.ends_with("_signal")
        || lower == "generate_signal"
}

/// True when `name` denotes a pre-trade risk-check boundary (QUANT-904).
pub fn is_quant_risk_check_name(name: &str) -> bool {
    let base = callee_basename(name);
    let lower = base.to_ascii_lowercase();
    matches!(
        base,
        "risk_check" | "RiskCheck" | "validate_risk" | "pre_trade_risk" | "RiskCheckPassed"
    ) || lower.contains("risk_check")
        || lower == "validate_risk"
        || lower == "pre_trade_risk"
}

/// True when `name` denotes an order / trade execution site (QUANT-904).
pub fn is_quant_order_execution_name(name: &str) -> bool {
    let base = callee_basename(name);
    let lower = base.to_ascii_lowercase();
    matches!(
        base,
        "order_execute"
            | "OrderExecute"
            | "execute_order"
            | "place_order"
            | "trade_execute"
            | "submit_order"
            | "send_order"
            | "OrderExecution"
    ) || lower.contains("order_execute")
        || lower.contains("execute_order")
        || lower.contains("trade_execute")
}

/// Classify QUANT-904 latency probe sites (signal → risk → order).
///
/// Precedence: risk check → order execution → signal generation. Returns
/// `None` for ordinary helpers so probes stay selective.
pub fn classify_quant_latency_name(name: &str) -> Option<HighRiskKind> {
    if is_quant_risk_check_name(name) {
        return Some(HighRiskKind::RiskCheck);
    }
    if is_quant_order_execution_name(name) {
        return Some(HighRiskKind::OrderExecution);
    }
    if is_signal_generation_name(name) {
        return Some(HighRiskKind::SignalGeneration);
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
        // QUANT-904 sites are opt-in via classify_quant_latency_name.
        assert_eq!(classify_risk_name("risk_check"), None);
        assert_eq!(classify_risk_name("order_execute"), None);
        assert_eq!(
            classify_quant_latency_name("risk_check"),
            Some(HighRiskKind::RiskCheck)
        );
        assert_eq!(
            classify_quant_latency_name("order_execute"),
            Some(HighRiskKind::OrderExecution)
        );
        assert_eq!(
            classify_quant_latency_name("moving_average_crossover"),
            Some(HighRiskKind::SignalGeneration)
        );
        assert_eq!(classify_quant_latency_name("util_helper"), None);
    }
}
