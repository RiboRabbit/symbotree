//! Mockable VRAM budget accounting for ENGINE-401.
//!
//! The neural engine evaluates compact symbolic attention passes only. Even
//! so, KV-cache pages must stay inside a hard 24 GiB ceiling (soft target
//! 16 GiB). Real GPU probes are optional; CI uses this pure accounting
//! surface so continuous autonomous loops remain deterministic offline.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Hard VRAM ceiling from ENGINE-401 DoD (24 GiB).
pub const VRAM_HARD_CEILING_BYTES: u64 = 24 * 1024 * 1024 * 1024;
/// Soft working target (16 GiB) — prefer eviction before crossing this.
pub const VRAM_SOFT_TARGET_BYTES: u64 = 16 * 1024 * 1024 * 1024;

/// Error raised when a reservation would breach the hard ceiling.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[error("VRAM budget exceeded: need {requested} B, used {used}/{ceiling} B (peak {peak})")]
pub struct VramOom {
    pub requested: u64,
    pub used: u64,
    pub peak: u64,
    pub ceiling: u64,
}

/// Snapshot of VRAM accounting (serializable for CLI / orchestrator reports).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VramSnapshot {
    pub used_bytes: u64,
    pub peak_bytes: u64,
    pub ceiling_bytes: u64,
    pub soft_target_bytes: u64,
    pub allocations: u64,
    pub releases: u64,
}

/// Pure VRAM ledger. Hardware-agnostic so CI can assert the 24 GiB invariant
/// without a physical GPU.
#[derive(Debug, Clone)]
pub struct VramBudget {
    used: u64,
    peak: u64,
    ceiling: u64,
    soft_target: u64,
    allocations: u64,
    releases: u64,
}

impl Default for VramBudget {
    fn default() -> Self {
        Self::with_ceiling(VRAM_HARD_CEILING_BYTES)
    }
}

impl VramBudget {
    pub fn with_ceiling(ceiling: u64) -> Self {
        Self {
            used: 0,
            peak: 0,
            ceiling,
            soft_target: VRAM_SOFT_TARGET_BYTES.min(ceiling),
            allocations: 0,
            releases: 0,
        }
    }

    /// Reserve `bytes`. Fails with [`VramOom`] if the hard ceiling would be crossed.
    pub fn reserve(&mut self, bytes: u64) -> Result<(), VramOom> {
        let next = self.used.saturating_add(bytes);
        if next > self.ceiling {
            return Err(VramOom {
                requested: bytes,
                used: self.used,
                peak: self.peak,
                ceiling: self.ceiling,
            });
        }
        self.used = next;
        self.peak = self.peak.max(self.used);
        self.allocations = self.allocations.saturating_add(1);
        Ok(())
    }

    /// Release previously reserved bytes (floors at zero).
    pub fn release(&mut self, bytes: u64) {
        self.used = self.used.saturating_sub(bytes);
        self.releases = self.releases.saturating_add(1);
    }

    pub fn used_bytes(&self) -> u64 {
        self.used
    }

    pub fn peak_bytes(&self) -> u64 {
        self.peak
    }

    pub fn ceiling_bytes(&self) -> u64 {
        self.ceiling
    }

    pub fn soft_target_bytes(&self) -> u64 {
        self.soft_target
    }

    pub fn over_soft_target(&self) -> bool {
        self.used > self.soft_target
    }

    pub fn within_hard_ceiling(&self) -> bool {
        self.used <= self.ceiling && self.peak <= self.ceiling
    }

    pub fn snapshot(&self) -> VramSnapshot {
        VramSnapshot {
            used_bytes: self.used,
            peak_bytes: self.peak,
            ceiling_bytes: self.ceiling,
            soft_target_bytes: self.soft_target,
            allocations: self.allocations,
            releases: self.releases,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserve_and_release_track_peak() {
        let mut budget = VramBudget::with_ceiling(100);
        budget.reserve(40).unwrap();
        budget.reserve(50).unwrap();
        assert_eq!(budget.used_bytes(), 90);
        assert_eq!(budget.peak_bytes(), 90);
        budget.release(30);
        assert_eq!(budget.used_bytes(), 60);
        assert_eq!(budget.peak_bytes(), 90);
    }

    #[test]
    fn hard_ceiling_rejects_oom() {
        let mut budget = VramBudget::with_ceiling(64);
        budget.reserve(64).unwrap();
        let err = budget.reserve(1).unwrap_err();
        assert_eq!(err.ceiling, 64);
        assert!(!budget.over_soft_target() || budget.ceiling < VRAM_SOFT_TARGET_BYTES);
    }
}
