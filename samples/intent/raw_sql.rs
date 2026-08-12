//! AGENT-3704 fixture: RawSQLExecution → parameterized_query surgery (Rust).
//! Intentionally vulnerable string formatting — not compiled into the workspace.

#![allow(non_snake_case, dead_code)]

fn execute_sql(q: &str) -> i32 {
    let _ = q;
    0
}

fn execute_sql_bound(q: &str, param: &str) -> i32 {
    let _ = (q, param);
    0
}

/// Vulnerable formatting site targeted by structural SurgeryIntent.
pub fn RawSQLExecution(user_id: &str) -> i32 {
    let query = format!("SELECT * FROM users WHERE id={}", user_id);
    execute_sql(&query)
}
