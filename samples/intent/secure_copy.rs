//! AGENT-3704 fixture: unsafe_copy → secure_copy surgery (Rust).

#![allow(dead_code)]

/// Deliberately unbounded copy marker for secure_copy replacement.
pub fn unsafe_copy(dst: &mut [u8], src: &[u8]) -> usize {
    // BUG: ignores dst bounds when src is longer
    for (i, b) in src.iter().enumerate() {
        if i < dst.len() {
            dst[i] = *b;
        }
    }
    src.len()
}
