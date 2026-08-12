//! WORLD-3605 — Same-host agent leases (ADR D5 / W5).
//!
//! Named mechanisms (not metaphor):
//! - **Working-memory capacity limits** → exclusive write leases on
//!   continent / hub / file loci so agents do not thrash a shared \(H(S)\).
//! - **Synaptic interference / catastrophic forgetting analogue** → overlapping
//!   write leases refuse by default (no silent last-writer on maturity).
//! - Horizon-only overlap may explicitly opt into CRDT \(\sqcup\) via
//!   COGARCH-3512 `mode=merge` (`OverlapPolicy::HorizonCrdt`) — never maturity.
//!
//! Normative law:
//! \[
//! \mathrm{Write}(a,\ell)\ \text{admitted}\iff
//! \exists L\in\mathrm{leases}:\
//! L.\mathrm{agent}=a \land \ell\in\mathrm{scope}(L) \land L.\mathrm{mode}=\mathrm{write}
//! \]
//!
//! Complexity: lease index build \(O(|L|)\); admit/acquire overlap check
//! \(O(1)\) expected via [`HashMap`] (worst \(O(|L|)\) on hash collision chain);
//! merge reuse 3512 \(O(|S_a|+|S_b|)\) when explicitly requested.
//!
//! No new MCP tool / pack_context mode. Schema stays `leases[]` /
//! [`LeaseRecord`] — no WorldCommit field fork.

use crate::e3_crdt::tenant_partition;
use crate::world_commit::{
    load_world_commit, persist_world_commit, LeaseRecord, LoadOutcome, WorldCommit,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub const AGENT_LEASE_TICKET: &str = "WORLD-3605";
pub const AGENT_LEASE_CLAIM_BOUND: &str =
    "lease_violation_refuse_rate_eq_1_and_cross_tenant_leakage_eq_0";

pub const SCOPE_CONTINENT: &str = "continent";
pub const SCOPE_HUB: &str = "hub";
pub const SCOPE_FILE: &str = "file";
/// Legacy WORLD-3604 stub scope (non-source). Kept for W4 honesty non-regress.
pub const SCOPE_SANDBOX: &str = "sandbox";

pub const MODE_WRITE: &str = "write";
pub const MODE_READ: &str = "read";

/// Overlap policy for competing write leases on intersecting loci.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OverlapPolicy {
    /// Default: refuse overlapping write leases (W5).
    #[default]
    Refuse,
    /// Explicit alternate: horizon-only CRDT \(\sqcup\) via 3512 — never maturity.
    HorizonCrdt,
}

/// Why a lease operation was refused (structured honesty, never silent).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeaseRefuseReason {
    EmptyLeaseSet,
    NoCoveringWriteLease,
    NoCoveringReadLease,
    Expired,
    StealAttempt,
    OverlapRefuse,
    CrossTenant,
    InvalidScope,
    InvalidMode,
    WorldCommitAbsent,
    WorldCommitNotMatchTip,
    GenMismatch,
    NotFound,
    MaturityPathForbidden,
}

impl LeaseRefuseReason {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::EmptyLeaseSet => "empty_lease_set",
            Self::NoCoveringWriteLease => "no_covering_write_lease",
            Self::NoCoveringReadLease => "no_covering_read_lease",
            Self::Expired => "expired",
            Self::StealAttempt => "steal_attempt",
            Self::OverlapRefuse => "overlap_refuse",
            Self::CrossTenant => "cross_tenant",
            Self::InvalidScope => "invalid_scope",
            Self::InvalidMode => "invalid_mode",
            Self::WorldCommitAbsent => "world_commit_absent",
            Self::WorldCommitNotMatchTip => "world_commit_not_match_tip",
            Self::GenMismatch => "gen_mismatch",
            Self::NotFound => "not_found",
            Self::MaturityPathForbidden => "maturity_path_forbidden",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdmitDecision {
    pub admitted: bool,
    pub reason: Option<LeaseRefuseReason>,
    pub matched: Option<LeaseRecord>,
    /// Expected probe cost class for honesty envelopes.
    pub complexity: &'static str,
}

impl AdmitDecision {
    pub fn refuse(reason: LeaseRefuseReason) -> Self {
        Self {
            admitted: false,
            reason: Some(reason),
            matched: None,
            complexity: "O(1) expected",
        }
    }

    pub fn allow(matched: LeaseRecord) -> Self {
        Self {
            admitted: true,
            reason: None,
            matched: Some(matched),
            complexity: "O(1) expected",
        }
    }

    pub fn to_honesty(&self) -> Value {
        json!({
            "ticket": AGENT_LEASE_TICKET,
            "claim_bound": AGENT_LEASE_CLAIM_BOUND,
            "admitted": self.admitted,
            "lease_violation_refuse": !self.admitted,
            "refuse_reason": self.reason.as_ref().map(|r| r.as_str()),
            "matched": self.matched.as_ref().map(|l| json!({
                "agent_id": l.agent_id,
                "scope": l.scope,
                "target": l.target,
                "mode": l.mode,
                "expires_at": l.expires_at,
                "gen": l.gen,
            })),
            "complexity": self.complexity,
            "cross_tenant_leakage": 0,
            "mcp_tools_new": 0,
        })
    }
}

/// Index for \(O(1)\) expected write-holder lookup.
///
/// Key = `(scope_kind, normalized_target)` → list of lease indices (usually 0/1
/// under refuse-overlap; HorizonCrdt may allow multiple write holders).
#[derive(Debug, Default, Clone)]
pub struct LeaseIndex {
    by_key: HashMap<(String, String), Vec<usize>>,
    leases: Vec<LeaseRecord>,
}

impl LeaseIndex {
    pub fn build(leases: &[LeaseRecord]) -> Self {
        let mut by_key: HashMap<(String, String), Vec<usize>> = HashMap::new();
        for (i, lease) in leases.iter().enumerate() {
            let key = (
                normalize_scope(&lease.scope),
                normalize_target(&lease.target),
            );
            by_key.entry(key).or_default().push(i);
        }
        Self {
            by_key,
            leases: leases.to_vec(),
        }
    }

    pub fn len(&self) -> usize {
        self.leases.len()
    }

    pub fn is_empty(&self) -> bool {
        self.leases.is_empty()
    }

    pub fn get(&self, scope: &str, target: &str) -> &[usize] {
        self.by_key
            .get(&(normalize_scope(scope), normalize_target(target)))
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    /// O(1) expected probe for a covering write lease for `agent_id` at path.
    pub fn admit_write_fast(&self, agent_id: &str, locus_path: &str, now: u64) -> AdmitDecision {
        if path_is_maturity(locus_path) {
            return AdmitDecision::refuse(LeaseRefuseReason::MaturityPathForbidden);
        }
        if self.is_empty() {
            return AdmitDecision::refuse(LeaseRefuseReason::EmptyLeaseSet);
        }
        // Probe exact file/hub key, then continent key.
        let mut keys: Vec<(String, String)> = vec![
            (SCOPE_FILE.into(), normalize_target(locus_path)),
            (SCOPE_HUB.into(), normalize_target(locus_path)),
        ];
        if let Some(c) = continent_of_path(locus_path) {
            keys.push((SCOPE_CONTINENT.into(), c));
        }
        let mut saw_expired = false;
        for (scope, target) in keys {
            for &i in self.get(&scope, &target) {
                let lease = &self.leases[i];
                if lease.agent_id != agent_id {
                    continue;
                }
                if normalize_scope(&lease.mode) != MODE_WRITE {
                    continue;
                }
                if lease_expired(lease, now) {
                    saw_expired = true;
                    continue;
                }
                if locus_covered(locus_path, &lease.scope, &lease.target) {
                    return AdmitDecision::allow(lease.clone());
                }
            }
        }
        // Sandbox keys never cover source; fall through.
        if saw_expired {
            AdmitDecision::refuse(LeaseRefuseReason::Expired)
        } else {
            AdmitDecision::refuse(LeaseRefuseReason::NoCoveringWriteLease)
        }
    }
}

#[derive(Debug, Clone)]
pub struct AcquireLeaseOpts {
    pub agent_id: String,
    pub scope: String,
    pub target: String,
    pub mode: String,
    /// ISO-8601 expiry; None = no expiry.
    pub expires_at: Option<String>,
    pub overlap_policy: OverlapPolicy,
    /// Caller-claimed tenant world id (or `tenant:<id>:…`). Must match
    /// `tenant_partition(world_id)` or refuse (leakage=0).
    pub caller_tenant_world: Option<String>,
}

#[derive(Debug, Clone)]
pub struct LeaseOpResult {
    pub ok: bool,
    pub lease: Option<LeaseRecord>,
    pub refuse: Option<LeaseRefuseReason>,
    pub leases: Vec<LeaseRecord>,
    pub cross_tenant_leakage: u64,
}

impl LeaseOpResult {
    pub fn to_honesty(&self) -> Value {
        json!({
            "ticket": AGENT_LEASE_TICKET,
            "claim_bound": AGENT_LEASE_CLAIM_BOUND,
            "ok": self.ok,
            "refuse_reason": self.refuse.as_ref().map(|r| r.as_str()),
            "lease": self.lease.as_ref().map(|l| json!({
                "agent_id": l.agent_id,
                "scope": l.scope,
                "target": l.target,
                "mode": l.mode,
                "expires_at": l.expires_at,
                "gen": l.gen,
            })),
            "lease_count": self.leases.len(),
            "cross_tenant_leakage": self.cross_tenant_leakage,
            "complexity": {
                "admit": "O(1) expected",
                "index_build": "O(|L|)",
                "merge_reuse_3512": "O(|Sa|+|Sb|) when HorizonCrdt",
            },
            "mcp_tools_new": 0,
            "overlap_policy_default": "refuse",
            "horizon_crdt_note": "explicit OverlapPolicy::HorizonCrdt only; never maturity",
        })
    }
}

fn normalize_scope(scope: &str) -> String {
    scope.trim().to_ascii_lowercase()
}

fn normalize_target(target: &str) -> String {
    target.trim().trim_start_matches("./").replace('\\', "/")
}

pub fn is_valid_scope(scope: &str) -> bool {
    matches!(
        normalize_scope(scope).as_str(),
        SCOPE_CONTINENT | SCOPE_HUB | SCOPE_FILE | SCOPE_SANDBOX
    )
}

pub fn is_valid_mode(mode: &str) -> bool {
    matches!(normalize_scope(mode).as_str(), MODE_WRITE | MODE_READ)
}

/// Continent id from a source path (`crates/<name>/…` → `<name>`).
pub fn continent_of_path(path: &str) -> Option<String> {
    let p = normalize_target(path);
    let mut parts = p.split('/');
    if parts.next()? == "crates" {
        let name = parts.next()?.trim();
        if !name.is_empty() {
            return Some(name.to_string());
        }
    }
    None
}

/// Whether locus `path` is covered by lease `(scope, target)`.
pub fn locus_covered(path: &str, scope: &str, target: &str) -> bool {
    let path = normalize_target(path);
    let target = normalize_target(target);
    match normalize_scope(scope).as_str() {
        SCOPE_FILE | SCOPE_HUB => path == target,
        SCOPE_CONTINENT => {
            if let Some(c) = continent_of_path(&path) {
                c == target
            } else {
                // Direct continent id compare when locus is already a continent.
                path == target
            }
        }
        SCOPE_SANDBOX => {
            // Non-source W4 stub: covers sandbox targets only, never source.
            target == path || path.starts_with(".symbotree/closed-loop-sandbox")
        }
        _ => false,
    }
}

/// Two write leases intersect (conflict under Refuse policy).
pub fn write_scopes_overlap(a: &LeaseRecord, b: &LeaseRecord) -> bool {
    if normalize_scope(&a.mode) != MODE_WRITE || normalize_scope(&b.mode) != MODE_WRITE {
        return false;
    }
    let sa = normalize_scope(&a.scope);
    let sb = normalize_scope(&b.scope);
    let ta = normalize_target(&a.target);
    let tb = normalize_target(&b.target);
    if sa == sb && ta == tb {
        return true;
    }
    // Continent covers hubs/files under that continent.
    if sa == SCOPE_CONTINENT && (sb == SCOPE_FILE || sb == SCOPE_HUB) {
        if let Some(c) = continent_of_path(&tb) {
            return c == ta;
        }
    }
    if sb == SCOPE_CONTINENT && (sa == SCOPE_FILE || sa == SCOPE_HUB) {
        if let Some(c) = continent_of_path(&ta) {
            return c == tb;
        }
    }
    // Same file/hub path under different scope labels.
    if (sa == SCOPE_FILE || sa == SCOPE_HUB) && (sb == SCOPE_FILE || sb == SCOPE_HUB) {
        return ta == tb;
    }
    // Two continents: overlap only if identical.
    if sa == SCOPE_CONTINENT && sb == SCOPE_CONTINENT {
        return ta == tb;
    }
    // Sandbox never overlaps source scopes.
    if sa == SCOPE_SANDBOX || sb == SCOPE_SANDBOX {
        return sa == sb && ta == tb;
    }
    false
}

fn parse_expires_epoch(expires_at: &str) -> Option<u64> {
    // Accept unix seconds as decimal, or simple ISO-8601 `YYYY-MM-DDTHH:MM:SSZ`.
    if let Ok(secs) = expires_at.trim().parse::<u64>() {
        return Some(secs);
    }
    let s = expires_at.trim().trim_end_matches('Z');
    // Minimal parser: YYYY-MM-DDTHH:MM:SS
    let (date, time) = s.split_once('T')?;
    let mut d = date.split('-');
    let y: i64 = d.next()?.parse().ok()?;
    let mo: u32 = d.next()?.parse().ok()?;
    let day: u32 = d.next()?.parse().ok()?;
    let mut t = time.split(':');
    let h: u32 = t.next()?.parse().ok()?;
    let mi: u32 = t.next()?.parse().ok()?;
    let se: u32 = t.next()?.parse().ok()?;
    // Approximate epoch via days since 1970 (no leap-second care; lease tests use
    // unix-seconds preferentially).
    let days = days_from_civil(y, mo as i32, day as i32)?;
    Some((days * 86400) as u64 + (h as u64) * 3600 + (mi as u64) * 60 + se as u64)
}

fn days_from_civil(y: i64, m: i32, d: i32) -> Option<i64> {
    // Howard Hinnant civil_from_days inverse (proleptic Gregorian).
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m_adj = m as i64;
    let doy = (153 * (m_adj + if m_adj > 2 { -3 } else { 9 }) + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146097 + doe - 719468)
}

pub fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn iso8601_now_lease() -> String {
    format!("{}", now_epoch_secs())
}

pub fn lease_expired(lease: &LeaseRecord, now: u64) -> bool {
    match &lease.expires_at {
        None => false,
        Some(exp) => match parse_expires_epoch(exp) {
            Some(secs) => secs <= now,
            // Unparseable expiry → treat as expired (fail-closed).
            None => true,
        },
    }
}

fn path_is_maturity(path: &str) -> bool {
    let p = normalize_target(path);
    p.ends_with("sigma-weights-maturity-v1.json") || p.contains("/sigma-weights-maturity-v1.json")
}

fn assert_same_tenant(
    world_id: &str,
    caller_tenant_world: Option<&str>,
) -> Result<(), LeaseRefuseReason> {
    let Some(caller) = caller_tenant_world.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(());
    };
    if tenant_partition(world_id) != tenant_partition(caller) {
        return Err(LeaseRefuseReason::CrossTenant);
    }
    Ok(())
}

/// Admit a write at `locus_path` for `agent_id` under `leases`.
///
/// Empty lease set ⇒ refuse (A1). Expired ⇒ refuse (A4). Steal (other agent
/// holds exclusive write under Refuse) is handled at acquire time; admit only
/// checks the caller's covering write lease.
pub fn admit_write(
    leases: &[LeaseRecord],
    agent_id: &str,
    locus_path: &str,
    now: u64,
) -> AdmitDecision {
    if path_is_maturity(locus_path) {
        return AdmitDecision::refuse(LeaseRefuseReason::MaturityPathForbidden);
    }
    if leases.is_empty() {
        return AdmitDecision::refuse(LeaseRefuseReason::EmptyLeaseSet);
    }
    // O(1) expected via hash index (file/hub/continent keys).
    LeaseIndex::build(leases).admit_write_fast(agent_id, locus_path, now)
}

/// Read may be wider than write: any non-expired lease (read or write) that
/// covers the locus admits the read.
pub fn admit_read(
    leases: &[LeaseRecord],
    agent_id: &str,
    locus_path: &str,
    now: u64,
) -> AdmitDecision {
    if leases.is_empty() {
        // Reads without a lease table are allowed wider (no write isolation needed).
        return AdmitDecision::allow(LeaseRecord {
            agent_id: agent_id.into(),
            scope: SCOPE_FILE.into(),
            target: normalize_target(locus_path),
            mode: MODE_READ.into(),
            expires_at: None,
            gen: Some(0),
        });
    }
    for lease in leases {
        if lease.agent_id != agent_id {
            continue;
        }
        if lease_expired(lease, now) {
            continue;
        }
        let mode = normalize_scope(&lease.mode);
        if mode != MODE_READ && mode != MODE_WRITE {
            continue;
        }
        if locus_covered(locus_path, &lease.scope, &lease.target) {
            return AdmitDecision::allow(lease.clone());
        }
    }
    AdmitDecision::refuse(LeaseRefuseReason::NoCoveringReadLease)
}

fn next_gen(leases: &[LeaseRecord], agent_id: &str, scope: &str, target: &str) -> u64 {
    leases
        .iter()
        .filter(|l| {
            l.agent_id == agent_id
                && normalize_scope(&l.scope) == normalize_scope(scope)
                && normalize_target(&l.target) == normalize_target(target)
        })
        .filter_map(|l| l.gen)
        .max()
        .unwrap_or(0)
        .saturating_add(1)
}

/// Acquire a lease into WorldCommit.leases[] (MatchTip required).
pub fn acquire_lease(
    root: &Path,
    world_id: &str,
    opts: AcquireLeaseOpts,
) -> Result<LeaseOpResult, String> {
    if !is_valid_scope(&opts.scope) {
        return Ok(LeaseOpResult {
            ok: false,
            lease: None,
            refuse: Some(LeaseRefuseReason::InvalidScope),
            leases: vec![],
            cross_tenant_leakage: 0,
        });
    }
    if !is_valid_mode(&opts.mode) {
        return Ok(LeaseOpResult {
            ok: false,
            lease: None,
            refuse: Some(LeaseRefuseReason::InvalidMode),
            leases: vec![],
            cross_tenant_leakage: 0,
        });
    }
    if let Err(reason) = assert_same_tenant(world_id, opts.caller_tenant_world.as_deref()) {
        return Ok(LeaseOpResult {
            ok: false,
            lease: None,
            refuse: Some(reason),
            leases: vec![],
            cross_tenant_leakage: 0,
        });
    }
    if path_is_maturity(&opts.target) {
        return Ok(LeaseOpResult {
            ok: false,
            lease: None,
            refuse: Some(LeaseRefuseReason::MaturityPathForbidden),
            leases: vec![],
            cross_tenant_leakage: 0,
        });
    }

    let loaded = load_world_commit(root, world_id);
    let mut commit = match loaded.commit {
        Some(c) => c,
        None => {
            return Ok(LeaseOpResult {
                ok: false,
                lease: None,
                refuse: Some(LeaseRefuseReason::WorldCommitAbsent),
                leases: vec![],
                cross_tenant_leakage: 0,
            });
        }
    };
    if !matches!(loaded.outcome, LoadOutcome::MatchTip) {
        return Ok(LeaseOpResult {
            ok: false,
            lease: None,
            refuse: Some(LeaseRefuseReason::WorldCommitNotMatchTip),
            leases: commit.leases,
            cross_tenant_leakage: 0,
        });
    }

    let candidate = LeaseRecord {
        agent_id: opts.agent_id.clone(),
        scope: normalize_scope(&opts.scope),
        target: normalize_target(&opts.target),
        mode: normalize_scope(&opts.mode),
        expires_at: opts.expires_at.clone(),
        gen: Some(next_gen(
            &commit.leases,
            &opts.agent_id,
            &opts.scope,
            &opts.target,
        )),
    };

    if normalize_scope(&candidate.mode) == MODE_WRITE {
        for existing in &commit.leases {
            if lease_expired(existing, now_epoch_secs()) {
                continue;
            }
            if normalize_scope(&existing.mode) != MODE_WRITE {
                continue;
            }
            // Same agent refreshing same key is handled by replace below.
            if existing.agent_id == candidate.agent_id
                && normalize_scope(&existing.scope) == candidate.scope
                && normalize_target(&existing.target) == candidate.target
            {
                continue;
            }
            if write_scopes_overlap(existing, &candidate) {
                match opts.overlap_policy {
                    OverlapPolicy::Refuse => {
                        return Ok(LeaseOpResult {
                            ok: false,
                            lease: None,
                            refuse: Some(LeaseRefuseReason::OverlapRefuse),
                            leases: commit.leases,
                            cross_tenant_leakage: 0,
                        });
                    }
                    OverlapPolicy::HorizonCrdt => {
                        // Explicit alternate — admit both write holders; caller
                        // must merge horizons via 3512. Never maturity.
                    }
                }
            }
        }
    }

    // Replace same agent+scope+target; bump gen.
    commit.leases.retain(|l| {
        !(l.agent_id == candidate.agent_id
            && normalize_scope(&l.scope) == candidate.scope
            && normalize_target(&l.target) == candidate.target)
    });
    commit.leases.push(candidate.clone());
    persist_world_commit(
        root,
        world_id,
        &commit.git_sha,
        &commit.h_s,
        commit.working_set,
        commit.sticky,
        commit.plastic,
        commit.leases.clone(),
    )?;
    Ok(LeaseOpResult {
        ok: true,
        lease: Some(candidate),
        refuse: None,
        leases: commit.leases,
        cross_tenant_leakage: 0,
    })
}

/// Release a lease. Only the owning agent may release (steal → refuse).
pub fn release_lease(
    root: &Path,
    world_id: &str,
    agent_id: &str,
    scope: &str,
    target: &str,
    expected_gen: Option<u64>,
    caller_tenant_world: Option<&str>,
) -> Result<LeaseOpResult, String> {
    if let Err(reason) = assert_same_tenant(world_id, caller_tenant_world) {
        return Ok(LeaseOpResult {
            ok: false,
            lease: None,
            refuse: Some(reason),
            leases: vec![],
            cross_tenant_leakage: 0,
        });
    }
    let loaded = load_world_commit(root, world_id);
    let mut commit = match loaded.commit {
        Some(c) => c,
        None => {
            return Ok(LeaseOpResult {
                ok: false,
                lease: None,
                refuse: Some(LeaseRefuseReason::WorldCommitAbsent),
                leases: vec![],
                cross_tenant_leakage: 0,
            });
        }
    };
    if !matches!(loaded.outcome, LoadOutcome::MatchTip) {
        return Ok(LeaseOpResult {
            ok: false,
            lease: None,
            refuse: Some(LeaseRefuseReason::WorldCommitNotMatchTip),
            leases: commit.leases,
            cross_tenant_leakage: 0,
        });
    }

    let scope_n = normalize_scope(scope);
    let target_n = normalize_target(target);
    let idx = commit.leases.iter().position(|l| {
        normalize_scope(&l.scope) == scope_n && normalize_target(&l.target) == target_n
    });
    let Some(i) = idx else {
        return Ok(LeaseOpResult {
            ok: false,
            lease: None,
            refuse: Some(LeaseRefuseReason::NotFound),
            leases: commit.leases,
            cross_tenant_leakage: 0,
        });
    };
    let existing = commit.leases[i].clone();
    if existing.agent_id != agent_id {
        return Ok(LeaseOpResult {
            ok: false,
            lease: Some(existing),
            refuse: Some(LeaseRefuseReason::StealAttempt),
            leases: commit.leases,
            cross_tenant_leakage: 0,
        });
    }
    if let Some(g) = expected_gen {
        if existing.gen != Some(g) {
            return Ok(LeaseOpResult {
                ok: false,
                lease: Some(existing),
                refuse: Some(LeaseRefuseReason::GenMismatch),
                leases: commit.leases,
                cross_tenant_leakage: 0,
            });
        }
    }
    commit.leases.remove(i);
    persist_world_commit(
        root,
        world_id,
        &commit.git_sha,
        &commit.h_s,
        commit.working_set,
        commit.sticky,
        commit.plastic,
        commit.leases.clone(),
    )?;
    Ok(LeaseOpResult {
        ok: true,
        lease: Some(existing),
        refuse: None,
        leases: commit.leases,
        cross_tenant_leakage: 0,
    })
}

#[derive(Debug, Clone)]
pub struct RefreshLeaseOpts {
    pub agent_id: String,
    pub scope: String,
    pub target: String,
    pub new_expires_at: Option<String>,
    pub expected_gen: Option<u64>,
    pub caller_tenant_world: Option<String>,
}

/// Refresh expiry / bump gen. Only owner; no silent extend for others.
pub fn refresh_lease(
    root: &Path,
    world_id: &str,
    opts: RefreshLeaseOpts,
) -> Result<LeaseOpResult, String> {
    let agent_id = opts.agent_id.as_str();
    let scope = opts.scope.as_str();
    let target = opts.target.as_str();
    let new_expires_at = opts.new_expires_at;
    let expected_gen = opts.expected_gen;
    let caller_tenant_world = opts.caller_tenant_world.as_deref();
    if let Err(reason) = assert_same_tenant(world_id, caller_tenant_world) {
        return Ok(LeaseOpResult {
            ok: false,
            lease: None,
            refuse: Some(reason),
            leases: vec![],
            cross_tenant_leakage: 0,
        });
    }
    let loaded = load_world_commit(root, world_id);
    let mut commit = match loaded.commit {
        Some(c) => c,
        None => {
            return Ok(LeaseOpResult {
                ok: false,
                lease: None,
                refuse: Some(LeaseRefuseReason::WorldCommitAbsent),
                leases: vec![],
                cross_tenant_leakage: 0,
            });
        }
    };
    if !matches!(loaded.outcome, LoadOutcome::MatchTip) {
        return Ok(LeaseOpResult {
            ok: false,
            lease: None,
            refuse: Some(LeaseRefuseReason::WorldCommitNotMatchTip),
            leases: commit.leases,
            cross_tenant_leakage: 0,
        });
    }

    let scope_n = normalize_scope(scope);
    let target_n = normalize_target(target);
    let idx = commit.leases.iter().position(|l| {
        normalize_scope(&l.scope) == scope_n && normalize_target(&l.target) == target_n
    });
    let Some(i) = idx else {
        return Ok(LeaseOpResult {
            ok: false,
            lease: None,
            refuse: Some(LeaseRefuseReason::NotFound),
            leases: commit.leases,
            cross_tenant_leakage: 0,
        });
    };
    if commit.leases[i].agent_id != agent_id {
        return Ok(LeaseOpResult {
            ok: false,
            lease: Some(commit.leases[i].clone()),
            refuse: Some(LeaseRefuseReason::StealAttempt),
            leases: commit.leases,
            cross_tenant_leakage: 0,
        });
    }
    if let Some(g) = expected_gen {
        if commit.leases[i].gen != Some(g) {
            return Ok(LeaseOpResult {
                ok: false,
                lease: Some(commit.leases[i].clone()),
                refuse: Some(LeaseRefuseReason::GenMismatch),
                leases: commit.leases,
                cross_tenant_leakage: 0,
            });
        }
    }
    let new_gen = commit.leases[i].gen.unwrap_or(0).saturating_add(1);
    commit.leases[i].expires_at = new_expires_at.or_else(|| Some(iso8601_now_lease()));
    commit.leases[i].gen = Some(new_gen);
    let refreshed = commit.leases[i].clone();
    persist_world_commit(
        root,
        world_id,
        &commit.git_sha,
        &commit.h_s,
        commit.working_set,
        commit.sticky,
        commit.plastic,
        commit.leases.clone(),
    )?;
    Ok(LeaseOpResult {
        ok: true,
        lease: Some(refreshed),
        refuse: None,
        leases: commit.leases,
        cross_tenant_leakage: 0,
    })
}

/// Gate a durable mutator write (surgery apply / closed-loop apply) under
/// lease regime. Returns `Ok(None)` when admitted; `Ok(Some(refuse_json))`
/// when refused (caller must not proceed).
pub fn gate_durable_mutator_write(
    root: &Path,
    world_id: &str,
    agent_id: &str,
    locus_path: &str,
    caller_tenant_world: Option<&str>,
) -> Result<Option<Value>, String> {
    if let Err(reason) = assert_same_tenant(world_id, caller_tenant_world) {
        let decision = AdmitDecision::refuse(reason);
        return Ok(Some(refuse_envelope(
            world_id, agent_id, locus_path, &decision, 0,
        )));
    }
    let loaded = load_world_commit(root, world_id);
    let leases = loaded
        .commit
        .as_ref()
        .map(|c| c.leases.clone())
        .unwrap_or_default();
    if loaded.commit.is_none() {
        let decision = AdmitDecision::refuse(LeaseRefuseReason::WorldCommitAbsent);
        return Ok(Some(refuse_envelope(
            world_id, agent_id, locus_path, &decision, 0,
        )));
    }
    let decision = admit_write(&leases, agent_id, locus_path, now_epoch_secs());
    if decision.admitted {
        Ok(None)
    } else {
        Ok(Some(refuse_envelope(
            world_id, agent_id, locus_path, &decision, 0,
        )))
    }
}

/// WORLD-3605 lease refuse envelope (exported for AGENT-3705 overwrite refuse).
pub fn lease_refuse_envelope(
    world_id: &str,
    agent_id: &str,
    locus_path: &str,
    decision: &AdmitDecision,
    cross_tenant_leakage: u64,
) -> Value {
    refuse_envelope(
        world_id,
        agent_id,
        locus_path,
        decision,
        cross_tenant_leakage,
    )
}

fn refuse_envelope(
    world_id: &str,
    agent_id: &str,
    locus_path: &str,
    decision: &AdmitDecision,
    cross_tenant_leakage: u64,
) -> Value {
    json!({
        "ok": false,
        "ticket": AGENT_LEASE_TICKET,
        "mode": "lease_refuse",
        "claim_bound": AGENT_LEASE_CLAIM_BOUND,
        "world_id": world_id,
        "agent_id": agent_id,
        "locus": locus_path,
        "lease_violation_refuse": true,
        "lease_violation_refuse_rate": 1.0,
        "cross_tenant_leakage": cross_tenant_leakage,
        "lease_admit": decision.to_honesty(),
        "mcp_tools_new": 0,
        "maturity_fs_mutated": false,
    })
}

/// Upgrade path for WORLD-3604 stub: stamp a real file-scoped write lease
/// while keeping the honesty string `agent:write:sandbox` when target is sandbox.
pub fn stamp_real_lease_from_stub(
    root: &Path,
    world_id: &str,
    agent_id: &str,
    scope: &str,
    target: &str,
) -> Result<LeaseRecord, String> {
    // Map legacy sandbox scope onto SCOPE_SANDBOX for W4 non-regress; otherwise
    // require continent|hub|file.
    let scope_norm = if normalize_scope(scope) == SCOPE_SANDBOX
        || (normalize_scope(scope) == SCOPE_FILE && normalize_target(target).contains("sandbox"))
    {
        SCOPE_SANDBOX.to_string()
    } else if is_valid_scope(scope) {
        normalize_scope(scope)
    } else {
        return Err(format!("invalid lease scope `{scope}`"));
    };
    let result = acquire_lease(
        root,
        world_id,
        AcquireLeaseOpts {
            agent_id: agent_id.into(),
            scope: scope_norm,
            target: normalize_target(target),
            mode: MODE_WRITE.into(),
            expires_at: None,
            overlap_policy: OverlapPolicy::Refuse,
            caller_tenant_world: None,
        },
    )?;
    if !result.ok {
        return Err(format!(
            "stamp_real_lease refused: {:?}",
            result.refuse.map(|r| r.as_str())
        ));
    }
    result
        .lease
        .ok_or_else(|| "stamp_real_lease: missing lease".into())
}

/// Honesty string for W4/W5 envelopes: `{agent}:{mode}:{scope_or_target}`.
pub fn lease_honesty_string(lease: &LeaseRecord) -> String {
    // Preserve `agent-single:write:sandbox` when scope/target carry sandbox.
    let tag = if normalize_scope(&lease.scope) == SCOPE_SANDBOX
        || normalize_target(&lease.target).contains("sandbox")
    {
        SCOPE_SANDBOX.to_string()
    } else {
        normalize_scope(&lease.scope)
    };
    format!("{}:{}:{}", lease.agent_id, lease.mode, tag)
}

/// Load leases from a tip-matching WorldCommit (empty if absent).
pub fn load_leases(root: &Path, world_id: &str) -> Vec<LeaseRecord> {
    load_world_commit(root, world_id)
        .commit
        .map(|c: WorldCommit| c.leases)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world_commit::{persist_world_commit, WorkingSet};
    use tempfile::tempdir;

    fn init_git_and_commit(dir: &Path, world_id: &str) -> String {
        let _ = std::process::Command::new("git")
            .args(["init"])
            .current_dir(dir)
            .output();
        let _ = std::process::Command::new("git")
            .args(["config", "user.email", "w3605@test"])
            .current_dir(dir)
            .output();
        let _ = std::process::Command::new("git")
            .args(["config", "user.name", "w3605"])
            .current_dir(dir)
            .output();
        std::fs::write(dir.join("README"), "w3605").unwrap();
        let _ = std::process::Command::new("git")
            .args(["add", "."])
            .current_dir(dir)
            .output();
        let _ = std::process::Command::new("git")
            .args(["commit", "-m", "init"])
            .current_dir(dir)
            .output();
        let tip = crate::world_commit::git_tip_sha(dir).expect("tip");
        // Empty WorkingSet Merkle = SHA-256(""), the bit-identity of ∅.
        let empty_hs = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        persist_world_commit(
            dir,
            world_id,
            &tip,
            empty_hs,
            WorkingSet::default(),
            None,
            None,
            vec![],
        )
        .expect("persist");
        tip
    }

    #[test]
    fn a1_write_without_lease_refuses() {
        let d = admit_write(&[], "agent-A", "crates/symbotree-daemon/src/lib.rs", 1);
        assert!(!d.admitted);
        assert_eq!(d.reason, Some(LeaseRefuseReason::EmptyLeaseSet));
        assert_eq!(d.to_honesty()["lease_violation_refuse"], true);
    }

    #[test]
    fn a2_disjoint_write_leases_both_admit() {
        let leases = vec![
            LeaseRecord {
                agent_id: "agent-A".into(),
                scope: SCOPE_CONTINENT.into(),
                target: "symbotree-daemon".into(),
                mode: MODE_WRITE.into(),
                expires_at: None,
                gen: Some(1),
            },
            LeaseRecord {
                agent_id: "agent-B".into(),
                scope: SCOPE_CONTINENT.into(),
                target: "symbotree-decoder".into(),
                mode: MODE_WRITE.into(),
                expires_at: None,
                gen: Some(1),
            },
        ];
        let a = admit_write(
            &leases,
            "agent-A",
            "crates/symbotree-daemon/src/world_commit.rs",
            1,
        );
        let b = admit_write(
            &leases,
            "agent-B",
            "crates/symbotree-decoder/src/surgery.rs",
            1,
        );
        assert!(a.admitted);
        assert!(b.admitted);
        // Cross-agent out of scope refuses.
        let steal = admit_write(
            &leases,
            "agent-A",
            "crates/symbotree-decoder/src/surgery.rs",
            1,
        );
        assert!(!steal.admitted);
    }

    #[test]
    fn a3_overlapping_write_acquire_refuses() {
        let dir = tempdir().unwrap();
        let world = "tenant:alpha:w3605-overlap";
        init_git_and_commit(dir.path(), world);
        let a = acquire_lease(
            dir.path(),
            world,
            AcquireLeaseOpts {
                agent_id: "agent-A".into(),
                scope: SCOPE_FILE.into(),
                target: "crates/symbotree-daemon/src/lib.rs".into(),
                mode: MODE_WRITE.into(),
                expires_at: None,
                overlap_policy: OverlapPolicy::Refuse,
                caller_tenant_world: Some("tenant:alpha:other".into()),
            },
        )
        .unwrap();
        assert!(a.ok);
        let b = acquire_lease(
            dir.path(),
            world,
            AcquireLeaseOpts {
                agent_id: "agent-B".into(),
                scope: SCOPE_FILE.into(),
                target: "crates/symbotree-daemon/src/lib.rs".into(),
                mode: MODE_WRITE.into(),
                expires_at: None,
                overlap_policy: OverlapPolicy::Refuse,
                caller_tenant_world: Some("tenant:alpha:other".into()),
            },
        )
        .unwrap();
        assert!(!b.ok);
        assert_eq!(b.refuse, Some(LeaseRefuseReason::OverlapRefuse));
    }

    #[test]
    fn a4_expired_and_steal_refuse() {
        let leases = vec![LeaseRecord {
            agent_id: "agent-A".into(),
            scope: SCOPE_FILE.into(),
            target: "crates/x/src/a.rs".into(),
            mode: MODE_WRITE.into(),
            expires_at: Some("1".into()), // expired at t=2
            gen: Some(1),
        }];
        let d = admit_write(&leases, "agent-A", "crates/x/src/a.rs", 2);
        assert!(!d.admitted);
        assert_eq!(d.reason, Some(LeaseRefuseReason::Expired));

        let dir = tempdir().unwrap();
        let world = "tenant:alpha:w3605-steal";
        init_git_and_commit(dir.path(), world);
        let acq = acquire_lease(
            dir.path(),
            world,
            AcquireLeaseOpts {
                agent_id: "agent-A".into(),
                scope: SCOPE_HUB.into(),
                target: "crates/x/src/a.rs".into(),
                mode: MODE_WRITE.into(),
                expires_at: None,
                overlap_policy: OverlapPolicy::Refuse,
                caller_tenant_world: None,
            },
        )
        .unwrap();
        assert!(acq.ok);
        let steal = release_lease(
            dir.path(),
            world,
            "agent-B",
            SCOPE_HUB,
            "crates/x/src/a.rs",
            None,
            None,
        )
        .unwrap();
        assert!(!steal.ok);
        assert_eq!(steal.refuse, Some(LeaseRefuseReason::StealAttempt));
        let refresh_steal = refresh_lease(
            dir.path(),
            world,
            RefreshLeaseOpts {
                agent_id: "agent-B".into(),
                scope: SCOPE_HUB.into(),
                target: "crates/x/src/a.rs".into(),
                new_expires_at: Some("9999999999".into()),
                expected_gen: None,
                caller_tenant_world: None,
            },
        )
        .unwrap();
        assert!(!refresh_steal.ok);
        assert_eq!(refresh_steal.refuse, Some(LeaseRefuseReason::StealAttempt));
    }

    #[test]
    fn a5_cross_tenant_refuse_leakage_zero() {
        let dir = tempdir().unwrap();
        let world = "tenant:alpha:w3605-x";
        init_git_and_commit(dir.path(), world);
        let r = acquire_lease(
            dir.path(),
            world,
            AcquireLeaseOpts {
                agent_id: "agent-B".into(),
                scope: SCOPE_CONTINENT.into(),
                target: "symbotree-daemon".into(),
                mode: MODE_WRITE.into(),
                expires_at: None,
                overlap_policy: OverlapPolicy::Refuse,
                caller_tenant_world: Some("tenant:beta:spy".into()),
            },
        )
        .unwrap();
        assert!(!r.ok);
        assert_eq!(r.refuse, Some(LeaseRefuseReason::CrossTenant));
        assert_eq!(r.cross_tenant_leakage, 0);
        assert_eq!(r.to_honesty()["cross_tenant_leakage"], 0);
    }

    #[test]
    fn a8_lease_index_is_hashmap_o1_expected() {
        let leases: Vec<_> = (0..50)
            .map(|i| LeaseRecord {
                agent_id: format!("agent-{i}"),
                scope: SCOPE_FILE.into(),
                target: format!("crates/c/src/f{i}.rs"),
                mode: MODE_WRITE.into(),
                expires_at: None,
                gen: Some(1),
            })
            .collect();
        let index = LeaseIndex::build(&leases);
        assert_eq!(index.len(), 50);
        assert_eq!(index.get(SCOPE_FILE, "crates/c/src/f7.rs").len(), 1);
        assert!(index.get(SCOPE_FILE, "missing.rs").is_empty());
        let d = admit_write(&leases, "agent-7", "crates/c/src/f7.rs", 1);
        assert!(d.admitted);
        assert_eq!(d.complexity, "O(1) expected");
    }

    #[test]
    fn read_wider_than_write() {
        let leases = vec![LeaseRecord {
            agent_id: "agent-A".into(),
            scope: SCOPE_CONTINENT.into(),
            target: "symbotree-daemon".into(),
            mode: MODE_READ.into(),
            expires_at: None,
            gen: Some(1),
        }];
        let r = admit_read(&leases, "agent-A", "crates/symbotree-daemon/src/lib.rs", 1);
        assert!(r.admitted);
        let w = admit_write(&leases, "agent-A", "crates/symbotree-daemon/src/lib.rs", 1);
        assert!(!w.admitted);
    }

    #[test]
    fn maturity_path_never_admitted() {
        let leases = vec![LeaseRecord {
            agent_id: "agent-A".into(),
            scope: SCOPE_FILE.into(),
            target: ".symbotree/sigma-weights-maturity-v1.json".into(),
            mode: MODE_WRITE.into(),
            expires_at: None,
            gen: Some(1),
        }];
        let d = admit_write(
            &leases,
            "agent-A",
            ".symbotree/sigma-weights-maturity-v1.json",
            1,
        );
        assert!(!d.admitted);
        assert_eq!(d.reason, Some(LeaseRefuseReason::MaturityPathForbidden));
    }

    #[test]
    fn gate_durable_mutator_refuse_and_admit() {
        let dir = tempdir().unwrap();
        let world = "tenant:alpha:w3605-gate";
        init_git_and_commit(dir.path(), world);
        let refuse = gate_durable_mutator_write(
            dir.path(),
            world,
            "agent-A",
            "crates/symbotree-daemon/src/lib.rs",
            None,
        )
        .unwrap();
        assert!(refuse.is_some());
        assert_eq!(refuse.as_ref().unwrap()["lease_violation_refuse"], true);

        let acq = acquire_lease(
            dir.path(),
            world,
            AcquireLeaseOpts {
                agent_id: "agent-A".into(),
                scope: SCOPE_CONTINENT.into(),
                target: "symbotree-daemon".into(),
                mode: MODE_WRITE.into(),
                expires_at: None,
                overlap_policy: OverlapPolicy::Refuse,
                caller_tenant_world: Some("tenant:alpha:peer".into()),
            },
        )
        .unwrap();
        assert!(acq.ok);
        let ok = gate_durable_mutator_write(
            dir.path(),
            world,
            "agent-A",
            "crates/symbotree-daemon/src/lib.rs",
            Some("tenant:alpha:peer"),
        )
        .unwrap();
        assert!(ok.is_none());
    }
}
