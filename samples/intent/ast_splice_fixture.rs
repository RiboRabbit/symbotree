//! AGENT-3706 fixture: novel splice target (not a K_core RawSQL site).
//! Intentionally minimal — used by the Admit@k estimation suite.

#![allow(dead_code)]

pub fn splice_target(x: i32) -> i32 {
    let y = x + 1;
    y
}

pub fn helper_body() -> i32 {
    42
}
