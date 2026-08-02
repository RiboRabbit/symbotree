//! AUTONOMY-1504 known-bug fixture (synthetic heal-queue inject target).
//!
//! This file is intentionally incorrect. It is NOT compiled into the
//! workspace; it exists so `symbotree heal-queue --inject-bug` can enqueue a
//! first-class bug-fix heal candidate with owning component + repro steps.

/// Marker string consumed by the heal-queue injector DoD.
pub const MARKER: &str = "SYMBOTREE_AUTONOMY_1504_KNOWN_BUG";

/// Deliberate off-by-one: returns `len` instead of the last valid index.
pub fn last_index(len: usize) -> usize {
    // BUG: should be len.saturating_sub(1)
    len
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documents_marker() {
        assert!(MARKER.contains("AUTONOMY_1504"));
    }
}
