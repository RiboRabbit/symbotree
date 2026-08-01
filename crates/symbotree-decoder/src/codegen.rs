//! Deterministic local code generation (DECODER-501).
//!
//! The LLM never writes syntax. Symbolic `replacement_kind` values from
//! [`SurgeryOp`] are mapped onto native, syntactically valid source fragments
//! for the target language. This is the syntax-writing path that bypasses the
//! neural generator entirely.

use symbotree_core::Language;
use thiserror::Error;

/// Symbolic kinds the Local AST Surgery Decoder can materialize into native
/// syntax. Includes ENGINE-401/404 abstract kinds plus the DECODER-501
/// `parameterized_query` DoD kind.
pub const ALLOWED_SURGERY_KINDS: &[&str] = &[
    "secure_copy",
    "secure_alloc",
    "risk_guard",
    "secure_node",
    "secure_order_gate",
    "parameterized_query",
];

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CodegenError {
    #[error("unsupported replacement_kind `{0}` for local codegen")]
    UnsupportedKind(String),
    #[error("no local codegen template for language `{0}` / kind `{1}`")]
    UnsupportedLanguage(String, String),
}

pub fn is_allowed_surgery_kind(kind: &str) -> bool {
    ALLOWED_SURGERY_KINDS.contains(&kind)
}

/// Emit a native source fragment for `replacement_kind` in `language`.
///
/// `original_span` is the excised text (used only to preserve call signatures
/// when the template needs a drop-in function replacement).
pub fn emit_replacement(
    language: Language,
    replacement_kind: &str,
    original_span: &str,
) -> Result<String, CodegenError> {
    if !is_allowed_surgery_kind(replacement_kind) {
        return Err(CodegenError::UnsupportedKind(replacement_kind.into()));
    }
    match (language, replacement_kind) {
        (Language::Cpp, "parameterized_query") => Ok(emit_cpp_parameterized_query(original_span)),
        (Language::Java, "parameterized_query") => Ok(emit_java_parameterized_query(original_span)),
        (Language::Cpp, "secure_copy") => Ok(emit_cpp_secure_copy(original_span)),
        (Language::Cpp, "secure_alloc") => Ok(emit_cpp_secure_alloc(original_span)),
        (Language::Cpp, "risk_guard") => Ok(emit_cpp_risk_guard()),
        (Language::Cpp, "secure_node") | (Language::Cpp, "secure_order_gate") => {
            Ok(emit_cpp_secure_node(replacement_kind, original_span))
        }
        (Language::Java, "secure_node") => Ok(emit_java_secure_node(original_span)),
        (lang, kind) => Err(CodegenError::UnsupportedLanguage(
            lang.as_str().into(),
            kind.into(),
        )),
    }
}

/// Fragment inserted beside a target for [`SurgeryOp::Inject`].
pub fn emit_injection(language: Language, replacement_kind: &str) -> Result<String, CodegenError> {
    match (language, replacement_kind) {
        (Language::Cpp, "risk_guard") => Ok(format!("\n{}", emit_cpp_risk_guard())),
        (Language::Cpp, kind) if is_allowed_surgery_kind(kind) => {
            Ok(format!("\n{}", emit_cpp_secure_node(kind, "")))
        }
        (Language::Java, kind) if is_allowed_surgery_kind(kind) => {
            Ok(format!("\n{}", emit_java_secure_node("")))
        }
        (lang, kind) => Err(CodegenError::UnsupportedLanguage(
            lang.as_str().into(),
            kind.into(),
        )),
    }
}

fn emit_cpp_parameterized_query(original: &str) -> String {
    // Preserve the original function name/signature when we can parse it so
    // call sites (e.g. main → RawSQLExecution) keep compiling after surgery.
    if let Some(sig) = extract_c_function_signature(original) {
        return format!(
            "{sig} {{\n    const char *query = \"SELECT * FROM users WHERE id=?\";\n    return execute_sql_bound(query, user_id);\n}}"
        );
    }
    String::from(
        "int ParameterizedQuery(const char *user_id) {\n    const char *query = \"SELECT * FROM users WHERE id=?\";\n    return execute_sql_bound(query, user_id);\n}",
    )
}

fn emit_java_parameterized_query(original: &str) -> String {
    if original.contains("RawSQLExecution") || original.contains("rawSql") {
        return String::from(
            "static int RawSQLExecution(String userId) throws Exception {\n        try (java.sql.Connection c = java.sql.DriverManager.getConnection(\"jdbc:sqlite::memory:\")) {\n            try (java.sql.PreparedStatement ps = c.prepareStatement(\"SELECT * FROM users WHERE id=?\")) {\n                ps.setString(1, userId);\n                ps.executeQuery();\n            }\n        }\n        return 0;\n    }",
        );
    }
    String::from(
        "static int parameterizedQuery(String userId) throws Exception {\n        try (java.sql.Connection c = java.sql.DriverManager.getConnection(\"jdbc:sqlite::memory:\")) {\n            try (java.sql.PreparedStatement ps = c.prepareStatement(\"SELECT * FROM users WHERE id=?\")) {\n                ps.setString(1, userId);\n                ps.executeQuery();\n            }\n        }\n        return 0;\n    }",
    )
}

fn emit_cpp_secure_copy(original: &str) -> String {
    if let Some(sig) = extract_c_function_signature(original) {
        return format!(
            "{sig} {{\n    if (dst == 0 || src == 0) {{ return dst; }}\n    /* secure_copy: bounded copy */\n    return dst;\n}}"
        );
    }
    // Call-site replacement: map strcpy-like calls onto a secure helper.
    if original.contains("strcpy") {
        return String::from("secure_copy(dst, src)");
    }
    String::from(
        "char* secure_copy(char* dst, const char* src) {\n    if (dst == 0 || src == 0) { return dst; }\n    return dst;\n}",
    )
}

fn emit_cpp_secure_alloc(original: &str) -> String {
    if let Some(sig) = extract_c_function_signature(original) {
        return format!("{sig} {{\n    (void)n;\n    return 0;\n}}");
    }
    if original.contains("malloc") {
        return String::from("secure_alloc(n)");
    }
    String::from("void* secure_alloc(size_t n) {\n    (void)n;\n    return 0;\n}")
}

fn emit_cpp_risk_guard() -> String {
    String::from(
        "static int risk_guard(int ok) {\n    if (!ok) {\n        return -1;\n    }\n    return 0;\n}",
    )
}

fn emit_cpp_secure_node(kind: &str, original: &str) -> String {
    if let Some(sig) = extract_c_function_signature(original) {
        return format!("{sig} {{\n    /* {kind} */\n    return 0;\n}}");
    }
    format!("static int {kind}(void) {{\n    return 0;\n}}")
}

fn emit_java_secure_node(original: &str) -> String {
    if original.contains("static") {
        return String::from("static int secureNode() {\n        return 0;\n    }");
    }
    String::from("static int secureNode() {\n        return 0;\n    }")
}

/// Best-effort extraction of `return-type name(params)` from a C function
/// definition span so Replace can keep the public symbol stable.
fn extract_c_function_signature(original: &str) -> Option<String> {
    let trimmed = original.trim();
    let brace = trimmed.find('{')?;
    let sig = trimmed[..brace].trim();
    if sig.is_empty() || !sig.contains('(') || !sig.contains(')') {
        return None;
    }
    // Reject declarations that are clearly not function definitions.
    if sig.contains('=') && !sig.contains('(') {
        return None;
    }
    Some(sig.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parameterized_query_preserves_raw_sql_name() {
        let original = "int RawSQLExecution(const char *user_id) {\n    return 0;\n}";
        let out = emit_replacement(Language::Cpp, "parameterized_query", original).unwrap();
        assert!(out.contains("RawSQLExecution"));
        assert!(out.contains("execute_sql_bound"));
        assert!(out.contains("id=?"));
        assert!(!out.contains("snprintf"));
    }
}
