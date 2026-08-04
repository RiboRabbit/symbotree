//! CIOPS-2701: capacity governor for local-on-instance CI runs.
//!
//! Computes `max_concurrent` from host memory/CPU signals and admits a new
//! run only when `active < max_concurrent` (strictly below capacity). Env
//! knobs never travel in tool args.

use crate::platform::PlatformError;
use serde::Serialize;
use serde_json::{json, Value};
use std::fs;

/// Default MiB reserved per concurrent local CI run.
pub const DEFAULT_MEM_PER_RUN_MIB: u64 = 2048;
/// Default CPUs reserved for the daemon / OS (not available to local CI).
pub const DEFAULT_RESERVED_CPUS: u64 = 1;
/// Default CPUs consumed by one local CI run.
pub const DEFAULT_CPU_PER_RUN: f64 = 1.0;
/// Default headroom subtracted from raw capacity so we stay strictly below.
pub const DEFAULT_HEADROOM: u64 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct HostResources {
    pub mem_available_mib: u64,
    pub online_cpus: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct CapacityConfig {
    pub mem_per_run_mib: u64,
    pub cpu_per_run: f64,
    pub reserved_cpus: u64,
    pub headroom: u64,
    pub hard_ceiling: Option<u64>,
}

impl Default for CapacityConfig {
    fn default() -> Self {
        Self {
            mem_per_run_mib: DEFAULT_MEM_PER_RUN_MIB,
            cpu_per_run: DEFAULT_CPU_PER_RUN,
            reserved_cpus: DEFAULT_RESERVED_CPUS,
            headroom: DEFAULT_HEADROOM,
            hard_ceiling: None,
        }
    }
}

impl CapacityConfig {
    /// Resolve from env; missing vars keep defaults.
    pub fn from_env() -> Self {
        let mut cfg = Self::default();
        if let Ok(v) = std::env::var("SYMBOTREE_LOCAL_CI_MEM_PER_RUN_MIB") {
            if let Ok(n) = v.trim().parse::<u64>() {
                if n > 0 {
                    cfg.mem_per_run_mib = n;
                }
            }
        }
        if let Ok(v) = std::env::var("SYMBOTREE_LOCAL_CI_CPU_PER_RUN") {
            if let Ok(n) = v.trim().parse::<f64>() {
                if n > 0.0 {
                    cfg.cpu_per_run = n;
                }
            }
        }
        if let Ok(v) = std::env::var("SYMBOTREE_LOCAL_CI_RESERVED_CPUS") {
            if let Ok(n) = v.trim().parse::<u64>() {
                cfg.reserved_cpus = n;
            }
        }
        if let Ok(v) = std::env::var("SYMBOTREE_LOCAL_CI_HEADROOM") {
            if let Ok(n) = v.trim().parse::<u64>() {
                cfg.headroom = n;
            }
        }
        if let Ok(v) = std::env::var("SYMBOTREE_LOCAL_CI_MAX_CONCURRENT") {
            if let Ok(n) = v.trim().parse::<u64>() {
                cfg.hard_ceiling = Some(n);
            }
        }
        cfg
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CapacitySnapshot {
    pub mem_available_mib: u64,
    pub online_cpus: u64,
    pub mem_slots: u64,
    pub cpu_slots: u64,
    pub raw_capacity: u64,
    pub headroom: u64,
    pub max_concurrent: u64,
    pub active: u64,
    pub admitted: bool,
}

impl CapacitySnapshot {
    pub fn to_json(&self) -> Value {
        json!(self)
    }
}

/// Pure capacity math — injectable for pinning tests.
pub fn compute_capacity(host: HostResources, cfg: CapacityConfig, active: u64) -> CapacitySnapshot {
    let mem_per = cfg.mem_per_run_mib.max(1);
    let mem_slots = host.mem_available_mib / mem_per;

    let usable_cpus = host.online_cpus.saturating_sub(cfg.reserved_cpus);
    let cpu_per = if cfg.cpu_per_run > 0.0 {
        cfg.cpu_per_run
    } else {
        1.0
    };
    let cpu_slots = ((usable_cpus as f64) / cpu_per).floor().max(0.0) as u64;

    let raw_capacity = mem_slots.min(cpu_slots);
    let mut max_concurrent = raw_capacity.saturating_sub(cfg.headroom);
    if let Some(ceiling) = cfg.hard_ceiling {
        max_concurrent = max_concurrent.min(ceiling);
    }
    let admitted = active < max_concurrent;

    CapacitySnapshot {
        mem_available_mib: host.mem_available_mib,
        online_cpus: host.online_cpus,
        mem_slots,
        cpu_slots,
        raw_capacity,
        headroom: cfg.headroom,
        max_concurrent,
        active,
        admitted,
    }
}

/// Admit a new run only when strictly below capacity.
pub fn admit(
    host: HostResources,
    cfg: CapacityConfig,
    active: u64,
) -> Result<CapacitySnapshot, PlatformError> {
    let snap = compute_capacity(host, cfg, active);
    if snap.admitted {
        Ok(snap)
    } else {
        Err(PlatformError::Message(format!(
            "capacity_exceeded: active={} max_concurrent={} raw_capacity={} headroom={} (snapshot={})",
            snap.active,
            snap.max_concurrent,
            snap.raw_capacity,
            snap.headroom,
            snap.to_json()
        )))
    }
}

/// Read Linux `/proc/meminfo` MemAvailable (fallback: MemFree). Non-Linux: best-effort.
pub fn read_mem_available_mib() -> Result<u64, PlatformError> {
    let path = "/proc/meminfo";
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => {
            // Non-Linux / missing proc: conservative fallback so tests & Windows
            // hosts still produce a snapshot (capacity may be zero-ish).
            return Ok(estimate_fallback_mem_mib());
        }
    };
    parse_meminfo_available_mib(&text)
}

fn estimate_fallback_mem_mib() -> u64 {
    // Prefer env override for hermetic tests on non-Linux.
    if let Ok(v) = std::env::var("SYMBOTREE_LOCAL_CI_FAKE_MEM_MIB") {
        if let Ok(n) = v.trim().parse::<u64>() {
            return n;
        }
    }
    4096
}

pub fn parse_meminfo_available_mib(meminfo: &str) -> Result<u64, PlatformError> {
    let mut available: Option<u64> = None;
    let mut free: Option<u64> = None;
    for line in meminfo.lines() {
        let mut parts = line.split_whitespace();
        let key = parts.next().unwrap_or("");
        let val = parts.next().and_then(|v| v.parse::<u64>().ok());
        match key {
            "MemAvailable:" => available = val,
            "MemFree:" => free = val,
            _ => {}
        }
    }
    let kib = available
        .or(free)
        .ok_or_else(|| PlatformError::Message("meminfo missing MemAvailable/MemFree".into()))?;
    Ok(kib / 1024)
}

pub fn read_online_cpus() -> u64 {
    if let Ok(v) = std::env::var("SYMBOTREE_LOCAL_CI_FAKE_CPUS") {
        if let Ok(n) = v.trim().parse::<u64>() {
            if n > 0 {
                return n;
            }
        }
    }
    std::thread::available_parallelism()
        .map(|n| n.get() as u64)
        .unwrap_or(1)
}

pub fn probe_host() -> Result<HostResources, PlatformError> {
    Ok(HostResources {
        mem_available_mib: read_mem_available_mib()?,
        online_cpus: read_online_cpus(),
    })
}

/// Snapshot capacity for the live host + active run count.
pub fn snapshot_live(active: u64) -> Result<CapacitySnapshot, PlatformError> {
    let host = probe_host()?;
    let cfg = CapacityConfig::from_env();
    Ok(compute_capacity(host, cfg, active))
}

/// Admit against the live host.
pub fn admit_live(active: u64) -> Result<CapacitySnapshot, PlatformError> {
    let host = probe_host()?;
    let cfg = CapacityConfig::from_env();
    admit(host, cfg, active)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_mem_and_cpu_yield_expected_max() {
        // 16 GiB avail / 2 GiB = 8 mem slots; 8 CPUs - 1 reserved / 1.0 = 7 cpu slots
        // raw=7, headroom=1 → max=6
        let host = HostResources {
            mem_available_mib: 16 * 1024,
            online_cpus: 8,
        };
        let cfg = CapacityConfig::default();
        let snap = compute_capacity(host, cfg, 0);
        assert_eq!(snap.mem_slots, 8);
        assert_eq!(snap.cpu_slots, 7);
        assert_eq!(snap.raw_capacity, 7);
        assert_eq!(snap.max_concurrent, 6);
        assert!(snap.admitted);
    }

    #[test]
    fn admit_refuses_when_active_equals_max() {
        let host = HostResources {
            mem_available_mib: 16 * 1024,
            online_cpus: 8,
        };
        let cfg = CapacityConfig::default();
        let at_cap = compute_capacity(host, cfg, 6);
        assert_eq!(at_cap.max_concurrent, 6);
        assert!(!at_cap.admitted);
        let err = admit(host, cfg, 6).expect_err("must refuse at capacity");
        let msg = format!("{err}");
        assert!(msg.contains("capacity_exceeded"), "{msg}");
        assert!(msg.contains("max_concurrent"), "{msg}");
    }

    #[test]
    fn admit_allows_when_strictly_below() {
        let host = HostResources {
            mem_available_mib: 16 * 1024,
            online_cpus: 8,
        };
        let cfg = CapacityConfig::default();
        let ok = admit(host, cfg, 5).expect("active 5 < max 6");
        assert!(ok.admitted);
        assert_eq!(ok.active, 5);
        assert_eq!(ok.max_concurrent, 6);
    }

    #[test]
    fn headroom_keeps_max_strictly_below_raw() {
        let host = HostResources {
            mem_available_mib: 10 * 1024,
            online_cpus: 4,
        };
        // mem_slots=5, cpu_slots=3, raw=3, headroom=1 → max=2
        let snap = compute_capacity(host, CapacityConfig::default(), 0);
        assert_eq!(snap.raw_capacity, 3);
        assert_eq!(snap.max_concurrent, 2);
        assert!(snap.max_concurrent < snap.raw_capacity);
    }

    #[test]
    fn hard_ceiling_further_clamps() {
        let host = HostResources {
            mem_available_mib: 64 * 1024,
            online_cpus: 32,
        };
        let cfg = CapacityConfig {
            hard_ceiling: Some(2),
            ..Default::default()
        };
        let snap = compute_capacity(host, cfg, 0);
        assert_eq!(snap.max_concurrent, 2);
    }

    #[test]
    fn zero_raw_capacity_yields_zero_max() {
        let host = HostResources {
            mem_available_mib: 512,
            online_cpus: 1,
        };
        // mem_slots=0, cpu_slots=0 → raw=0, max=0
        let snap = compute_capacity(host, CapacityConfig::default(), 0);
        assert_eq!(snap.max_concurrent, 0);
        assert!(!snap.admitted);
    }

    #[test]
    fn parse_meminfo_prefers_available() {
        let sample = "\
MemTotal:       16384000 kB
MemFree:         1000000 kB
MemAvailable:    8192000 kB
";
        assert_eq!(parse_meminfo_available_mib(sample).unwrap(), 8000);
    }
}
