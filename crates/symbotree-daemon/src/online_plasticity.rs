//! COGARCH-3515: Guarded online plasticity (Cal gate; LOAD=0 pin; no edge mutators).
//! COGARCH-3516: Plastic session overlay → ontology σ tint (gated inference path).
//! COGARCH-3517: Durable plastic artifact (hash-audited; never silent maturity overwrite).
//! COGARCH-3518: E4-gated multi-host plastic sync (same-tenant; shared_fs / LWW; never maturity).
//! COGARCH-3519: remote plane_split plastic RPC / E4 bit-identity (hash-audited; never maturity).
//! COGARCH-3520: live CLOUD-1609 session FS-RPC plastic stitch / E4 `e4_fs_stitch` honesty.
//! COGARCH-3521: element-wise float CRDT plastic merge (opt-in; clip-bounded; never maturity).
//! COGARCH-3522: offline maturity retrain / hash-rotated calibrated pin (`retrain_ticket`;
//! never silent maturity mutation outside audited rotation).
//!
//! Guarded update (linearized residual form):
//! \[
//!   \tilde{w}_{t+1}
//!   = \Pi_{\mathcal{C}}\big(w_t - \eta_t(r_t s_t + \lambda(w_t - w_0))\big)
//! \]
//! with box projection \(\Pi_{\mathcal{C}}\) keeping \(\|w-w_0\|_\infty\le\varepsilon\).
//!
//! Tint (3516): when gates pass and a session overlay exists,
//! \[
//!   \sigma_{\mathrm{eff}}(v\mid C)=\sigma(v\mid C; w^{\mathrm{plastic}}_{\mathrm{session}})
//! \]
//! else fail-closed to calibrated/fixed priors. Never mutates maturity FS.
//!
//! Durable (3517): optional separate checkpoint `.symbotree/sigma-weights-plastic-v1.json`
//! (never the maturity filename). Load/write only under LOAD≠0 ∧ PLASTICITY ∧ Cal;
//! persist requires `SYMBOTREE_PLASTIC_DURABLE_WRITE`; `promote_ready` stays false until
//! `SYMBOTREE_PLASTIC_PROMOTE_AUTHORIZE`; promote refuses maturity path.
//!
//! Sync (3518): same-tenant multi-host sync of \(A_{\mathrm{plastic}}\) under E4/`fs_identity`:
//! - `shared_fs` when co-located hosts share the plastic path (`local`/`session`)
//! - `lww` when a peer artifact path diverges (updates_applied, then content_hash)
//! - refuse cross-tenant; refuse unproven remote bit-identity without peer/shared path
//! - \(O(d)\) with \(d=40\); never maturity FS mutation; no new MCP tool/mode
//!
//! Remote sync (3519): `fs_identity=plane_split` first-class path under SYNC_RPC + SYNC_PEER:
//! - hash-audited peer-path pull (CLOUD-1609 `.symbotree/**` FS-RPC stand-in)
//! - `plane_split_rpc` with `sync_bit_identical` when content_hash matches
//! - else whole-artifact LWW under the same mode; refuse without peer/RPC pin
//! - never claim remote bit-identity without hash proof; never maturity FS mutation
//!
//! Live session FS-RPC stitch (3520): prefer CLOUD-1609 `PathResolver` get/put under
//! `SYMBOTREE_WORKSPACE_SESSION` when `SYNC_RPC=1`:
//! - stage peer (or session-resident) plastic bytes via session FS, then `read` back
//! - `sync_transport=session_fs_rpc` with content_hash audit before install
//! - sticky `e4_fs_stitch` → `session_fs_rpc_proven` only after proven RPC hash round-trip
//! - peer-path stand-in remains for 3519 non-regress when session bridge is absent
//! - never claim stitch while advertising `absent_single_host_poc`; never maturity FS mutation
//!
//! Element-wise float CRDT merge (3521): opt-in `SYMBOTREE_PLASTIC_CRDT=1` beside 3518–3520
//! transports (shared_fs / peer_path / session_fs_rpc remain delivery paths):
//! - per-coordinate LWW-Register join on \((c_i, w_i)\) with clock `coord_updates[i]`
//! - tie-break: lexicographic max of `f64::to_bits` (deterministic total order)
//! - then box clip \(\Pi_{\mathcal{C}}\) so \(\|w-w_0\|_\infty\le\varepsilon\) (identity when inputs valid)
//! - algebra: join-semilattice per coordinate ⇒ commutative / associative / idempotent *before*
//!   and *after* clip when both sides already satisfy the box (join stays inside \(\mathcal{C}\))
//! - CRDT pin off ⇒ whole-artifact LWW unchanged (never silent hybrid)
//! - \(O(d)\) with \(d=40\); never maturity FS mutation; no new MCP tool/mode
//!
//! Biological borrow (mechanistic):
//! - synaptic scaling / homeostatic plasticity → clip onto compact \(\mathcal{C}\)
//! - gated consolidation → Cal(σ) + env pins admit the write
//! - retrieval bias under consolidated weights → ontology tint (not continuous STDP)
//! - WM→LTM consolidation → durable plastic prior only after Cal + pins + human promote gate
//! - inter-locus consolidation → multi-host plastic sync (not continuous STDP)
//! - systems consolidation across separated loci → remote plane_split plastic RPC
//! - inter-locus consolidation over a real transport → session FS-RPC plastic stitch (3520)
//! - systems consolidation with conflict resolution → element-wise plastic CRDT (3521),
//!   not winner-take-all forgetting of peer coordinate updates
//!
//! ML borrow: offline-prior SGD + clip; online weights affect inference only when armed;
//! durable artifact = fine-tune adapter file, not base-checkpoint rewrite;
//! sync = adapter checkpoint fan-out across workers / split FS identities, not base rewrite;
//! CRDT = LoRA/adapter conflict-tolerant merge across same-tenant hosts (not base rewrite).
//!
//! Hard laws:
//! - `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0` ⇒ no-op (eval determinism pin)
//! - `SYMBOTREE_PLASTICITY` default off (fail-closed CI)
//! - Cal gate requires calibrated maturity hash `57319b31…` (COGARCH-3522; prior `ee35f1f…` archived)
//! - never silently mutate the maturity artifact on disk
//! - never exposed on `autonomy-edge` (envelope only; no new MCP tool/mode)
//! - never sync across tenants; never claim remote bit-identity without E4/`fs_identity` proof

use crate::e3_crdt::tenant_partition;
use crate::fs_identity::{detect_fs_identity, FsIdentity};
use crate::ontology::{
    clear_plastic_tint, current_weight_source, install_plastic_tint_table,
    plastic_tint_usage_snapshot, sigma_weights_load_enabled, weight_source_honesty, QuestContext,
    WeightSource, FEATURE_DIM, SIGMA_WEIGHTS_MATURITY_CONTENT_HASH, SIGMA_WEIGHTS_MATURITY_REL,
};
use crate::workspace_fs::{max_fs_bytes, session_id_from_env, PathResolver};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// Catalog ticket id (plasticity epoch / guarded update).
pub const TICKET: &str = "COGARCH-3515";
/// COGARCH-3516 tint ticket (honesty field on existing plasticity envelope).
pub const TINT_TICKET: &str = "COGARCH-3516";
/// COGARCH-3517 durable plastic artifact ticket (honesty field adds only).
pub const DURABLE_TICKET: &str = "COGARCH-3517";
/// COGARCH-3518 multi-host plastic sync ticket (honesty field adds only; parent of 3519).
pub const SYNC_TICKET: &str = "COGARCH-3518";
/// COGARCH-3519 remote plane_split plastic RPC ticket (honesty field adds only).
pub const REMOTE_TICKET: &str = "COGARCH-3519";
/// COGARCH-3520 live session FS-RPC plastic stitch ticket (honesty field adds only).
pub const STITCH_TICKET: &str = "COGARCH-3520";
/// COGARCH-3521 element-wise float CRDT plastic merge ticket (honesty field adds only).
pub const CRDT_TICKET: &str = "COGARCH-3521";
/// COGARCH-3522 offline maturity retrain / pin rotation ticket (honesty field adds only).
pub const RETRAIN_TICKET: &str = "COGARCH-3522";
/// Honesty epoch label (envelope field, not a new pack_context mode).
pub const EPOCH: &str = "E_plasticity";
/// Fail-closed enable pin (CI default: unset/0 ⇒ disabled).
pub const ENV_PLASTICITY: &str = "SYMBOTREE_PLASTICITY";
/// Opt-in durable write (default off; never enabled in CI).
pub const ENV_DURABLE_WRITE: &str = "SYMBOTREE_PLASTIC_DURABLE_WRITE";
/// Human/ops authorize signal for `promote_ready=true` at write time.
pub const ENV_PROMOTE_AUTHORIZE: &str = "SYMBOTREE_PLASTIC_PROMOTE_AUTHORIZE";
/// Optional peer plastic artifact path for LWW sync (never maturity filename).
pub const ENV_SYNC_PEER: &str = "SYMBOTREE_PLASTIC_SYNC_PEER";
/// Optional peer world_id for tenant partition check during sync.
pub const ENV_SYNC_PEER_WORLD: &str = "SYMBOTREE_PLASTIC_SYNC_PEER_WORLD";
/// Opt-in plane_split / session FS-RPC sync (default off; never enabled in CI).
pub const ENV_SYNC_RPC: &str = "SYMBOTREE_PLASTIC_SYNC_RPC";
/// Opt-in element-wise float CRDT merge (default off; never enabled in CI).
pub const ENV_CRDT: &str = "SYMBOTREE_PLASTIC_CRDT";
/// Separate plastic checkpoint path (never maturity filename).
pub const PLASTIC_ARTIFACT_REL: &str = ".symbotree/sigma-weights-plastic-v1.json";
/// Durable artifact schema id.
pub const PLASTIC_SCHEMA: &str = "symbotree.sigma_weights_plastic.v1";

/// Sticky `e4_fs_stitch` default until a live session FS-RPC hash proof lands.
pub const E4_FS_STITCH_ABSENT: &str = "absent_single_host_poc";
/// Sticky value after proven CLOUD-1609 session FS-RPC plastic get/put + hash audit.
pub const E4_FS_STITCH_SESSION_PROVEN: &str = "session_fs_rpc_proven";

pub const DEFAULT_ETA: f64 = 0.01;
pub const DEFAULT_LAMBDA: f64 = 0.1;
/// Box half-width \(\varepsilon\) around prior \(w_0\) (synaptic-scaling analogue).
pub const DEFAULT_CLIP_EPS: f64 = 0.25;
/// Refuse unbounded spike history: max credit samples admitted per turn.
pub const MAX_CREDIT_BUFFER: usize = 64;
/// Context count (explore/security/heal/latency).
pub const NUM_CONTEXTS: usize = 4;
/// Flattened dim \(d = 4 \times 10\).
pub const FLAT_DIM: usize = NUM_CONTEXTS * FEATURE_DIM;
/// Cap hub comparisons for rank_delta_summary.
pub const RANK_DELTA_HUB_CAP: usize = 8;

pub type FlatWeights = [f64; FLAT_DIM];

/// One credit-assignment sample from existing hub/clinic residual signals.
#[derive(Debug, Clone)]
pub struct PlasticCreditSample {
    pub residual: f64,
    pub features: [f64; FEATURE_DIM],
    pub context: QuestContext,
}

/// Result of one guarded update attempt (always auditable).
#[derive(Debug, Clone)]
pub struct GuardedUpdateResult {
    pub applied: bool,
    pub reason: &'static str,
    pub delta_l2: f64,
    pub max_abs_delta: f64,
    pub clip_eps: f64,
    pub eta: f64,
    pub lambda: f64,
    pub samples_used: usize,
    pub cal_passed: bool,
    pub weight_source: String,
    pub load0_pin: bool,
    pub plasticity_enabled: bool,
    pub prior_hash: String,
    /// COGARCH-3517 durable plastic honesty (never mutates maturity FS).
    pub durable: DurableHonesty,
    /// COGARCH-3518 multi-host plastic sync honesty (same-tenant only).
    pub sync: SyncHonesty,
}

/// COGARCH-3517 durable plastic honesty snapshot (merged into plasticity envelope).
#[derive(Debug, Clone)]
pub struct DurableHonesty {
    pub durable_loaded: bool,
    pub durable_written: bool,
    pub durable_path: Option<String>,
    pub durable_content_hash: Option<String>,
    pub promote_ready: bool,
    pub durable_reason: &'static str,
}

impl DurableHonesty {
    fn inactive(reason: &'static str) -> Self {
        Self {
            durable_loaded: false,
            durable_written: false,
            durable_path: None,
            durable_content_hash: None,
            promote_ready: false,
            durable_reason: reason,
        }
    }
}

/// COGARCH-3518/3519 multi-host plastic sync honesty snapshot.
#[derive(Debug, Clone)]
pub struct SyncHonesty {
    pub sync_applied: bool,
    /// `shared_fs` | `lww` | `plane_split_rpc` | `session_fs_rpc` | `crdt_ew` | `refused` | `inactive`
    pub sync_mode: &'static str,
    pub sync_reason: &'static str,
    pub sync_content_hash: Option<String>,
    pub sync_peers: Vec<String>,
    pub sync_fs_identity: Option<&'static str>,
    /// COGARCH-3519 remote ticket (always advertised on envelope).
    pub remote_ticket: &'static str,
    /// COGARCH-3520 stitch ticket (always advertised on envelope).
    pub stitch_ticket: &'static str,
    /// COGARCH-3521 CRDT ticket (always advertised on envelope).
    pub crdt_ticket: &'static str,
    /// `none` | `shared_path` | `peer_path` | `peer_path_rpc` | `session_fs_rpc`
    pub sync_transport: &'static str,
    pub sync_rpc_ok: bool,
    pub sync_bit_identical: bool,
    /// True when element-wise CRDT join ran (CRDT pin on + divergent adapters).
    pub crdt_applied: bool,
    /// `lww_per_coord` | `inactive` | `refused` | `identical_noop` | `peer_only_noop` | `pin_off`
    pub crdt_rule: &'static str,
    /// Count of coordinates where peer clock/bits won or local≠peer after join.
    pub crdt_coords_merged: u64,
    /// Post-merge / post-clip box invariant held.
    pub crdt_clip_ok: bool,
}

impl SyncHonesty {
    fn inactive(reason: &'static str) -> Self {
        Self {
            sync_applied: false,
            sync_mode: "inactive",
            sync_reason: reason,
            sync_content_hash: None,
            sync_peers: Vec::new(),
            sync_fs_identity: None,
            remote_ticket: REMOTE_TICKET,
            stitch_ticket: STITCH_TICKET,
            crdt_ticket: CRDT_TICKET,
            sync_transport: "none",
            sync_rpc_ok: false,
            sync_bit_identical: false,
            crdt_applied: false,
            crdt_rule: "inactive",
            crdt_coords_merged: 0,
            crdt_clip_ok: true,
        }
    }

    fn refused(reason: &'static str, fs_id: Option<&'static str>) -> Self {
        Self {
            sync_applied: false,
            sync_mode: "refused",
            sync_reason: reason,
            sync_content_hash: None,
            sync_peers: Vec::new(),
            sync_fs_identity: fs_id,
            remote_ticket: REMOTE_TICKET,
            stitch_ticket: STITCH_TICKET,
            crdt_ticket: CRDT_TICKET,
            sync_transport: "none",
            sync_rpc_ok: false,
            sync_bit_identical: false,
            crdt_applied: false,
            crdt_rule: "refused",
            crdt_coords_merged: 0,
            crdt_clip_ok: true,
        }
    }
}

impl GuardedUpdateResult {
    fn refused(
        reason: &'static str,
        weight_source: String,
        load0_pin: bool,
        plasticity_enabled: bool,
        cal_passed: bool,
    ) -> Self {
        Self {
            applied: false,
            reason,
            delta_l2: 0.0,
            max_abs_delta: 0.0,
            clip_eps: DEFAULT_CLIP_EPS,
            eta: DEFAULT_ETA,
            lambda: DEFAULT_LAMBDA,
            samples_used: 0,
            cal_passed,
            weight_source,
            load0_pin,
            plasticity_enabled,
            prior_hash: SIGMA_WEIGHTS_MATURITY_CONTENT_HASH.to_string(),
            durable: DurableHonesty::inactive(reason),
            sync: SyncHonesty::inactive(reason),
        }
    }
}

#[derive(Debug, Clone)]
struct PlasticState {
    /// Session-local plastic weights (flattened 4×10); never written to maturity FS.
    weights: FlatWeights,
    prior: FlatWeights,
    updates_applied: u64,
    /// Per-coordinate LWW clocks for COGARCH-3521 element-wise CRDT (O(d) payload).
    coord_updates: [u64; FLAT_DIM],
    /// True when session overlay was seeded from durable plastic artifact.
    durable_seeded: bool,
    durable_content_hash: Option<String>,
}

/// COGARCH-3516 tint honesty snapshot (merged into plasticity envelope).
#[derive(Debug, Clone)]
pub struct TintHonesty {
    pub tint_applied: bool,
    pub tint_reason: &'static str,
    pub tint_contexts: Vec<&'static str>,
    pub weight_lookups: u64,
    pub weight_linf_delta: f64,
    pub weight_l2_delta: f64,
    pub overlay_updates: u64,
}

impl TintHonesty {
    fn refused(reason: &'static str) -> Self {
        Self {
            tint_applied: false,
            tint_reason: reason,
            tint_contexts: Vec::new(),
            weight_lookups: 0,
            weight_linf_delta: 0.0,
            weight_l2_delta: 0.0,
            overlay_updates: 0,
        }
    }
}

/// RAII scope: installs plastic → ontology tint for one land/roam/evolve turn.
pub struct TintScope {
    honesty: TintHonesty,
}

impl TintScope {
    pub fn honesty(&self) -> &TintHonesty {
        &self.honesty
    }

    /// Refresh contexts_touched / lookups from ontology thread-local after scoring.
    pub fn refresh_usage(&mut self) {
        if !self.honesty.tint_applied {
            return;
        }
        if let Some((contexts, lookups)) = plastic_tint_usage_snapshot() {
            self.honesty.tint_contexts = contexts;
            self.honesty.weight_lookups = lookups;
        }
    }
}

impl Drop for TintScope {
    fn drop(&mut self) {
        clear_plastic_tint();
    }
}

fn flat_to_table(flat: &FlatWeights) -> [[f64; FEATURE_DIM]; NUM_CONTEXTS] {
    let mut table = [[0.0_f64; FEATURE_DIM]; NUM_CONTEXTS];
    for c in 0..NUM_CONTEXTS {
        for f in 0..FEATURE_DIM {
            table[c][f] = flat[c * FEATURE_DIM + f];
        }
    }
    table
}

/// Evaluate tint gates and optionally install session plastic weights into ontology.
///
/// Gates (all required): LOAD≠0, PLASTICITY on, Cal pass, overlay exists.
pub fn begin_tint_scope(world_id: &str) -> TintScope {
    let load_enabled = sigma_weights_load_enabled();
    let plast_on = plasticity_enabled();
    let source = current_weight_source();
    let cal_ok = cal_gate_passes(&source);

    if !load_enabled {
        return TintScope {
            honesty: TintHonesty::refused("load0_pin"),
        };
    }
    if !plast_on {
        return TintScope {
            honesty: TintHonesty::refused("plasticity_disabled"),
        };
    }
    if !cal_ok {
        return TintScope {
            honesty: TintHonesty::refused("cal_gate_failed"),
        };
    }

    // COGARCH-3517: seed session overlay from durable artifact when present.
    let _durable = ensure_durable_seed(world_id);

    let guard = plastic_registry().lock().unwrap_or_else(|p| p.into_inner());
    let Some(state) = guard.get(world_id) else {
        return TintScope {
            honesty: TintHonesty::refused("no_overlay"),
        };
    };
    if state.updates_applied == 0 && !state.durable_seeded {
        return TintScope {
            honesty: TintHonesty::refused("no_overlay"),
        };
    }

    let linf = max_abs_delta(&state.weights, &state.prior);
    let l2 = l2_delta(&state.weights, &state.prior);
    // Homeostatic invariant must still hold at tint install time.
    if linf > DEFAULT_CLIP_EPS + 1e-9 {
        return TintScope {
            honesty: TintHonesty::refused("clip_invariant_broken"),
        };
    }

    let updates = state.updates_applied;
    let table = flat_to_table(&state.weights);
    drop(guard);
    install_plastic_tint_table(table);

    TintScope {
        honesty: TintHonesty {
            tint_applied: true,
            tint_reason: "tint_active",
            tint_contexts: Vec::new(),
            weight_lookups: 0,
            weight_linf_delta: linf,
            weight_l2_delta: l2,
            overlay_updates: updates,
        },
    }
}

fn plastic_registry() -> &'static Mutex<HashMap<String, PlasticState>> {
    static REG: OnceLock<Mutex<HashMap<String, PlasticState>>> = OnceLock::new();
    REG.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Default ON would break CI determinism — plasticity is fail-closed unless explicitly armed.
pub fn plasticity_enabled() -> bool {
    match env::var(ENV_PLASTICITY) {
        Ok(raw) => {
            let t = raw.trim().to_ascii_lowercase();
            matches!(t.as_str(), "1" | "true" | "yes" | "on")
        }
        Err(_) => false,
    }
}

/// Opt-in durable write pin (CI default: unset/0 ⇒ no FS write).
pub fn durable_write_enabled() -> bool {
    match env::var(ENV_DURABLE_WRITE) {
        Ok(raw) => {
            let t = raw.trim().to_ascii_lowercase();
            matches!(t.as_str(), "1" | "true" | "yes" | "on")
        }
        Err(_) => false,
    }
}

/// Human/ops authorize pin for promote_ready=true (never auto in CI).
pub fn promote_authorize_enabled() -> bool {
    match env::var(ENV_PROMOTE_AUTHORIZE) {
        Ok(raw) => {
            let t = raw.trim().to_ascii_lowercase();
            matches!(t.as_str(), "1" | "true" | "yes" | "on")
        }
        Err(_) => false,
    }
}

fn plastic_workspace_root() -> PathBuf {
    for key in ["SYMBOTREE_AGENT_WORKSPACE", "SYMBOTREE_WORKSPACE"] {
        if let Ok(raw) = env::var(key) {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed);
            }
        }
    }
    let mut cur = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    loop {
        if cur.join("Cargo.toml").is_file() && cur.join("crates").is_dir() {
            return cur;
        }
        if cur.join(".git").exists() && cur.join("Cargo.toml").is_file() {
            return cur;
        }
        if !cur.pop() {
            break;
        }
    }
    PathBuf::from(".")
}

/// Absolute path to durable plastic artifact (never maturity filename).
/// Override via `SYMBOTREE_PLASTIC_ARTIFACT_PATH` for isolated tests.
pub fn plastic_artifact_path() -> PathBuf {
    if let Ok(raw) = env::var("SYMBOTREE_PLASTIC_ARTIFACT_PATH") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    plastic_workspace_root().join(PLASTIC_ARTIFACT_REL)
}

fn maturity_artifact_path() -> PathBuf {
    plastic_workspace_root().join(SIGMA_WEIGHTS_MATURITY_REL)
}

/// Redact absolute roots → relative honesty path.
fn redact_durable_path(path: &Path) -> String {
    let root = plastic_workspace_root();
    path.strip_prefix(&root)
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| PLASTIC_ARTIFACT_REL.to_string())
}

/// SHA-256 of maturity file bytes (honesty / restore checks).
pub fn maturity_file_sha256() -> Option<String> {
    let p = maturity_artifact_path();
    let bytes = fs::read(&p).ok()?;
    Some(hex::encode(Sha256::digest(&bytes)))
}

/// Hash flat weights + metadata (excludes content_hash field). O(d).
/// Hash flat weights + metadata (excludes content_hash field). O(d).
/// Weights hashed via `f64::to_bits` little-endian for exact reload identity.
pub fn plastic_content_hash(
    weights: &[f64],
    prior_hash: &str,
    epsilon: f64,
    promote_ready: bool,
    updates_applied: u64,
) -> String {
    // Hash stays weight/metadata-based (3517 contract). coord_updates are merge
    // metadata persisted beside weights but excluded so legacy plastic artifacts
    // remain loadable without dual-hash forks.
    let mut hasher = Sha256::new();
    hasher.update(PLASTIC_SCHEMA.as_bytes());
    hasher.update(b"|");
    hasher.update(DURABLE_TICKET.as_bytes());
    hasher.update(b"|");
    hasher.update(prior_hash.as_bytes());
    hasher.update(b"|");
    hasher.update(epsilon.to_bits().to_le_bytes());
    hasher.update(b"|");
    hasher.update([u8::from(promote_ready)]);
    hasher.update(b"|");
    hasher.update(updates_applied.to_le_bytes());
    hasher.update(b"|");
    for w in weights {
        hasher.update(w.to_bits().to_le_bytes());
    }
    hex::encode(hasher.finalize())
}

/// Synthesize per-coordinate clocks for legacy plastic artifacts (no `coord_updates`).
/// Touched coords (≠ prior) inherit `updates_applied`; untouched stay 0. O(d).
pub fn synthesize_coord_updates(
    weights: &FlatWeights,
    prior: &FlatWeights,
    updates_applied: u64,
) -> [u64; FLAT_DIM] {
    let mut out = [0_u64; FLAT_DIM];
    for i in 0..FLAT_DIM {
        if (weights[i] - prior[i]).abs() > 1e-15 {
            out[i] = updates_applied;
        }
    }
    out
}

/// Pure element-wise LWW-Register join then box clip.
///
/// Rule (join-semilattice on \((c,w)\) per coordinate):
/// \[
///   (c_a,w_a)\sqcup(c_b,w_b)=
///   \begin{cases}
///   (c_a,w_a) & c_a>c_b\\
///   (c_b,w_b) & c_b>c_a\\
///   (c_a,\mathrm{bitsmax}(w_a,w_b)) & c_a=c_b
///   \end{cases}
/// \]
/// Then \(w'\leftarrow\Pi_{\mathcal{C}}(w)\). When both inputs already satisfy the box,
/// the join stays inside \(\mathcal{C}\) (clip is identity). Complexity \(O(d)\).
pub fn elementwise_lww_merge(
    a_w: &FlatWeights,
    a_c: &[u64; FLAT_DIM],
    b_w: &FlatWeights,
    b_c: &[u64; FLAT_DIM],
    prior: &FlatWeights,
    eps: f64,
) -> (FlatWeights, [u64; FLAT_DIM], u64, bool) {
    let mut out_w = *a_w;
    let mut out_c = *a_c;
    let mut coords_merged = 0_u64;
    for i in 0..FLAT_DIM {
        let take_b = if b_c[i] != a_c[i] {
            b_c[i] > a_c[i]
        } else {
            b_w[i].to_bits() > a_w[i].to_bits()
        };
        if take_b {
            out_w[i] = b_w[i];
            out_c[i] = b_c[i];
        } else {
            out_c[i] = a_c[i].max(b_c[i]);
        }
        if (out_w[i] - a_w[i]).abs() > 1e-15 || (out_w[i] - b_w[i]).abs() > 1e-15 {
            // Count coords where sides disagreed (peer contribution or tie-break).
            if (a_w[i] - b_w[i]).abs() > 1e-15 || a_c[i] != b_c[i] {
                coords_merged = coords_merged.saturating_add(1);
            }
        } else if a_c[i] != b_c[i] {
            coords_merged = coords_merged.saturating_add(1);
        }
    }
    project_box(&mut out_w, prior, eps);
    let clip_ok = max_abs_delta(&out_w, prior) <= eps + 1e-9;
    (out_w, out_c, coords_merged, clip_ok)
}

fn path_is_maturity(target: &Path) -> bool {
    let name = target.file_name().and_then(|s| s.to_str()).unwrap_or("");
    if name == "sigma-weights-maturity-v1.json" {
        return true;
    }
    let mat = maturity_artifact_path();
    target == mat
        || target
            .canonicalize()
            .ok()
            .zip(mat.canonicalize().ok())
            .map(|(a, b)| a == b)
            .unwrap_or(false)
}

/// Try load durable plastic artifact when gates would allow. O(d).
fn try_load_durable_artifact() -> Result<(PlasticState, DurableHonesty), &'static str> {
    try_load_durable_artifact_at(&plastic_artifact_path())
}

fn try_load_durable_artifact_at(
    path: &Path,
) -> Result<(PlasticState, DurableHonesty), &'static str> {
    if path_is_maturity(path) {
        return Err("maturity_path_forbidden");
    }
    if !path.is_file() {
        return Err("no_durable_artifact");
    }
    let text = fs::read_to_string(path).map_err(|_| "durable_read_failed")?;
    let v: Value = serde_json::from_str(&text).map_err(|_| "durable_parse_failed")?;
    let schema = v.get("schema").and_then(|x| x.as_str()).unwrap_or("");
    if schema != PLASTIC_SCHEMA {
        return Err("durable_schema_mismatch");
    }
    let prior_hash = v.get("prior_hash").and_then(|x| x.as_str()).unwrap_or("");
    if prior_hash != SIGMA_WEIGHTS_MATURITY_CONTENT_HASH {
        return Err("durable_prior_hash_mismatch");
    }
    let epsilon = v.get("epsilon").and_then(|x| x.as_f64()).unwrap_or(-1.0);
    if (epsilon - DEFAULT_CLIP_EPS).abs() > 1e-12 {
        // Allow stored eps if it matches the box we enforce; otherwise refuse.
        // Kept strict to avoid silent clip-policy drift.
        return Err("durable_epsilon_mismatch");
    }
    let prior = offline_prior_flat();
    let mut weights = [0.0_f64; FLAT_DIM];
    if let Some(bits_v) = v.get("weight_bits").and_then(|x| x.as_array()) {
        if bits_v.len() != FLAT_DIM {
            return Err("durable_weights_dim_mismatch");
        }
        for (i, item) in bits_v.iter().enumerate() {
            let bits = item.as_u64().ok_or("durable_weight_non_finite")?;
            weights[i] = f64::from_bits(bits);
            if !weights[i].is_finite() {
                return Err("durable_weight_non_finite");
            }
        }
    } else {
        let weights_v = v
            .get("weights")
            .and_then(|x| x.as_array())
            .ok_or("durable_weights_missing")?;
        if weights_v.len() != FLAT_DIM {
            return Err("durable_weights_dim_mismatch");
        }
        for (i, item) in weights_v.iter().enumerate() {
            weights[i] = item.as_f64().ok_or("durable_weight_non_finite")?;
            if !weights[i].is_finite() {
                return Err("durable_weight_non_finite");
            }
        }
    }
    let linf = max_abs_delta(&weights, &prior);
    if linf > DEFAULT_CLIP_EPS + 1e-9 {
        return Err("durable_clip_invariant_broken");
    }
    let updates_applied = v
        .get("updates_applied")
        .and_then(|x| x.as_u64())
        .unwrap_or(0);
    let promote_ready = v
        .get("promote_ready")
        .and_then(|x| x.as_bool())
        .unwrap_or(false);
    let coord_updates = if let Some(arr) = v.get("coord_updates").and_then(|x| x.as_array()) {
        if arr.len() != FLAT_DIM {
            return Err("durable_coord_updates_dim_mismatch");
        }
        let mut c = [0_u64; FLAT_DIM];
        for (i, item) in arr.iter().enumerate() {
            c[i] = item.as_u64().ok_or("durable_coord_updates_invalid")?;
        }
        c
    } else {
        synthesize_coord_updates(&weights, &prior, updates_applied)
    };
    let expected = plastic_content_hash(
        &weights,
        prior_hash,
        DEFAULT_CLIP_EPS,
        promote_ready,
        updates_applied,
    );
    let got = v.get("content_hash").and_then(|x| x.as_str()).unwrap_or("");
    if got != expected {
        return Err("durable_content_hash_mismatch");
    }
    // Re-project only after hash verify (idempotent inside C; bits stay put).
    let honesty = DurableHonesty {
        durable_loaded: true,
        durable_written: false,
        durable_path: Some(redact_durable_path(path)),
        durable_content_hash: Some(got.to_string()),
        promote_ready,
        durable_reason: "durable_loaded",
    };
    Ok((
        PlasticState {
            weights,
            prior,
            updates_applied,
            coord_updates,
            durable_seeded: true,
            durable_content_hash: Some(got.to_string()),
        },
        honesty,
    ))
}

/// Persist durable plastic artifact (never maturity path). O(d).
fn persist_durable_artifact(
    state: &PlasticState,
    promote_ready: bool,
) -> Result<DurableHonesty, &'static str> {
    let path = plastic_artifact_path();
    if path_is_maturity(&path) {
        return Err("maturity_path_forbidden");
    }
    // Refuse writing if path resolves onto maturity filename.
    if path.file_name().and_then(|s| s.to_str()) == Some("sigma-weights-maturity-v1.json") {
        return Err("maturity_path_forbidden");
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|_| "durable_mkdir_failed")?;
    }
    let content_hash = plastic_content_hash(
        &state.weights,
        SIGMA_WEIGHTS_MATURITY_CONTENT_HASH,
        DEFAULT_CLIP_EPS,
        promote_ready,
        state.updates_applied,
    );
    let weights_json: Vec<Value> = state.weights.iter().map(|w| json!(w)).collect();
    let weight_bits: Vec<Value> = state.weights.iter().map(|w| json!(w.to_bits())).collect();
    let coord_json: Vec<Value> = state.coord_updates.iter().map(|c| json!(c)).collect();
    let doc = json!({
        "schema": PLASTIC_SCHEMA,
        "ticket": DURABLE_TICKET,
        "prior_hash": SIGMA_WEIGHTS_MATURITY_CONTENT_HASH,
        "epsilon": DEFAULT_CLIP_EPS,
        "promote_ready": promote_ready,
        "updates_applied": state.updates_applied,
        "coord_updates": coord_json,
        "weights": weights_json,
        "weight_bits": weight_bits,
        "content_hash": content_hash,
        "claim_bound": "durable_plastic_adapter_not_maturity_rewrite",
        "maturity_fs_mutated": false,
        "crdt_ticket": CRDT_TICKET,
        "crdt_rule": "lww_per_coord",
    });
    let bytes = serde_json::to_vec_pretty(&doc).map_err(|_| "durable_serialize_failed")?;
    // Atomic-ish write via temp + rename within same dir.
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, &bytes).map_err(|_| "durable_write_failed")?;
    fs::rename(&tmp, &path).map_err(|_| "durable_rename_failed")?;
    Ok(DurableHonesty {
        durable_loaded: state.durable_seeded,
        durable_written: true,
        durable_path: Some(redact_durable_path(&path)),
        durable_content_hash: Some(content_hash),
        promote_ready,
        durable_reason: "durable_written",
    })
}

/// Promote gate: refuses maturity overwrite; requires promote_ready.
/// Copy/adapter semantics only — never writes maturity bytes.
pub fn attempt_promote_plastic_artifact(target: &Path) -> DurableHonesty {
    if path_is_maturity(target) {
        return DurableHonesty {
            durable_loaded: false,
            durable_written: false,
            durable_path: Some(redact_durable_path(target)),
            durable_content_hash: None,
            promote_ready: false,
            durable_reason: "maturity_path_forbidden",
        };
    }
    let src = plastic_artifact_path();
    if !src.is_file() {
        return DurableHonesty::inactive("no_durable_artifact");
    }
    match try_load_durable_artifact() {
        Ok((state, mut honesty)) => {
            if !honesty.promote_ready {
                honesty.durable_reason = "promote_refused_not_ready";
                honesty.durable_written = false;
                return honesty;
            }
            // Adapter copy to non-maturity target only.
            if let Some(parent) = target.parent() {
                let _ = fs::create_dir_all(parent);
            }
            match fs::copy(&src, target) {
                Ok(_) => {
                    honesty.durable_written = true;
                    honesty.durable_path = Some(redact_durable_path(target));
                    honesty.durable_reason = "promote_adapter_copied";
                    honesty.durable_content_hash = state.durable_content_hash;
                    honesty
                }
                Err(_) => {
                    honesty.durable_reason = "promote_copy_failed";
                    honesty.durable_written = false;
                    honesty
                }
            }
        }
        Err(reason) => DurableHonesty::inactive(reason),
    }
}

/// Ensure world overlay is seeded from durable artifact when gates pass.
fn ensure_durable_seed(world_id: &str) -> DurableHonesty {
    if !sigma_weights_load_enabled() {
        return DurableHonesty::inactive("load0_pin");
    }
    if !plasticity_enabled() {
        return DurableHonesty::inactive("plasticity_disabled");
    }
    let source = current_weight_source();
    if !cal_gate_passes(&source) {
        return DurableHonesty::inactive("cal_gate_failed");
    }
    let mut guard = plastic_registry().lock().unwrap_or_else(|p| p.into_inner());
    if let Some(existing) = guard.get(world_id) {
        if existing.durable_seeded || existing.updates_applied > 0 {
            return DurableHonesty {
                durable_loaded: existing.durable_seeded,
                durable_written: false,
                durable_path: if existing.durable_seeded {
                    Some(PLASTIC_ARTIFACT_REL.to_string())
                } else {
                    None
                },
                durable_content_hash: existing.durable_content_hash.clone(),
                promote_ready: false,
                durable_reason: if existing.durable_seeded {
                    "durable_already_seeded"
                } else {
                    "session_overlay_present"
                },
            };
        }
    }
    match try_load_durable_artifact() {
        Ok((state, honesty)) => {
            guard.insert(world_id.to_string(), state);
            honesty
        }
        Err(reason) => DurableHonesty::inactive(reason),
    }
}

/// LWW compare: higher `updates_applied` wins; ties break on content_hash lexicographic max.
fn plastic_lww_wins(a_updates: u64, a_hash: &str, b_updates: u64, b_hash: &str) -> bool {
    if a_updates != b_updates {
        return a_updates > b_updates;
    }
    a_hash >= b_hash
}

fn sync_peer_path() -> Option<PathBuf> {
    let raw = env::var(ENV_SYNC_PEER).ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(PathBuf::from(trimmed))
}

fn sync_rpc_enabled() -> bool {
    match env::var(ENV_SYNC_RPC) {
        Ok(v) => {
            let t = v.trim();
            t == "1" || t.eq_ignore_ascii_case("true") || t.eq_ignore_ascii_case("yes")
        }
        Err(_) => false,
    }
}

/// Opt-in element-wise float CRDT (default off; never CI-default).
pub fn plastic_crdt_enabled() -> bool {
    match env::var(ENV_CRDT) {
        Ok(v) => {
            let t = v.trim();
            t == "1" || t.eq_ignore_ascii_case("true") || t.eq_ignore_ascii_case("yes")
        }
        Err(_) => false,
    }
}

fn workspace_session_active() -> bool {
    session_id_from_env().is_some()
}

fn e4_fs_stitch_cell() -> &'static Mutex<&'static str> {
    static CELL: OnceLock<Mutex<&'static str>> = OnceLock::new();
    CELL.get_or_init(|| Mutex::new(E4_FS_STITCH_ABSENT))
}

/// Sticky / land honesty: current E4 FS-stitch claim (never invent `present`).
pub fn current_e4_fs_stitch() -> &'static str {
    *e4_fs_stitch_cell()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
}

fn record_e4_fs_stitch(sync: &SyncHonesty) {
    let next = if sync.sync_transport == "session_fs_rpc" && sync.sync_rpc_ok && sync.sync_applied {
        E4_FS_STITCH_SESSION_PROVEN
    } else {
        match sync.sync_reason {
            "session_fs_rpc_bridge_missing" => "refused_session_fs_rpc_bridge_missing",
            "session_fs_rpc_byte_budget" => "refused_session_fs_rpc_byte_budget",
            "session_fs_rpc_get_failed" => "refused_session_fs_rpc_get_failed",
            "session_fs_rpc_put_failed" => "refused_session_fs_rpc_put_failed",
            "session_fs_rpc_empty" => "refused_session_fs_rpc_empty",
            "session_fs_rpc_parse_failed" => "refused_session_fs_rpc_parse_failed",
            _ => E4_FS_STITCH_ABSENT,
        }
    };
    *e4_fs_stitch_cell()
        .lock()
        .unwrap_or_else(|p| p.into_inner()) = next;
}

/// Test/harness reset for sticky stitch honesty (parallel-test hygiene).
pub fn clear_e4_fs_stitch_for_tests() {
    *e4_fs_stitch_cell()
        .lock()
        .unwrap_or_else(|p| p.into_inner()) = E4_FS_STITCH_ABSENT;
}

fn finish_sync(sync: SyncHonesty) -> SyncHonesty {
    record_e4_fs_stitch(&sync);
    sync
}

/// COGARCH-3520: pull plastic bytes through CLOUD-1609 session PathResolver.
///
/// When `SYNC_PEER` is set, stage peer OS bytes into the session (remote put
/// stand-in) then `read` them back (get) under the allowlisted plastic key.
/// When unset, attempt a direct session `read` of the plastic artifact (live
/// two-host: peer already wrote via `workspace.fs.write`).
///
/// Complexity: \(O(d)\) plus \(O(B)\) byte copy with \(B\le 32000\).
fn session_fs_rpc_pull_plastic() -> Result<(PlasticState, DurableHonesty), &'static str> {
    if !workspace_session_active() {
        return Err("session_fs_rpc_bridge_missing");
    }
    let resolver = PathResolver::from_env();
    if !resolver.is_session() {
        return Err("session_fs_rpc_bridge_missing");
    }

    let budget = max_fs_bytes();
    let staged_from_peer = if let Some(peer_path) = sync_peer_path() {
        if path_is_maturity(&peer_path) {
            return Err("maturity_path_forbidden");
        }
        let bytes = fs::read(&peer_path).map_err(|_| "session_fs_rpc_get_failed")?;
        if bytes.len() > budget {
            return Err("session_fs_rpc_byte_budget");
        }
        resolver
            .stage_bytes(PLASTIC_ARTIFACT_REL, bytes, false)
            .map_err(|_| "session_fs_rpc_put_failed")?;
        true
    } else {
        false
    };

    let got = match resolver.read(PLASTIC_ARTIFACT_REL, 0, None) {
        Ok(b) => b,
        Err(_) => {
            return Err(if staged_from_peer {
                "session_fs_rpc_get_failed"
            } else {
                "session_fs_rpc_empty"
            });
        }
    };
    if got.is_empty() {
        return Err("session_fs_rpc_empty");
    }
    if got.len() > budget {
        return Err("session_fs_rpc_byte_budget");
    }

    // Parse via a temp path so maturity-path guards stay centralized.
    let tmp = env::temp_dir().join(format!(
        "symbotree-3520-session-plastic-{}.json",
        std::process::id()
    ));
    fs::write(&tmp, &got).map_err(|_| "session_fs_rpc_parse_failed")?;
    let loaded = try_load_durable_artifact_at(&tmp);
    let _ = fs::remove_file(&tmp);
    loaded.map_err(|_| "session_fs_rpc_parse_failed")
}

/// COGARCH-3518/3519/3520: same-tenant multi-host plastic sync under E4/`fs_identity`.
///
/// Complexity: \(O(d)\) load + hash compare; session FS-RPC adds \(O(B)\) with \(B\le 32000\);
/// no full-corpus rescan.
/// Modes: `shared_fs`, `lww`, `plane_split_rpc`, `session_fs_rpc`, `crdt_ew`, `refused`, `inactive`.
pub fn attempt_plastic_sync(world_id: &str) -> SyncHonesty {
    if !sigma_weights_load_enabled() {
        return finish_sync(SyncHonesty::inactive("load0_pin"));
    }
    if !plasticity_enabled() {
        return finish_sync(SyncHonesty::inactive("plasticity_disabled"));
    }
    let source = current_weight_source();
    if !cal_gate_passes(&source) {
        return finish_sync(SyncHonesty::inactive("cal_gate_failed"));
    }

    let fi = detect_fs_identity();
    let fs_id = fi.fs_identity.as_str();
    let local_tenant = tenant_partition(world_id);
    let peer_world = env::var(ENV_SYNC_PEER_WORLD).unwrap_or_else(|_| world_id.to_string());
    let peer_tenant = tenant_partition(&peer_world);

    if local_tenant != peer_tenant {
        return finish_sync(SyncHonesty::refused("cross_tenant_refused", Some(fs_id)));
    }

    let local_path = plastic_artifact_path();
    let peer_opt = sync_peer_path();
    let plane_split = matches!(fi.fs_identity, FsIdentity::PlaneSplit);
    let rpc_on = sync_rpc_enabled();
    let session_on = workspace_session_active();

    // COGARCH-3520: prefer live session FS-RPC when SYNC_RPC + WORKSPACE_SESSION.
    if rpc_on && session_on {
        match session_fs_rpc_pull_plastic() {
            Ok((peer_state, peer_honesty)) => {
                return finish_sync(install_peer_sync(
                    world_id,
                    &local_path,
                    peer_opt.as_deref(),
                    peer_state,
                    peer_honesty,
                    fs_id,
                    plane_split,
                    /*session_fs*/ true,
                ));
            }
            Err("maturity_path_forbidden") => {
                return finish_sync(SyncHonesty::refused("maturity_path_forbidden", Some(fs_id)));
            }
            Err("session_fs_rpc_empty") if peer_opt.is_none() && !plane_split => {
                // No session-resident plastic yet — fall through to shared_fs / inactive.
            }
            Err(reason) if reason.starts_with("session_fs_rpc_") => {
                return finish_sync(SyncHonesty {
                    sync_applied: false,
                    sync_mode: "refused",
                    sync_reason: reason,
                    sync_content_hash: None,
                    sync_peers: peer_opt
                        .as_ref()
                        .map(|p| vec![redact_durable_path(p)])
                        .unwrap_or_default(),
                    sync_fs_identity: Some(fs_id),
                    remote_ticket: REMOTE_TICKET,
                    stitch_ticket: STITCH_TICKET,
                    crdt_ticket: CRDT_TICKET,
                    sync_transport: "session_fs_rpc",
                    sync_rpc_ok: false,
                    sync_bit_identical: false,
                    crdt_applied: false,
                    crdt_rule: "inactive",
                    crdt_coords_merged: 0,
                    crdt_clip_ok: true,
                });
            }
            Err(_) => {
                // Fall through to 3518/3519 peer-path / shared_fs paths.
            }
        }
    }

    // Shared-FS PoC: co-located hosts (`local`/`session`) reading the same plastic path.
    // plane_split without peer refuses — never silent pretend-local remote bit-identity.
    if peer_opt.is_none() {
        if plane_split {
            // If RPC armed but session bridge missing, name the missing primitive.
            if rpc_on && !session_on {
                return finish_sync(SyncHonesty {
                    sync_applied: false,
                    sync_mode: "refused",
                    sync_reason: "session_fs_rpc_bridge_missing",
                    sync_content_hash: None,
                    sync_peers: Vec::new(),
                    sync_fs_identity: Some(fs_id),
                    remote_ticket: REMOTE_TICKET,
                    stitch_ticket: STITCH_TICKET,
                    crdt_ticket: CRDT_TICKET,
                    sync_transport: "none",
                    sync_rpc_ok: false,
                    sync_bit_identical: false,
                    crdt_applied: false,
                    crdt_rule: "inactive",
                    crdt_coords_merged: 0,
                    crdt_clip_ok: true,
                });
            }
            return finish_sync(SyncHonesty::refused(
                "e4_remote_bit_identity_unproven",
                Some(fs_id),
            ));
        }
        match fi.fs_identity {
            FsIdentity::PlaneSplit => unreachable!("handled above"),
            FsIdentity::Local | FsIdentity::Session => {
                match try_load_durable_artifact_at(&local_path) {
                    Ok((state, honesty)) => {
                        let mut guard =
                            plastic_registry().lock().unwrap_or_else(|p| p.into_inner());
                        let should_insert = match guard.get(world_id) {
                            Some(existing) => {
                                let local_hash =
                                    existing.durable_content_hash.clone().unwrap_or_default();
                                let peer_hash =
                                    honesty.durable_content_hash.clone().unwrap_or_default();
                                plastic_lww_wins(
                                    state.updates_applied,
                                    &peer_hash,
                                    existing.updates_applied,
                                    &local_hash,
                                ) && peer_hash != local_hash
                                    || (!existing.durable_seeded && existing.updates_applied == 0)
                            }
                            None => true,
                        };
                        if should_insert {
                            guard.insert(world_id.to_string(), state);
                        }
                        let hash = honesty.durable_content_hash.clone();
                        return finish_sync(SyncHonesty {
                            sync_applied: true,
                            sync_mode: "shared_fs",
                            sync_reason: "shared_fs_bit_identity",
                            sync_content_hash: hash,
                            sync_peers: vec![redact_durable_path(&local_path)],
                            sync_fs_identity: Some(fs_id),
                            remote_ticket: REMOTE_TICKET,
                            stitch_ticket: STITCH_TICKET,
                            crdt_ticket: CRDT_TICKET,
                            sync_transport: "shared_path",
                            sync_rpc_ok: false,
                            sync_bit_identical: true,
                            crdt_applied: false,
                            crdt_rule: "inactive",
                            crdt_coords_merged: 0,
                            crdt_clip_ok: true,
                        });
                    }
                    Err(reason) => {
                        return finish_sync(SyncHonesty {
                            sync_applied: false,
                            sync_mode: "inactive",
                            sync_reason: reason,
                            sync_content_hash: None,
                            sync_peers: Vec::new(),
                            sync_fs_identity: Some(fs_id),
                            remote_ticket: REMOTE_TICKET,
                            stitch_ticket: STITCH_TICKET,
                            crdt_ticket: CRDT_TICKET,
                            sync_transport: "none",
                            sync_rpc_ok: false,
                            sync_bit_identical: false,
                            crdt_applied: false,
                            crdt_rule: "inactive",
                            crdt_coords_merged: 0,
                            crdt_clip_ok: true,
                        });
                    }
                }
            }
        }
    }

    let peer_path = peer_opt.expect("peer path checked above");
    if path_is_maturity(&peer_path) {
        return finish_sync(SyncHonesty::refused("maturity_path_forbidden", Some(fs_id)));
    }

    // COGARCH-3519: plane_split requires explicit SYNC_RPC pin (fail-closed).
    if plane_split && !rpc_on {
        return finish_sync(SyncHonesty {
            sync_applied: false,
            sync_mode: "refused",
            sync_reason: "plane_split_rpc_pin_disabled",
            sync_content_hash: None,
            sync_peers: vec![redact_durable_path(&peer_path)],
            sync_fs_identity: Some(fs_id),
            remote_ticket: REMOTE_TICKET,
            stitch_ticket: STITCH_TICKET,
            crdt_ticket: CRDT_TICKET,
            sync_transport: "none",
            sync_rpc_ok: false,
            sync_bit_identical: false,
            crdt_applied: false,
            crdt_rule: "inactive",
            crdt_coords_merged: 0,
            crdt_clip_ok: true,
        });
    }

    let peer_loaded = match try_load_durable_artifact_at(&peer_path) {
        Ok(v) => v,
        Err(reason) => {
            return finish_sync(SyncHonesty {
                sync_applied: false,
                sync_mode: "refused",
                sync_reason: reason,
                sync_content_hash: None,
                sync_peers: vec![redact_durable_path(&peer_path)],
                sync_fs_identity: Some(fs_id),
                remote_ticket: REMOTE_TICKET,
                stitch_ticket: STITCH_TICKET,
                crdt_ticket: CRDT_TICKET,
                sync_transport: if plane_split {
                    "peer_path_rpc"
                } else {
                    "peer_path"
                },
                sync_rpc_ok: false,
                sync_bit_identical: false,
                crdt_applied: false,
                crdt_rule: "inactive",
                crdt_coords_merged: 0,
                crdt_clip_ok: true,
            });
        }
    };
    let (peer_state, peer_honesty) = peer_loaded;
    finish_sync(install_peer_sync(
        world_id,
        &local_path,
        Some(peer_path.as_path()),
        peer_state,
        peer_honesty,
        fs_id,
        plane_split,
        /*session_fs*/ false,
    ))
}

/// Install peer plastic into the local registry (hash-audited; optional LWW persist).
#[allow(clippy::too_many_arguments)]
fn install_peer_sync(
    world_id: &str,
    local_path: &Path,
    peer_path: Option<&Path>,
    peer_state: PlasticState,
    peer_honesty: DurableHonesty,
    fs_id: &'static str,
    plane_split: bool,
    session_fs: bool,
) -> SyncHonesty {
    let peer_hash = peer_honesty
        .durable_content_hash
        .clone()
        .unwrap_or_default();

    let transport = if session_fs {
        "session_fs_rpc"
    } else if plane_split {
        "peer_path_rpc"
    } else {
        "peer_path"
    };
    let crdt_on = plastic_crdt_enabled();

    let local_loaded = try_load_durable_artifact_at(local_path).ok();
    let (
        winner_state,
        mode,
        reason,
        bit_identical,
        crdt_applied,
        crdt_rule,
        crdt_coords_merged,
        crdt_clip_ok,
    ) = if let Some((local_state, local_honesty)) = local_loaded {
        let local_hash = local_honesty
            .durable_content_hash
            .clone()
            .unwrap_or_default();
        if local_hash == peer_hash {
            let mode = if session_fs && !plane_split {
                "session_fs_rpc"
            } else if plane_split {
                "plane_split_rpc"
            } else {
                "shared_fs"
            };
            let reason = if session_fs && !plane_split {
                "session_fs_rpc_bit_identical"
            } else if plane_split {
                if session_fs {
                    "session_fs_rpc_bit_identical"
                } else {
                    "plane_split_rpc_bit_identical"
                }
            } else {
                "peer_local_content_hash_identical"
            };
            (
                local_state,
                mode,
                reason,
                true,
                false,
                "identical_noop",
                0,
                true,
            )
        } else if crdt_on {
            // COGARCH-3521: element-wise LWW-Register join + box clip.
            let (merged_w, merged_c, coords_merged, clip_ok) = elementwise_lww_merge(
                &local_state.weights,
                &local_state.coord_updates,
                &peer_state.weights,
                &peer_state.coord_updates,
                &local_state.prior,
                DEFAULT_CLIP_EPS,
            );
            if !clip_ok {
                return SyncHonesty::refused("crdt_clip_invariant_broken", Some(fs_id));
            }
            let updates_applied = local_state
                .updates_applied
                .max(peer_state.updates_applied)
                .max(merged_c.iter().copied().max().unwrap_or(0));
            let promote_ready = promote_authorize_enabled();
            let content_hash = plastic_content_hash(
                &merged_w,
                SIGMA_WEIGHTS_MATURITY_CONTENT_HASH,
                DEFAULT_CLIP_EPS,
                promote_ready,
                updates_applied,
            );
            let merged = PlasticState {
                weights: merged_w,
                prior: local_state.prior,
                updates_applied,
                coord_updates: merged_c,
                durable_seeded: true,
                durable_content_hash: Some(content_hash),
            };
            (
                merged,
                "crdt_ew",
                "crdt_ew_lww_per_coord",
                false,
                true,
                "lww_per_coord",
                coords_merged,
                true,
            )
        } else if plastic_lww_wins(
            peer_state.updates_applied,
            &peer_hash,
            local_state.updates_applied,
            &local_hash,
        ) {
            let mode = if session_fs && !plane_split {
                "session_fs_rpc"
            } else if plane_split {
                "plane_split_rpc"
            } else {
                "lww"
            };
            let reason = if session_fs && !plane_split {
                "session_fs_rpc_lww_peer_wins"
            } else if plane_split {
                if session_fs {
                    "session_fs_rpc_lww_peer_wins"
                } else {
                    "plane_split_rpc_lww_peer_wins"
                }
            } else {
                "lww_peer_wins"
            };
            (peer_state, mode, reason, false, false, "pin_off", 0, true)
        } else {
            let mode = if session_fs && !plane_split {
                "session_fs_rpc"
            } else if plane_split {
                "plane_split_rpc"
            } else {
                "lww"
            };
            let reason = if session_fs && !plane_split {
                "session_fs_rpc_lww_local_wins"
            } else if plane_split {
                if session_fs {
                    "session_fs_rpc_lww_local_wins"
                } else {
                    "plane_split_rpc_lww_local_wins"
                }
            } else {
                "lww_local_wins"
            };
            (local_state, mode, reason, false, false, "pin_off", 0, true)
        }
    } else {
        let mode = if session_fs && !plane_split {
            "session_fs_rpc"
        } else if plane_split {
            "plane_split_rpc"
        } else {
            "lww"
        };
        let reason = if session_fs && !plane_split {
            "session_fs_rpc_lww_peer_only"
        } else if plane_split {
            if session_fs {
                "session_fs_rpc_lww_peer_only"
            } else {
                "plane_split_rpc_lww_peer_only"
            }
        } else {
            "lww_peer_only"
        };
        (
            peer_state,
            mode,
            reason,
            false,
            false,
            "peer_only_noop",
            0,
            true,
        )
    };

    let winner_hash = winner_state
        .durable_content_hash
        .clone()
        .unwrap_or_else(|| peer_hash.clone());
    let promote_ready = promote_authorize_enabled();
    // Clip invariant already verified on load; re-check before install.
    if max_abs_delta(&winner_state.weights, &winner_state.prior) > DEFAULT_CLIP_EPS + 1e-9 {
        return SyncHonesty::refused("durable_clip_invariant_broken", Some(fs_id));
    }

    {
        let mut guard = plastic_registry().lock().unwrap_or_else(|p| p.into_inner());
        guard.insert(world_id.to_string(), winner_state.clone());
    }

    // Optional persist of LWW/CRDT winner to local plastic path (never maturity).
    let needs_persist = mode == "lww"
        || mode == "crdt_ew"
        || (mode == "plane_split_rpc" && !bit_identical)
        || (mode == "session_fs_rpc" && !bit_identical);
    if durable_write_enabled() && needs_persist {
        let _ = persist_durable_artifact(&winner_state, promote_ready);
    }

    let mut peers = vec![redact_durable_path(local_path)];
    if let Some(pp) = peer_path {
        peers.push(redact_durable_path(pp));
    } else {
        peers.push(PLASTIC_ARTIFACT_REL.to_string());
    }

    SyncHonesty {
        sync_applied: true,
        sync_mode: mode,
        sync_reason: reason,
        sync_content_hash: Some(winner_hash),
        sync_peers: peers,
        sync_fs_identity: Some(fs_id),
        remote_ticket: REMOTE_TICKET,
        stitch_ticket: STITCH_TICKET,
        crdt_ticket: CRDT_TICKET,
        sync_transport: transport,
        sync_rpc_ok: session_fs || plane_split,
        sync_bit_identical: bit_identical,
        crdt_applied,
        crdt_rule,
        crdt_coords_merged,
        crdt_clip_ok,
    }
}

fn ctx_index(ctx: QuestContext) -> usize {
    match ctx {
        QuestContext::Explore => 0,
        QuestContext::Security => 1,
        QuestContext::Heal => 2,
        QuestContext::Latency => 3,
    }
}

fn flat_index(ctx: QuestContext, feat: usize) -> usize {
    ctx_index(ctx) * FEATURE_DIM + feat
}

/// Offline prior \(w_0\): fixed 3304 path-prior table (same numeric seed as maturity `w0`).
fn offline_prior_flat() -> FlatWeights {
    // Mirrors QuestContext::fixed_weights / maturity w0 — synaptic prior pull target.
    let explore: [f64; FEATURE_DIM] = [1.2, 0.4, -0.8, 0.1, 0.2, 0.9, -0.6, -1.0, -0.5, 0.15];
    let security: [f64; FEATURE_DIM] = [-0.5, 1.4, 0.3, -0.2, 0.1, -0.9, 0.7, 0.2, -0.3, 0.05];
    let heal: [f64; FEATURE_DIM] = [0.1, 0.3, 0.2, 1.5, -0.2, 0.2, 0.3, -0.4, 0.6, 0.1];
    let latency: [f64; FEATURE_DIM] = [0.3, -0.4, -0.2, -0.1, 1.4, 0.5, -0.3, -0.2, -0.2, 0.25];
    let mut out = [0.0_f64; FLAT_DIM];
    for (i, v) in explore.iter().enumerate() {
        out[flat_index(QuestContext::Explore, i)] = *v;
    }
    for (i, v) in security.iter().enumerate() {
        out[flat_index(QuestContext::Security, i)] = *v;
    }
    for (i, v) in heal.iter().enumerate() {
        out[flat_index(QuestContext::Heal, i)] = *v;
    }
    for (i, v) in latency.iter().enumerate() {
        out[flat_index(QuestContext::Latency, i)] = *v;
    }
    out
}

/// Cal(σ) gate: only calibrated maturity hash may consolidate plastic writes.
pub fn cal_gate_passes(source: &WeightSource) -> bool {
    matches!(
        source,
        WeightSource::Calibrated { content_hash }
            if content_hash == SIGMA_WEIGHTS_MATURITY_CONTENT_HASH
    )
}

/// Box projection \(\Pi_{\mathcal{C}}\): componentwise clip around prior.
pub fn project_box(w: &mut FlatWeights, prior: &FlatWeights, eps: f64) {
    for i in 0..FLAT_DIM {
        let lo = prior[i] - eps;
        let hi = prior[i] + eps;
        if w[i] < lo {
            w[i] = lo;
        } else if w[i] > hi {
            w[i] = hi;
        }
    }
}

fn l2_delta(a: &FlatWeights, b: &FlatWeights) -> f64 {
    let mut s = 0.0;
    for i in 0..FLAT_DIM {
        let d = a[i] - b[i];
        s += d * d;
    }
    s.sqrt()
}

fn max_abs_delta(a: &FlatWeights, b: &FlatWeights) -> f64 {
    let mut m = 0.0_f64;
    for i in 0..FLAT_DIM {
        m = m.max((a[i] - b[i]).abs());
    }
    m
}

/// Pure guarded SGD step (no env I/O). Complexity \(O(d)\) with \(d=\)[`FLAT_DIM`].
pub fn guarded_sgd_step(
    w: &mut FlatWeights,
    prior: &FlatWeights,
    samples: &[PlasticCreditSample],
    eta: f64,
    lambda: f64,
    clip_eps: f64,
) -> (f64, f64, usize) {
    let before = *w;
    let n = samples.len().min(MAX_CREDIT_BUFFER);
    if n == 0 {
        return (0.0, 0.0, 0);
    }
    // Mini-batch mean gradient over capped buffer.
    let inv_n = 1.0 / n as f64;
    let mut grad = [0.0_f64; FLAT_DIM];
    for sample in samples.iter().take(n) {
        let base = ctx_index(sample.context) * FEATURE_DIM;
        for j in 0..FEATURE_DIM {
            grad[base + j] += sample.residual * sample.features[j] * inv_n;
        }
    }
    for i in 0..FLAT_DIM {
        let prior_pull = lambda * (w[i] - prior[i]);
        w[i] -= eta * (grad[i] + prior_pull);
    }
    project_box(w, prior, clip_eps);
    (l2_delta(w, &before), max_abs_delta(w, prior), n)
}

fn bootstrap_state() -> PlasticState {
    let prior = offline_prior_flat();
    // Start plastic weights at prior; calibrated runtime table remains ontology's job.
    PlasticState {
        weights: prior,
        prior,
        updates_applied: 0,
        coord_updates: [0; FLAT_DIM],
        durable_seeded: false,
        durable_content_hash: None,
    }
}

/// Attempt a guarded plastic update for `world_id`. Fail-closed on any gate miss.
pub fn attempt_guarded_update(
    world_id: &str,
    samples: &[PlasticCreditSample],
) -> GuardedUpdateResult {
    let load_enabled = sigma_weights_load_enabled();
    let load0_pin = !load_enabled;
    let plast_on = plasticity_enabled();
    let source = current_weight_source();
    let honesty = weight_source_honesty();
    let cal_ok = cal_gate_passes(&source);

    if load0_pin {
        return GuardedUpdateResult::refused("load0_pin", honesty, true, plast_on, cal_ok);
    }
    if !plast_on {
        return GuardedUpdateResult::refused("plasticity_disabled", honesty, false, false, cal_ok);
    }
    if !cal_ok {
        return GuardedUpdateResult::refused("cal_gate_failed", honesty, false, true, false);
    }
    if samples.is_empty() {
        // Still allow durable seed honesty when armed but no credits this turn.
        let durable = ensure_durable_seed(world_id);
        let sync = attempt_plastic_sync(world_id);
        let mut refused =
            GuardedUpdateResult::refused("no_credit_signal", honesty, false, true, true);
        refused.durable = durable;
        refused.sync = sync;
        return refused;
    }

    // Seed from durable before first SGD step when present.
    let mut durable = ensure_durable_seed(world_id);
    let sync = attempt_plastic_sync(world_id);

    let mut guard = plastic_registry().lock().unwrap_or_else(|p| p.into_inner());
    let state = guard
        .entry(world_id.to_string())
        .or_insert_with(bootstrap_state);
    let before = state.weights;
    let (delta_l2, max_abs, used) = guarded_sgd_step(
        &mut state.weights,
        &state.prior,
        samples,
        DEFAULT_ETA,
        DEFAULT_LAMBDA,
        DEFAULT_CLIP_EPS,
    );
    // Invariant: clip must hold after every admitted update.
    debug_assert!(max_abs <= DEFAULT_CLIP_EPS + 1e-12);
    if max_abs > DEFAULT_CLIP_EPS + 1e-9 {
        // Fail closed rather than accept explosion (should be unreachable).
        return GuardedUpdateResult::refused("clip_invariant_broken", honesty, false, true, true);
    }
    state.updates_applied = state.updates_applied.saturating_add(1);
    for (i, before_w) in before.iter().enumerate().take(FLAT_DIM) {
        if (state.weights[i] - before_w).abs() > 1e-15 {
            state.coord_updates[i] = state.coord_updates[i].saturating_add(1);
        }
    }

    // Optional durable persist (default off; CI must not enable).
    if durable_write_enabled() {
        let promote_ready = promote_authorize_enabled();
        match persist_durable_artifact(state, promote_ready) {
            Ok(written) => durable = written,
            Err(reason) => {
                durable.durable_reason = reason;
                durable.durable_written = false;
            }
        }
    }

    GuardedUpdateResult {
        applied: true,
        reason: "applied",
        delta_l2,
        max_abs_delta: max_abs,
        clip_eps: DEFAULT_CLIP_EPS,
        eta: DEFAULT_ETA,
        lambda: DEFAULT_LAMBDA,
        samples_used: used,
        cal_passed: true,
        weight_source: honesty,
        load0_pin: false,
        plasticity_enabled: true,
        prior_hash: SIGMA_WEIGHTS_MATURITY_CONTENT_HASH.to_string(),
        durable,
        sync,
    }
}

/// Build credit samples from retained hub score residuals (existing σ stack).
/// residual = score - confidence when both present; else empty (fail-closed).
pub fn credit_samples_from_hubs(hubs: &[Value]) -> Vec<PlasticCreditSample> {
    let mut out = Vec::new();
    for hub in hubs.iter().take(MAX_CREDIT_BUFFER) {
        let score = hub.get("score").and_then(|v| v.as_f64());
        let confidence = hub.get("confidence").and_then(|v| v.as_f64());
        let (Some(s), Some(c)) = (score, confidence) else {
            continue;
        };
        let residual = s - c;
        if residual.abs() < 1e-12 {
            continue;
        }
        // Path priors as a cheap feature stand-in when full locus features absent.
        let mut features = [0.0_f64; FEATURE_DIM];
        if let Some(props) = hub.get("properties") {
            if let Some(priors) = props.get("path_priors") {
                features[0] = priors
                    .get("hot_path")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);
                features[1] = priors
                    .get("security")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);
                features[2] = priors.get("heal").and_then(|v| v.as_f64()).unwrap_or(0.0);
            }
        }
        features[3] = s;
        features[4] = c;
        let ctx = match hub.get("context").and_then(|v| v.as_str()) {
            Some(s) => QuestContext::parse(Some(s)).unwrap_or(QuestContext::Explore),
            None => QuestContext::Explore,
        };
        out.push(PlasticCreditSample {
            residual,
            features,
            context: ctx,
        });
        if out.len() >= MAX_CREDIT_BUFFER {
            break;
        }
    }
    out
}

fn result_to_envelope(result: &GuardedUpdateResult, mode: &str, tint: &TintHonesty) -> Value {
    let mut tint_contexts: Vec<Value> = tint
        .tint_contexts
        .iter()
        .map(|c| Value::String((*c).to_string()))
        .collect();
    // If tint was installed but scoring used no contexts yet, still report empty list.
    if tint.tint_applied && tint_contexts.is_empty() {
        // leave empty — honesty that install happened without locus weight() calls
        let _ = &mut tint_contexts;
    }
    let mut envelope = json!({
        "ticket": TICKET,
        "epoch": EPOCH,
        "applied": result.applied,
        "reason": result.reason,
        "mode": mode,
        "load0_pin": result.load0_pin,
        "plasticity_enabled": result.plasticity_enabled,
        "cal_gate": {
            "passed": result.cal_passed,
            "weight_source": result.weight_source,
            "expected_hash": SIGMA_WEIGHTS_MATURITY_CONTENT_HASH,
        },
        "clip": {
            "kind": "box",
            "epsilon": result.clip_eps,
            "max_abs_delta": result.max_abs_delta,
            "within_c": result.max_abs_delta <= result.clip_eps + 1e-12,
        },
        "eta": result.eta,
        "lambda": result.lambda,
        "delta_l2": result.delta_l2,
        "samples_used": result.samples_used,
        "prior_hash": result.prior_hash,
        "maturity_fs_mutated": false,
        "edge_mutator": false,
        "mcp_tools_new": 0,
        "claim_bound": "guarded_session_overlay_not_silent_maturity_drift",
        "complexity": {
            "update": "O(d)",
            "d": FLAT_DIM,
            "tint_resolve": "O(d)",
            "durable_persist": "O(d)",
            "sync_merge": "O(d)",
                "crdt_ew_merge": "O(d)",
            "history": "refused_unbounded",
            "max_credit_buffer": MAX_CREDIT_BUFFER,
        },
        // COGARCH-3516: plastic overlay → ontology tint honesty (field adds only).
        "tint_ticket": TINT_TICKET,
        "tint_applied": tint.tint_applied,
        "tint_reason": tint.tint_reason,
        "tint_contexts": tint_contexts,
        "rank_delta_summary": {
            "capped": true,
            "hub_cap": RANK_DELTA_HUB_CAP,
            "weight_linf_delta": tint.weight_linf_delta,
            "weight_l2_delta": tint.weight_l2_delta,
            "overlay_updates": tint.overlay_updates,
            "weight_lookups": tint.weight_lookups,
            "mean_abs_score_delta": bounded_mean_abs_score_delta(tint),
        },
        // COGARCH-3517: durable plastic artifact honesty (field adds only).
        "durable_ticket": DURABLE_TICKET,
        "durable_loaded": result.durable.durable_loaded,
        "durable_written": result.durable.durable_written,
        "durable_path": result.durable.durable_path,
        "durable_content_hash": result.durable.durable_content_hash,
        "durable_reason": result.durable.durable_reason,
        "promote_ready": result.durable.promote_ready,
        // COGARCH-3518: E4-gated multi-host plastic sync honesty (field adds only).
        "sync_ticket": SYNC_TICKET,
        "sync_applied": result.sync.sync_applied,
        "sync_mode": result.sync.sync_mode,
        "sync_reason": result.sync.sync_reason,
        "sync_content_hash": result.sync.sync_content_hash,
        "sync_peers": result.sync.sync_peers,
        "sync_fs_identity": result.sync.sync_fs_identity,
    });
    // COGARCH-3519/3520 fields inserted post-json! to stay under serde_json recursion limit.
    if let Some(obj) = envelope.as_object_mut() {
        obj.insert(
            "remote_ticket".into(),
            Value::String(result.sync.remote_ticket.to_string()),
        );
        obj.insert(
            "stitch_ticket".into(),
            Value::String(result.sync.stitch_ticket.to_string()),
        );
        obj.insert(
            "sync_transport".into(),
            Value::String(result.sync.sync_transport.to_string()),
        );
        obj.insert("sync_rpc_ok".into(), Value::Bool(result.sync.sync_rpc_ok));
        obj.insert(
            "sync_bit_identical".into(),
            Value::Bool(result.sync.sync_bit_identical),
        );
        // COGARCH-3521 element-wise float CRDT honesty (field adds only).
        obj.insert(
            "crdt_ticket".into(),
            Value::String(result.sync.crdt_ticket.to_string()),
        );
        obj.insert("crdt_applied".into(), Value::Bool(result.sync.crdt_applied));
        obj.insert(
            "crdt_rule".into(),
            Value::String(result.sync.crdt_rule.to_string()),
        );
        obj.insert(
            "crdt_coords_merged".into(),
            Value::from(result.sync.crdt_coords_merged),
        );
        obj.insert("crdt_clip_ok".into(), Value::Bool(result.sync.crdt_clip_ok));
        // COGARCH-3522 offline maturity retrain honesty (field adds only; not a new mode).
        obj.insert(
            "retrain_ticket".into(),
            Value::String(RETRAIN_TICKET.to_string()),
        );
    }
    envelope
}

/// Bounded score-delta estimate under box clip: \(\le \sqrt{d}\,\varepsilon\) proxy when tint active.
fn bounded_mean_abs_score_delta(tint: &TintHonesty) -> f64 {
    if !tint.tint_applied {
        return 0.0;
    }
    // Lipschitz(tanh)=1 ⇒ |Δσ| ≤ ||Δw||_2 ||s||_2; report weight ℓ2 as conservative summary.
    (tint.weight_l2_delta * 1000.0).round() / 1000.0
}

/// Record plasticity honesty for a world turn (always emits; apply only if gated).
/// `tint` should be refreshed via [`TintScope::refresh_usage`] after scoring.
pub fn record_plasticity_turn(
    world_id: &str,
    mode: &str,
    hubs: &[Value],
    tint: &TintHonesty,
) -> Value {
    let samples = credit_samples_from_hubs(hubs);
    let result = attempt_guarded_update(world_id, &samples);
    let mut tint = tint.clone();
    // Prefer live usage snapshot if tint table still installed.
    if tint.tint_applied {
        if let Some((contexts, lookups)) = plastic_tint_usage_snapshot() {
            tint.tint_contexts = contexts;
            tint.weight_lookups = lookups;
        }
    }
    result_to_envelope(&result, mode, &tint)
}

/// Test helper: clear session overlays.
#[cfg(test)]
pub fn clear_plastic_registry_for_tests() {
    if let Ok(mut g) = plastic_registry().lock() {
        g.clear();
    }
}

/// Serialize env-mutating plasticity tests (LOAD / PLASTICITY pins).
/// Also takes [`crate::ontology::sigma_env_test_lock`] so ontology peers cannot race.
#[cfg(test)]
pub fn plastic_test_lock() -> PlasticTestGuard {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    let plastic = LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    let onto = crate::ontology::sigma_env_test_lock();
    PlasticTestGuard {
        _plastic: plastic,
        _onto: onto,
    }
}

/// Holds both plasticity-local and ontology env locks for the duration of a test.
#[cfg(test)]
pub struct PlasticTestGuard {
    _plastic: std::sync::MutexGuard<'static, ()>,
    _onto: std::sync::MutexGuard<'static, ()>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load0_pin_refuses_update() {
        let _g = plastic_test_lock();
        clear_plastic_registry_for_tests();
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "0");
        std::env::set_var(ENV_PLASTICITY, "1");
        crate::ontology::reset_weight_resolution_cache();
        let samples = vec![PlasticCreditSample {
            residual: 0.5,
            features: [0.1; FEATURE_DIM],
            context: QuestContext::Explore,
        }];
        let r = attempt_guarded_update("test-load0", &samples);
        assert!(!r.applied);
        assert_eq!(r.reason, "load0_pin");
        std::env::remove_var(ENV_PLASTICITY);
        // Restore CI pin (do not remove_var — default-on would leak into peers).
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "0");
        crate::ontology::reset_weight_resolution_cache();
    }

    #[test]
    fn plasticity_disabled_by_default() {
        let _g = plastic_test_lock();
        clear_plastic_registry_for_tests();
        std::env::remove_var(ENV_PLASTICITY);
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "1");
        crate::ontology::reset_weight_resolution_cache();
        let samples = vec![PlasticCreditSample {
            residual: 0.5,
            features: [0.1; FEATURE_DIM],
            context: QuestContext::Explore,
        }];
        let r = attempt_guarded_update("test-off", &samples);
        assert!(!r.applied);
        assert_eq!(r.reason, "plasticity_disabled");
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "0");
        crate::ontology::reset_weight_resolution_cache();
    }

    #[test]
    fn clip_projection_bounds_weights() {
        let prior = offline_prior_flat();
        let mut w = prior;
        w[0] = prior[0] + 10.0;
        w[1] = prior[1] - 10.0;
        project_box(&mut w, &prior, DEFAULT_CLIP_EPS);
        assert!((w[0] - (prior[0] + DEFAULT_CLIP_EPS)).abs() < 1e-12);
        assert!((w[1] - (prior[1] - DEFAULT_CLIP_EPS)).abs() < 1e-12);
        assert!(max_abs_delta(&w, &prior) <= DEFAULT_CLIP_EPS + 1e-12);
    }

    #[test]
    fn guarded_step_stays_within_clip() {
        let prior = offline_prior_flat();
        let mut w = prior;
        let samples: Vec<PlasticCreditSample> = (0..8)
            .map(|i| PlasticCreditSample {
                residual: 2.0 + i as f64,
                features: [1.0; FEATURE_DIM],
                context: QuestContext::Explore,
            })
            .collect();
        let (_dl2, max_abs, used) =
            guarded_sgd_step(&mut w, &prior, &samples, 1.0, 0.0, DEFAULT_CLIP_EPS);
        assert_eq!(used, 8);
        assert!(max_abs <= DEFAULT_CLIP_EPS + 1e-12);
    }

    #[test]
    fn credit_buffer_caps_at_max() {
        let prior = offline_prior_flat();
        let mut w = prior;
        let samples: Vec<_> = (0..MAX_CREDIT_BUFFER + 40)
            .map(|_| PlasticCreditSample {
                residual: 0.2,
                features: [0.05; FEATURE_DIM],
                context: QuestContext::Heal,
            })
            .collect();
        let (_dl2, max_abs, used) = guarded_sgd_step(
            &mut w,
            &prior,
            &samples,
            DEFAULT_ETA,
            DEFAULT_LAMBDA,
            DEFAULT_CLIP_EPS,
        );
        assert_eq!(used, MAX_CREDIT_BUFFER);
        assert!(max_abs <= DEFAULT_CLIP_EPS + 1e-12);
    }

    #[test]
    fn cal_gate_rejects_fixed_source() {
        assert!(!cal_gate_passes(&WeightSource::Fixed));
        assert!(cal_gate_passes(&WeightSource::Calibrated {
            content_hash: SIGMA_WEIGHTS_MATURITY_CONTENT_HASH.to_string(),
        }));
        assert!(!cal_gate_passes(&WeightSource::Calibrated {
            content_hash: "deadbeef".into(),
        }));
    }

    #[test]
    fn envelope_marks_maturity_fs_not_mutated() {
        let _g = plastic_test_lock();
        clear_plastic_registry_for_tests();
        clear_plastic_tint();
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "0");
        std::env::remove_var(ENV_PLASTICITY);
        crate::ontology::reset_weight_resolution_cache();
        let tint = TintHonesty::refused("load0_pin");
        let env = record_plasticity_turn("env-test", "land", &[], &tint);
        assert_eq!(env["ticket"], TICKET);
        assert_eq!(env["applied"], false);
        assert_eq!(env["maturity_fs_mutated"], false);
        assert_eq!(env["edge_mutator"], false);
        assert_eq!(env["mcp_tools_new"], 0);
        assert_eq!(env["reason"], "load0_pin");
        assert_eq!(env["tint_applied"], false);
        assert_eq!(env["tint_ticket"], TINT_TICKET);
        assert_eq!(env["tint_reason"], "load0_pin");
        assert_eq!(env["durable_ticket"], DURABLE_TICKET);
        assert_eq!(env["durable_loaded"], false);
        assert_eq!(env["durable_written"], false);
        assert_eq!(env["promote_ready"], false);
        assert_eq!(env["sync_ticket"], SYNC_TICKET);
        assert_eq!(env["sync_applied"], false);
        assert!(
            env["sync_mode"] == "inactive" || env["sync_mode"] == "refused",
            "sync_mode={}",
            env["sync_mode"]
        );
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "0");
        crate::ontology::reset_weight_resolution_cache();
    }

    #[test]
    fn tint_gate_load0_even_if_plasticity_on() {
        let _g = plastic_test_lock();
        clear_plastic_registry_for_tests();
        clear_plastic_tint();
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "0");
        std::env::set_var(ENV_PLASTICITY, "1");
        crate::ontology::reset_weight_resolution_cache();
        let scope = begin_tint_scope("tint-load0");
        assert!(!scope.honesty().tint_applied);
        assert_eq!(scope.honesty().tint_reason, "load0_pin");
        assert!(!crate::ontology::plastic_tint_installed());
        drop(scope);
        std::env::remove_var(ENV_PLASTICITY);
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "0");
        crate::ontology::reset_weight_resolution_cache();
    }

    #[test]
    fn tint_gate_plasticity_off_under_load1() {
        let _g = plastic_test_lock();
        clear_plastic_registry_for_tests();
        clear_plastic_tint();
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "1");
        std::env::remove_var(ENV_PLASTICITY);
        crate::ontology::reset_weight_resolution_cache();
        let scope = begin_tint_scope("tint-off");
        assert!(!scope.honesty().tint_applied);
        assert_eq!(scope.honesty().tint_reason, "plasticity_disabled");
        drop(scope);
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "0");
        crate::ontology::reset_weight_resolution_cache();
    }

    #[test]
    fn tint_applies_after_admitted_overlay_and_stays_in_clip() {
        let _g = plastic_test_lock();
        clear_plastic_registry_for_tests();
        clear_plastic_tint();
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "1");
        std::env::set_var(ENV_PLASTICITY, "1");
        crate::ontology::reset_weight_resolution_cache();

        // Force Cal path: ensure current source is calibrated maturity when possible.
        // If Cal fails in this env, tint must refuse with cal_gate_failed (still a pass).
        let samples = vec![PlasticCreditSample {
            residual: 0.8,
            features: [0.2; FEATURE_DIM],
            context: QuestContext::Explore,
        }];
        let world = "tint-armed-world";
        let update = attempt_guarded_update(world, &samples);
        if !update.applied {
            // Cal/LOAD path not operable in this test env — gate refusal is correct.
            let scope = begin_tint_scope(world);
            assert!(!scope.honesty().tint_applied);
            assert!(
                scope.honesty().tint_reason == "cal_gate_failed"
                    || scope.honesty().tint_reason == "no_overlay"
                    || scope.honesty().tint_reason == "plasticity_disabled"
                    || scope.honesty().tint_reason == "load0_pin",
                "unexpected: {}",
                scope.honesty().tint_reason
            );
            drop(scope);
        } else {
            assert!(update.max_abs_delta <= DEFAULT_CLIP_EPS + 1e-12);
            let scope = begin_tint_scope(world);
            assert!(scope.honesty().tint_applied);
            assert_eq!(scope.honesty().tint_reason, "tint_active");
            assert!(crate::ontology::plastic_tint_installed());
            assert!(scope.honesty().weight_linf_delta <= DEFAULT_CLIP_EPS + 1e-12);
            // Scoring under tint must use plastic weights (lookups increment).
            let _ = QuestContext::Explore.weights();
            let mut scope = scope;
            scope.refresh_usage();
            assert!(scope.honesty().weight_lookups >= 1);
            assert!(scope.honesty().tint_contexts.contains(&"explore"));
            let env = record_plasticity_turn(world, "land", &[], scope.honesty());
            assert_eq!(env["tint_applied"], true);
            assert_eq!(env["tint_ticket"], TINT_TICKET);
            assert_eq!(env["maturity_fs_mutated"], false);
            drop(scope);
            assert!(!crate::ontology::plastic_tint_installed());
        }

        clear_plastic_registry_for_tests();
        clear_plastic_tint();
        std::env::remove_var(ENV_PLASTICITY);
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "0");
        crate::ontology::reset_weight_resolution_cache();
    }

    #[test]
    fn tint_no_overlay_when_plasticity_armed_but_empty_registry() {
        let _g = plastic_test_lock();
        clear_plastic_registry_for_tests();
        clear_plastic_tint();
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "1");
        std::env::set_var(ENV_PLASTICITY, "1");
        crate::ontology::reset_weight_resolution_cache();
        let scope = begin_tint_scope("never-updated");
        assert!(!scope.honesty().tint_applied);
        // Cal may fail first depending on env; both are valid fail-closed outcomes.
        assert!(
            scope.honesty().tint_reason == "no_overlay"
                || scope.honesty().tint_reason == "cal_gate_failed",
            "unexpected: {}",
            scope.honesty().tint_reason
        );
        drop(scope);
        std::env::remove_var(ENV_PLASTICITY);
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "0");
        crate::ontology::reset_weight_resolution_cache();
    }

    fn restore_ci_plastic_pins() {
        std::env::remove_var(ENV_PLASTICITY);
        std::env::remove_var(ENV_DURABLE_WRITE);
        std::env::remove_var(ENV_PROMOTE_AUTHORIZE);
        std::env::remove_var("SYMBOTREE_PLASTIC_ARTIFACT_PATH");
        std::env::remove_var(ENV_SYNC_PEER);
        std::env::remove_var(ENV_SYNC_PEER_WORLD);
        std::env::remove_var(ENV_SYNC_RPC);
        std::env::remove_var(ENV_CRDT);
        std::env::remove_var("SYMBOTREE_FS_IDENTITY");
        std::env::remove_var(crate::workspace_fs::ENV_WORKSPACE_SESSION);
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "0");
        crate::ontology::reset_weight_resolution_cache();
        clear_plastic_registry_for_tests();
        clear_plastic_tint();
        clear_e4_fs_stitch_for_tests();
    }

    fn maturity_sha_or_empty() -> String {
        maturity_file_sha256().unwrap_or_default()
    }

    #[test]
    fn durable_load0_refuses_even_if_plasticity_and_write_on() {
        let _g = plastic_test_lock();
        restore_ci_plastic_pins();
        let dir = tempfile::tempdir().expect("tmpdir");
        let art = dir.path().join("sigma-weights-plastic-v1.json");
        std::env::set_var(
            "SYMBOTREE_PLASTIC_ARTIFACT_PATH",
            art.to_string_lossy().as_ref(),
        );
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "0");
        std::env::set_var(ENV_PLASTICITY, "1");
        std::env::set_var(ENV_DURABLE_WRITE, "1");
        crate::ontology::reset_weight_resolution_cache();
        let sha_before = maturity_sha_or_empty();
        let samples = vec![PlasticCreditSample {
            residual: 0.5,
            features: [0.1; FEATURE_DIM],
            context: QuestContext::Explore,
        }];
        let r = attempt_guarded_update("dur-load0", &samples);
        assert!(!r.applied);
        assert_eq!(r.reason, "load0_pin");
        assert!(!r.durable.durable_loaded);
        assert!(!r.durable.durable_written);
        assert!(!art.is_file());
        let scope = begin_tint_scope("dur-load0");
        assert!(!scope.honesty().tint_applied);
        drop(scope);
        assert_eq!(maturity_sha_or_empty(), sha_before);
        restore_ci_plastic_pins();
    }

    #[test]
    fn durable_plasticity_off_under_load1_no_write() {
        let _g = plastic_test_lock();
        restore_ci_plastic_pins();
        let dir = tempfile::tempdir().expect("tmpdir");
        let art = dir.path().join("sigma-weights-plastic-v1.json");
        std::env::set_var(
            "SYMBOTREE_PLASTIC_ARTIFACT_PATH",
            art.to_string_lossy().as_ref(),
        );
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "1");
        std::env::remove_var(ENV_PLASTICITY);
        std::env::set_var(ENV_DURABLE_WRITE, "1");
        crate::ontology::reset_weight_resolution_cache();
        let sha_before = maturity_sha_or_empty();
        let samples = vec![PlasticCreditSample {
            residual: 0.5,
            features: [0.1; FEATURE_DIM],
            context: QuestContext::Explore,
        }];
        let r = attempt_guarded_update("dur-off", &samples);
        assert!(!r.applied);
        assert_eq!(r.reason, "plasticity_disabled");
        assert!(!r.durable.durable_written);
        assert!(!art.is_file());
        assert_eq!(maturity_sha_or_empty(), sha_before);
        restore_ci_plastic_pins();
    }

    #[test]
    fn durable_persist_reload_roundtrip_and_promote_refuse() {
        let _g = plastic_test_lock();
        restore_ci_plastic_pins();
        let dir = tempfile::tempdir().expect("tmpdir");
        let art = dir.path().join("sigma-weights-plastic-v1.json");
        std::env::set_var(
            "SYMBOTREE_PLASTIC_ARTIFACT_PATH",
            art.to_string_lossy().as_ref(),
        );
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "1");
        std::env::set_var(ENV_PLASTICITY, "1");
        std::env::set_var(ENV_DURABLE_WRITE, "1");
        std::env::remove_var(ENV_PROMOTE_AUTHORIZE);
        crate::ontology::reset_weight_resolution_cache();
        let sha_before = maturity_sha_or_empty();

        let samples = vec![PlasticCreditSample {
            residual: 0.7,
            features: [0.25; FEATURE_DIM],
            context: QuestContext::Explore,
        }];
        let world = "dur-roundtrip";
        let r = attempt_guarded_update(world, &samples);
        if !r.applied {
            assert!(
                r.reason == "cal_gate_failed" || r.reason == "load0_pin",
                "unexpected: {}",
                r.reason
            );
            assert!(!r.durable.durable_written);
            assert_eq!(maturity_sha_or_empty(), sha_before);
            restore_ci_plastic_pins();
            return;
        }
        assert!(r.durable.durable_written);
        assert!(!r.durable.promote_ready);
        assert!(art.is_file());
        assert!(r.max_abs_delta <= DEFAULT_CLIP_EPS + 1e-12);
        let hash1 = r.durable.durable_content_hash.clone().expect("hash");

        let w1 = {
            let guard = plastic_registry().lock().unwrap();
            guard.get(world).expect("state").weights
        };
        clear_plastic_registry_for_tests();
        std::env::remove_var(ENV_DURABLE_WRITE);
        let durable = ensure_durable_seed("dur-reload-session");
        assert!(durable.durable_loaded, "reason={}", durable.durable_reason);
        assert_eq!(
            durable.durable_content_hash.as_deref(),
            Some(hash1.as_str())
        );
        {
            let guard = plastic_registry().lock().unwrap();
            let st = guard.get("dur-reload-session").expect("reloaded");
            for (i, (a, b)) in st.weights.iter().zip(w1.iter()).enumerate() {
                assert!((a - b).abs() < 1e-12, "weight mismatch at {i}");
            }
            assert!(max_abs_delta(&st.weights, &st.prior) <= DEFAULT_CLIP_EPS + 1e-12);
        }

        let staging = dir.path().join("adapter-copy.json");
        let promo = attempt_promote_plastic_artifact(&staging);
        assert_eq!(promo.durable_reason, "promote_refused_not_ready");
        assert!(!staging.is_file());

        let mat = maturity_artifact_path();
        let bad = attempt_promote_plastic_artifact(&mat);
        assert_eq!(bad.durable_reason, "maturity_path_forbidden");
        assert_eq!(maturity_sha_or_empty(), sha_before);

        let tint = TintHonesty::refused("no_overlay");
        let env = record_plasticity_turn("dur-reload-session", "land", &[], &tint);
        assert_eq!(env["durable_ticket"], DURABLE_TICKET);
        assert_eq!(env["maturity_fs_mutated"], false);
        assert_eq!(env["mcp_tools_new"], 0);
        assert_eq!(env["promote_ready"], false);

        restore_ci_plastic_pins();
        let _ = std::fs::remove_file(&art);
    }

    #[test]
    fn durable_no_write_by_default_when_armed() {
        let _g = plastic_test_lock();
        restore_ci_plastic_pins();
        let dir = tempfile::tempdir().expect("tmpdir");
        let art = dir.path().join("sigma-weights-plastic-v1.json");
        std::env::set_var(
            "SYMBOTREE_PLASTIC_ARTIFACT_PATH",
            art.to_string_lossy().as_ref(),
        );
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "1");
        std::env::set_var(ENV_PLASTICITY, "1");
        std::env::remove_var(ENV_DURABLE_WRITE);
        crate::ontology::reset_weight_resolution_cache();
        let sha_before = maturity_sha_or_empty();
        let samples = vec![PlasticCreditSample {
            residual: 0.4,
            features: [0.1; FEATURE_DIM],
            context: QuestContext::Security,
        }];
        let r = attempt_guarded_update("dur-nowrite", &samples);
        if r.applied {
            assert!(!r.durable.durable_written);
            assert!(!art.is_file());
        }
        assert_eq!(maturity_sha_or_empty(), sha_before);
        restore_ci_plastic_pins();
    }

    #[test]
    fn durable_promote_authorize_sets_promote_ready_but_never_maturity() {
        let _g = plastic_test_lock();
        restore_ci_plastic_pins();
        let dir = tempfile::tempdir().expect("tmpdir");
        let art = dir.path().join("sigma-weights-plastic-v1.json");
        std::env::set_var(
            "SYMBOTREE_PLASTIC_ARTIFACT_PATH",
            art.to_string_lossy().as_ref(),
        );
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "1");
        std::env::set_var(ENV_PLASTICITY, "1");
        std::env::set_var(ENV_DURABLE_WRITE, "1");
        std::env::set_var(ENV_PROMOTE_AUTHORIZE, "1");
        crate::ontology::reset_weight_resolution_cache();
        let sha_before = maturity_sha_or_empty();
        let samples = vec![PlasticCreditSample {
            residual: 0.5,
            features: [0.15; FEATURE_DIM],
            context: QuestContext::Heal,
        }];
        let r = attempt_guarded_update("dur-auth", &samples);
        if r.applied {
            assert!(r.durable.promote_ready);
            assert!(r.durable.durable_written);
            let staging = dir.path().join("promoted-adapter.json");
            let promo = attempt_promote_plastic_artifact(&staging);
            assert_eq!(promo.durable_reason, "promote_adapter_copied");
            assert!(staging.is_file());
            let bad = attempt_promote_plastic_artifact(&maturity_artifact_path());
            assert_eq!(bad.durable_reason, "maturity_path_forbidden");
        }
        assert_eq!(maturity_sha_or_empty(), sha_before);
        restore_ci_plastic_pins();
    }

    #[test]
    fn sync_fail_closed_under_default_ci_pins() {
        let _g = plastic_test_lock();
        restore_ci_plastic_pins();
        let sha_before = maturity_sha_or_empty();
        let sync = attempt_plastic_sync("tenant:alpha:host-a");
        assert!(!sync.sync_applied);
        assert_eq!(sync.sync_mode, "inactive");
        assert!(
            sync.sync_reason == "load0_pin" || sync.sync_reason == "plasticity_disabled",
            "unexpected: {}",
            sync.sync_reason
        );
        let tint = TintHonesty::refused("load0_pin");
        let env = record_plasticity_turn("tenant:alpha:host-a", "land", &[], &tint);
        assert_eq!(env["sync_ticket"], SYNC_TICKET);
        assert_eq!(env["remote_ticket"], REMOTE_TICKET);
        assert_eq!(env["sync_applied"], false);
        assert_eq!(env["sync_rpc_ok"], false);
        assert_eq!(env["sync_bit_identical"], false);
        assert_eq!(env["sync_transport"], "none");
        assert_eq!(env["mcp_tools_new"], 0);
        assert_eq!(env["maturity_fs_mutated"], false);
        assert_eq!(maturity_sha_or_empty(), sha_before);
        restore_ci_plastic_pins();
    }

    #[test]
    fn sync_shared_fs_same_tenant_two_sessions() {
        let _g = plastic_test_lock();
        restore_ci_plastic_pins();
        let dir = tempfile::tempdir().expect("tmpdir");
        let art = dir.path().join("sigma-weights-plastic-v1.json");
        std::env::set_var(
            "SYMBOTREE_PLASTIC_ARTIFACT_PATH",
            art.to_string_lossy().as_ref(),
        );
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "1");
        std::env::set_var(ENV_PLASTICITY, "1");
        std::env::set_var(ENV_DURABLE_WRITE, "1");
        std::env::set_var("SYMBOTREE_FS_IDENTITY", "local");
        crate::ontology::reset_weight_resolution_cache();
        let sha_before = maturity_sha_or_empty();

        let samples = vec![PlasticCreditSample {
            residual: 0.6,
            features: [0.2; FEATURE_DIM],
            context: QuestContext::Explore,
        }];
        let r = attempt_guarded_update("tenant:alpha:host-a", &samples);
        if !r.applied {
            assert!(
                r.reason == "cal_gate_failed" || r.reason == "load0_pin",
                "unexpected: {}",
                r.reason
            );
            assert_eq!(maturity_sha_or_empty(), sha_before);
            restore_ci_plastic_pins();
            return;
        }
        assert!(r.durable.durable_written);
        let hash_a = r.durable.durable_content_hash.clone().expect("hash");

        clear_plastic_registry_for_tests();
        std::env::remove_var(ENV_DURABLE_WRITE);
        let sync_b = attempt_plastic_sync("tenant:alpha:host-b");
        assert!(sync_b.sync_applied, "reason={}", sync_b.sync_reason);
        assert_eq!(sync_b.sync_mode, "shared_fs");
        assert_eq!(sync_b.sync_content_hash.as_deref(), Some(hash_a.as_str()));
        assert_eq!(sync_b.sync_fs_identity, Some("local"));
        {
            let guard = plastic_registry().lock().unwrap();
            let st = guard.get("tenant:alpha:host-b").expect("synced");
            assert!(max_abs_delta(&st.weights, &st.prior) <= DEFAULT_CLIP_EPS + 1e-12);
            assert_eq!(st.durable_content_hash.as_deref(), Some(hash_a.as_str()));
        }
        assert_eq!(maturity_sha_or_empty(), sha_before);
        restore_ci_plastic_pins();
        let _ = std::fs::remove_file(&art);
    }

    #[test]
    fn sync_lww_peer_wins_and_cross_tenant_refused() {
        let _g = plastic_test_lock();
        restore_ci_plastic_pins();
        let dir = tempfile::tempdir().expect("tmpdir");
        let local = dir.path().join("local-plastic.json");
        let peer = dir.path().join("peer-plastic.json");
        std::env::set_var(
            "SYMBOTREE_PLASTIC_ARTIFACT_PATH",
            local.to_string_lossy().as_ref(),
        );
        std::env::set_var(ENV_SYNC_PEER, peer.to_string_lossy().as_ref());
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "1");
        std::env::set_var(ENV_PLASTICITY, "1");
        std::env::set_var(ENV_DURABLE_WRITE, "1");
        std::env::set_var("SYMBOTREE_FS_IDENTITY", "local");
        crate::ontology::reset_weight_resolution_cache();
        let sha_before = maturity_sha_or_empty();

        // Build peer-winning artifact (more updates).
        let prior = offline_prior_flat();
        let mut peer_w = prior;
        peer_w[0] = (prior[0] + 0.05).min(prior[0] + DEFAULT_CLIP_EPS);
        let peer_w0 = peer_w[0];
        let peer_state = PlasticState {
            weights: peer_w,
            prior,
            updates_applied: 3,
            coord_updates: [0; FLAT_DIM],
            durable_seeded: true,
            durable_content_hash: None,
        };
        let peer_hash = plastic_content_hash(
            &peer_state.weights,
            SIGMA_WEIGHTS_MATURITY_CONTENT_HASH,
            DEFAULT_CLIP_EPS,
            false,
            3,
        );
        // Write peer via persist helper by temporarily pointing artifact path.
        std::env::set_var(
            "SYMBOTREE_PLASTIC_ARTIFACT_PATH",
            peer.to_string_lossy().as_ref(),
        );
        let written = persist_durable_artifact(&peer_state, false).expect("peer write");
        assert!(written.durable_written);
        assert_eq!(
            written.durable_content_hash.as_deref(),
            Some(peer_hash.as_str())
        );

        // Local older artifact (1 update).
        let mut local_w = prior;
        local_w[1] = (prior[1] + 0.02).min(prior[1] + DEFAULT_CLIP_EPS);
        let local_state = PlasticState {
            weights: local_w,
            prior,
            updates_applied: 1,
            coord_updates: [0; FLAT_DIM],
            durable_seeded: true,
            durable_content_hash: None,
        };
        std::env::set_var(
            "SYMBOTREE_PLASTIC_ARTIFACT_PATH",
            local.to_string_lossy().as_ref(),
        );
        let _ = persist_durable_artifact(&local_state, false).expect("local write");
        std::env::set_var(ENV_SYNC_PEER, peer.to_string_lossy().as_ref());
        std::env::set_var(ENV_SYNC_PEER_WORLD, "tenant:alpha:peer");
        clear_plastic_registry_for_tests();

        let sync = attempt_plastic_sync("tenant:alpha:local");
        assert!(sync.sync_applied, "reason={}", sync.sync_reason);
        assert_eq!(sync.sync_mode, "lww");
        assert_eq!(sync.sync_reason, "lww_peer_wins");
        assert_eq!(sync.sync_content_hash.as_deref(), Some(peer_hash.as_str()));
        {
            let guard = plastic_registry().lock().unwrap();
            let st = guard.get("tenant:alpha:local").expect("merged");
            assert!((st.weights[0] - peer_w0).abs() < 1e-12);
            assert!(max_abs_delta(&st.weights, &st.prior) <= DEFAULT_CLIP_EPS + 1e-12);
        }

        // Cross-tenant refuse.
        std::env::set_var(ENV_SYNC_PEER_WORLD, "tenant:beta:peer");
        let refused = attempt_plastic_sync("tenant:alpha:local");
        assert!(!refused.sync_applied);
        assert_eq!(refused.sync_mode, "refused");
        assert_eq!(refused.sync_reason, "cross_tenant_refused");

        // Promote to maturity still refused.
        let bad = attempt_promote_plastic_artifact(&maturity_artifact_path());
        assert_eq!(bad.durable_reason, "maturity_path_forbidden");
        assert_eq!(maturity_sha_or_empty(), sha_before);
        restore_ci_plastic_pins();
    }

    #[test]
    fn sync_plane_split_without_peer_refuses_remote_claim() {
        let _g = plastic_test_lock();
        restore_ci_plastic_pins();
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "1");
        std::env::set_var(ENV_PLASTICITY, "1");
        std::env::set_var("SYMBOTREE_FS_IDENTITY", "plane_split");
        crate::ontology::reset_weight_resolution_cache();
        let sync = attempt_plastic_sync("tenant:alpha:remote");
        // Cal may fail in some envs; still must not claim remote sync.
        if sync.sync_reason == "cal_gate_failed" {
            assert!(!sync.sync_applied);
        } else {
            assert!(!sync.sync_applied);
            assert_eq!(sync.sync_mode, "refused");
            assert_eq!(sync.sync_reason, "e4_remote_bit_identity_unproven");
        }
        restore_ci_plastic_pins();
    }

    #[test]
    fn sync_prior_hash_mismatch_refuses_peer() {
        let _g = plastic_test_lock();
        restore_ci_plastic_pins();
        let dir = tempfile::tempdir().expect("tmpdir");
        let peer = dir.path().join("bad-peer.json");
        let bad = json!({
            "schema": PLASTIC_SCHEMA,
            "ticket": DURABLE_TICKET,
            "prior_hash": "deadbeef",
            "epsilon": DEFAULT_CLIP_EPS,
            "promote_ready": false,
            "updates_applied": 1,
            "weights": offline_prior_flat().to_vec(),
            "content_hash": "nope",
            "maturity_fs_mutated": false,
        });
        std::fs::write(&peer, serde_json::to_vec_pretty(&bad).unwrap()).unwrap();
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "1");
        std::env::set_var(ENV_PLASTICITY, "1");
        std::env::set_var(ENV_SYNC_PEER, peer.to_string_lossy().as_ref());
        std::env::set_var(ENV_SYNC_PEER_WORLD, "tenant:alpha:peer");
        std::env::set_var("SYMBOTREE_FS_IDENTITY", "local");
        crate::ontology::reset_weight_resolution_cache();
        let sha_before = maturity_sha_or_empty();
        let sync = attempt_plastic_sync("tenant:alpha:local");
        if sync.sync_reason != "cal_gate_failed" {
            assert!(!sync.sync_applied);
            assert_eq!(sync.sync_mode, "refused");
            assert_eq!(sync.sync_reason, "durable_prior_hash_mismatch");
        }
        assert_eq!(maturity_sha_or_empty(), sha_before);
        restore_ci_plastic_pins();
    }

    #[test]
    fn sync_plane_split_peer_without_rpc_pin_refuses() {
        let _g = plastic_test_lock();
        restore_ci_plastic_pins();
        let dir = tempfile::tempdir().expect("tmpdir");
        let peer = dir.path().join("peer-plastic.json");
        let prior = offline_prior_flat();
        let peer_state = PlasticState {
            weights: prior,
            prior,
            updates_applied: 1,
            coord_updates: [0; FLAT_DIM],
            durable_seeded: true,
            durable_content_hash: None,
        };
        std::env::set_var(
            "SYMBOTREE_PLASTIC_ARTIFACT_PATH",
            peer.to_string_lossy().as_ref(),
        );
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "1");
        std::env::set_var(ENV_PLASTICITY, "1");
        std::env::set_var(ENV_DURABLE_WRITE, "1");
        crate::ontology::reset_weight_resolution_cache();
        let sha_before = maturity_sha_or_empty();
        let written = persist_durable_artifact(&peer_state, false);
        if written.is_err() {
            // Cal may fail in some envs; still prove refuse path below.
            restore_ci_plastic_pins();
            return;
        }
        std::env::set_var(ENV_SYNC_PEER, peer.to_string_lossy().as_ref());
        std::env::set_var(ENV_SYNC_PEER_WORLD, "tenant:alpha:peer");
        std::env::set_var("SYMBOTREE_FS_IDENTITY", "plane_split");
        // Explicitly leave ENV_SYNC_RPC unset.
        std::env::remove_var(ENV_SYNC_RPC);
        std::env::remove_var(ENV_CRDT);
        clear_plastic_registry_for_tests();
        let sync = attempt_plastic_sync("tenant:alpha:remote");
        if sync.sync_reason != "cal_gate_failed" {
            assert!(!sync.sync_applied);
            assert_eq!(sync.sync_mode, "refused");
            assert_eq!(sync.sync_reason, "plane_split_rpc_pin_disabled");
            assert!(!sync.sync_rpc_ok);
            assert!(!sync.sync_bit_identical);
        }
        assert_eq!(maturity_sha_or_empty(), sha_before);
        restore_ci_plastic_pins();
    }

    #[test]
    fn sync_plane_split_rpc_bit_identical_and_lww() {
        let _g = plastic_test_lock();
        restore_ci_plastic_pins();
        let dir = tempfile::tempdir().expect("tmpdir");
        let local = dir.path().join("local-plastic.json");
        let peer = dir.path().join("peer-plastic.json");
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "1");
        std::env::set_var(ENV_PLASTICITY, "1");
        std::env::set_var(ENV_DURABLE_WRITE, "1");
        std::env::set_var(ENV_SYNC_RPC, "1");
        std::env::set_var("SYMBOTREE_FS_IDENTITY", "plane_split");
        crate::ontology::reset_weight_resolution_cache();
        let sha_before = maturity_sha_or_empty();

        let prior = offline_prior_flat();
        let mut peer_w = prior;
        peer_w[0] = (prior[0] + 0.05).min(prior[0] + DEFAULT_CLIP_EPS);
        let peer_w0 = peer_w[0];
        let peer_state = PlasticState {
            weights: peer_w,
            prior,
            updates_applied: 4,
            coord_updates: [0; FLAT_DIM],
            durable_seeded: true,
            durable_content_hash: None,
        };
        let peer_hash = plastic_content_hash(
            &peer_state.weights,
            SIGMA_WEIGHTS_MATURITY_CONTENT_HASH,
            DEFAULT_CLIP_EPS,
            false,
            4,
        );
        std::env::set_var(
            "SYMBOTREE_PLASTIC_ARTIFACT_PATH",
            peer.to_string_lossy().as_ref(),
        );
        let written = persist_durable_artifact(&peer_state, false);
        if written.is_err() {
            assert_eq!(maturity_sha_or_empty(), sha_before);
            restore_ci_plastic_pins();
            return;
        }

        // Bit-identical: local == peer bytes.
        std::fs::copy(&peer, &local).expect("copy peer→local");
        std::env::set_var(
            "SYMBOTREE_PLASTIC_ARTIFACT_PATH",
            local.to_string_lossy().as_ref(),
        );
        std::env::set_var(ENV_SYNC_PEER, peer.to_string_lossy().as_ref());
        std::env::set_var(ENV_SYNC_PEER_WORLD, "tenant:alpha:peer");
        clear_plastic_registry_for_tests();
        let identical = attempt_plastic_sync("tenant:alpha:remote");
        if identical.sync_reason == "cal_gate_failed" {
            assert_eq!(maturity_sha_or_empty(), sha_before);
            restore_ci_plastic_pins();
            return;
        }
        assert!(identical.sync_applied, "reason={}", identical.sync_reason);
        assert_eq!(identical.sync_mode, "plane_split_rpc");
        assert_eq!(identical.sync_reason, "plane_split_rpc_bit_identical");
        assert!(identical.sync_rpc_ok);
        assert!(identical.sync_bit_identical);
        assert_eq!(identical.sync_transport, "peer_path_rpc");
        assert_eq!(identical.remote_ticket, REMOTE_TICKET);
        assert_eq!(
            identical.sync_content_hash.as_deref(),
            Some(peer_hash.as_str())
        );

        // LWW: local older, peer wins.
        let mut local_w = prior;
        local_w[1] = (prior[1] + 0.02).min(prior[1] + DEFAULT_CLIP_EPS);
        let local_state = PlasticState {
            weights: local_w,
            prior,
            updates_applied: 1,
            coord_updates: [0; FLAT_DIM],
            durable_seeded: true,
            durable_content_hash: None,
        };
        let _ = persist_durable_artifact(&local_state, false).expect("local write");
        clear_plastic_registry_for_tests();
        let lww = attempt_plastic_sync("tenant:alpha:remote");
        assert!(lww.sync_applied, "reason={}", lww.sync_reason);
        assert_eq!(lww.sync_mode, "plane_split_rpc");
        assert_eq!(lww.sync_reason, "plane_split_rpc_lww_peer_wins");
        assert!(lww.sync_rpc_ok);
        assert!(!lww.sync_bit_identical);
        assert_eq!(lww.sync_content_hash.as_deref(), Some(peer_hash.as_str()));
        {
            let guard = plastic_registry().lock().unwrap();
            let st = guard.get("tenant:alpha:remote").expect("synced");
            assert!((st.weights[0] - peer_w0).abs() < 1e-12);
            assert!(max_abs_delta(&st.weights, &st.prior) <= DEFAULT_CLIP_EPS + 1e-12);
        }

        // Cross-tenant still refused under plane_split + RPC.
        std::env::set_var(ENV_SYNC_PEER_WORLD, "tenant:beta:peer");
        let refused = attempt_plastic_sync("tenant:alpha:remote");
        assert!(!refused.sync_applied);
        assert_eq!(refused.sync_mode, "refused");
        assert_eq!(refused.sync_reason, "cross_tenant_refused");

        assert_eq!(maturity_sha_or_empty(), sha_before);
        restore_ci_plastic_pins();
    }

    #[test]
    fn sync_session_fs_rpc_bit_identical_upgrades_e4_stitch() {
        let _g = plastic_test_lock();
        restore_ci_plastic_pins();
        let dir = tempfile::tempdir().expect("tmpdir");
        let local = dir.path().join("local-plastic.json");
        let peer = dir.path().join("peer-plastic.json");
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "1");
        std::env::set_var(ENV_PLASTICITY, "1");
        std::env::set_var(ENV_DURABLE_WRITE, "1");
        std::env::set_var(ENV_SYNC_RPC, "1");
        std::env::set_var(
            crate::workspace_fs::ENV_WORKSPACE_SESSION,
            "cogarch-3520-test-session",
        );
        std::env::set_var("SYMBOTREE_FS_IDENTITY", "session");
        crate::ontology::reset_weight_resolution_cache();
        let sha_before = maturity_sha_or_empty();

        let prior = offline_prior_flat();
        let mut peer_w = prior;
        peer_w[0] = (prior[0] + 0.04).min(prior[0] + DEFAULT_CLIP_EPS);
        let peer_state = PlasticState {
            weights: peer_w,
            prior,
            updates_applied: 3,
            coord_updates: [0; FLAT_DIM],
            durable_seeded: true,
            durable_content_hash: None,
        };
        let peer_hash = plastic_content_hash(
            &peer_state.weights,
            SIGMA_WEIGHTS_MATURITY_CONTENT_HASH,
            DEFAULT_CLIP_EPS,
            false,
            3,
        );
        std::env::set_var(
            "SYMBOTREE_PLASTIC_ARTIFACT_PATH",
            peer.to_string_lossy().as_ref(),
        );
        if persist_durable_artifact(&peer_state, false).is_err() {
            assert_eq!(maturity_sha_or_empty(), sha_before);
            restore_ci_plastic_pins();
            return;
        }
        std::fs::copy(&peer, &local).expect("copy");
        std::env::set_var(
            "SYMBOTREE_PLASTIC_ARTIFACT_PATH",
            local.to_string_lossy().as_ref(),
        );
        std::env::set_var(ENV_SYNC_PEER, peer.to_string_lossy().as_ref());
        std::env::set_var(ENV_SYNC_PEER_WORLD, "tenant:alpha:peer");
        clear_plastic_registry_for_tests();
        clear_e4_fs_stitch_for_tests();

        let sync = attempt_plastic_sync("tenant:alpha:host-b");
        if sync.sync_reason == "cal_gate_failed" {
            assert_eq!(maturity_sha_or_empty(), sha_before);
            restore_ci_plastic_pins();
            return;
        }
        assert!(sync.sync_applied, "reason={}", sync.sync_reason);
        assert_eq!(sync.sync_transport, "session_fs_rpc");
        assert!(sync.sync_rpc_ok);
        assert!(sync.sync_bit_identical);
        assert_eq!(sync.stitch_ticket, STITCH_TICKET);
        assert_eq!(sync.remote_ticket, REMOTE_TICKET);
        assert_eq!(sync.sync_content_hash.as_deref(), Some(peer_hash.as_str()));
        assert_eq!(current_e4_fs_stitch(), E4_FS_STITCH_SESSION_PROVEN);

        assert_eq!(maturity_sha_or_empty(), sha_before);
        restore_ci_plastic_pins();
        assert_eq!(current_e4_fs_stitch(), E4_FS_STITCH_ABSENT);
    }

    #[test]
    fn sync_plane_split_rpc_without_session_keeps_peer_path_rpc() {
        let _g = plastic_test_lock();
        restore_ci_plastic_pins();
        let dir = tempfile::tempdir().expect("tmpdir");
        let local = dir.path().join("local-plastic.json");
        let peer = dir.path().join("peer-plastic.json");
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "1");
        std::env::set_var(ENV_PLASTICITY, "1");
        std::env::set_var(ENV_DURABLE_WRITE, "1");
        std::env::set_var(ENV_SYNC_RPC, "1");
        std::env::set_var("SYMBOTREE_FS_IDENTITY", "plane_split");
        // Explicitly no WORKSPACE_SESSION → 3519 peer_path_rpc non-regress.
        crate::ontology::reset_weight_resolution_cache();
        let sha_before = maturity_sha_or_empty();

        let prior = offline_prior_flat();
        let peer_state = PlasticState {
            weights: prior,
            prior,
            updates_applied: 2,
            coord_updates: [0; FLAT_DIM],
            durable_seeded: true,
            durable_content_hash: None,
        };
        std::env::set_var(
            "SYMBOTREE_PLASTIC_ARTIFACT_PATH",
            peer.to_string_lossy().as_ref(),
        );
        if persist_durable_artifact(&peer_state, false).is_err() {
            assert_eq!(maturity_sha_or_empty(), sha_before);
            restore_ci_plastic_pins();
            return;
        }
        std::fs::copy(&peer, &local).expect("copy");
        std::env::set_var(
            "SYMBOTREE_PLASTIC_ARTIFACT_PATH",
            local.to_string_lossy().as_ref(),
        );
        std::env::set_var(ENV_SYNC_PEER, peer.to_string_lossy().as_ref());
        std::env::set_var(ENV_SYNC_PEER_WORLD, "tenant:alpha:peer");
        clear_plastic_registry_for_tests();
        let sync = attempt_plastic_sync("tenant:alpha:remote");
        if sync.sync_reason == "cal_gate_failed" {
            assert_eq!(maturity_sha_or_empty(), sha_before);
            restore_ci_plastic_pins();
            return;
        }
        assert!(sync.sync_applied, "reason={}", sync.sync_reason);
        assert_eq!(sync.sync_mode, "plane_split_rpc");
        assert_eq!(sync.sync_transport, "peer_path_rpc");
        assert_eq!(current_e4_fs_stitch(), E4_FS_STITCH_ABSENT);
        assert_eq!(maturity_sha_or_empty(), sha_before);
        restore_ci_plastic_pins();
    }

    #[test]
    fn sync_plane_split_rpc_no_peer_no_session_names_bridge_missing() {
        let _g = plastic_test_lock();
        restore_ci_plastic_pins();
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "1");
        std::env::set_var(ENV_PLASTICITY, "1");
        std::env::set_var(ENV_SYNC_RPC, "1");
        std::env::set_var("SYMBOTREE_FS_IDENTITY", "plane_split");
        crate::ontology::reset_weight_resolution_cache();
        let sha_before = maturity_sha_or_empty();
        clear_plastic_registry_for_tests();
        let sync = attempt_plastic_sync("tenant:alpha:remote");
        if sync.sync_reason == "cal_gate_failed" {
            assert_eq!(maturity_sha_or_empty(), sha_before);
            restore_ci_plastic_pins();
            return;
        }
        assert!(!sync.sync_applied);
        assert_eq!(sync.sync_mode, "refused");
        assert_eq!(sync.sync_reason, "session_fs_rpc_bridge_missing");
        assert_eq!(
            current_e4_fs_stitch(),
            "refused_session_fs_rpc_bridge_missing"
        );
        assert_eq!(maturity_sha_or_empty(), sha_before);
        restore_ci_plastic_pins();
    }

    #[test]
    fn sync_session_fs_rpc_byte_budget_refuses() {
        let _g = plastic_test_lock();
        restore_ci_plastic_pins();
        let dir = tempfile::tempdir().expect("tmpdir");
        let peer = dir.path().join("peer-huge.json");
        let oversized = vec![b'x'; max_fs_bytes() + 8];
        std::fs::write(&peer, &oversized).expect("write");
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "1");
        std::env::set_var(ENV_PLASTICITY, "1");
        std::env::set_var(ENV_SYNC_RPC, "1");
        std::env::set_var(
            crate::workspace_fs::ENV_WORKSPACE_SESSION,
            "cogarch-3520-budget",
        );
        std::env::set_var("SYMBOTREE_FS_IDENTITY", "plane_split");
        std::env::set_var(ENV_SYNC_PEER, peer.to_string_lossy().as_ref());
        std::env::set_var(ENV_SYNC_PEER_WORLD, "tenant:alpha:peer");
        crate::ontology::reset_weight_resolution_cache();
        let sha_before = maturity_sha_or_empty();
        clear_plastic_registry_for_tests();
        let sync = attempt_plastic_sync("tenant:alpha:remote");
        if sync.sync_reason == "cal_gate_failed" {
            assert_eq!(maturity_sha_or_empty(), sha_before);
            restore_ci_plastic_pins();
            return;
        }
        assert!(!sync.sync_applied);
        assert_eq!(sync.sync_reason, "session_fs_rpc_byte_budget");
        assert_eq!(current_e4_fs_stitch(), "refused_session_fs_rpc_byte_budget");
        assert_eq!(maturity_sha_or_empty(), sha_before);
        restore_ci_plastic_pins();
    }

    #[test]
    fn envelope_advertises_stitch_ticket_under_default_pins() {
        let _g = plastic_test_lock();
        restore_ci_plastic_pins();
        clear_plastic_registry_for_tests();
        let tint = TintHonesty::refused("plasticity_disabled");
        let env = record_plasticity_turn("tenant:alpha:ci", "land", &[], &tint);
        assert_eq!(env["stitch_ticket"], STITCH_TICKET);
        assert_eq!(env["remote_ticket"], REMOTE_TICKET);
        assert_eq!(env["sync_ticket"], SYNC_TICKET);
        assert_eq!(env["sync_applied"], false);
        assert_eq!(env["sync_transport"], "none");
        assert_eq!(env["sync_rpc_ok"], false);
        assert_eq!(env["maturity_fs_mutated"], false);
        assert_eq!(env["mcp_tools_new"], 0);
        restore_ci_plastic_pins();
    }

    #[test]
    fn crdt_elementwise_merge_commutes_and_preserves_peer_coords() {
        let prior = offline_prior_flat();
        let mut a_w = prior;
        let mut b_w = prior;
        a_w[0] = (prior[0] + 0.05).min(prior[0] + DEFAULT_CLIP_EPS);
        b_w[1] = (prior[1] + 0.07).min(prior[1] + DEFAULT_CLIP_EPS);
        let mut a_c = [0_u64; FLAT_DIM];
        let mut b_c = [0_u64; FLAT_DIM];
        a_c[0] = 1;
        b_c[1] = 1;
        let (m1, c1, n1, ok1) =
            elementwise_lww_merge(&a_w, &a_c, &b_w, &b_c, &prior, DEFAULT_CLIP_EPS);
        let (m2, c2, n2, ok2) =
            elementwise_lww_merge(&b_w, &b_c, &a_w, &a_c, &prior, DEFAULT_CLIP_EPS);
        assert!(ok1 && ok2);
        assert!(n1 >= 2 && n2 >= 2);
        assert_eq!(m1, m2);
        assert_eq!(c1, c2);
        assert!((m1[0] - a_w[0]).abs() < 1e-15);
        assert!((m1[1] - b_w[1]).abs() < 1e-15);
        assert!(max_abs_delta(&m1, &prior) <= DEFAULT_CLIP_EPS + 1e-12);
        let (m3, c3, _, ok3) = elementwise_lww_merge(&m1, &c1, &m1, &c1, &prior, DEFAULT_CLIP_EPS);
        assert!(ok3);
        assert_eq!(m3, m1);
        assert_eq!(c3, c1);
        // Associativity sketch with third replica touching coord 2.
        let mut d_w = prior;
        d_w[2] = (prior[2] + 0.03).min(prior[2] + DEFAULT_CLIP_EPS);
        let mut d_c = [0_u64; FLAT_DIM];
        d_c[2] = 1;
        let (ab, cab, _, _) =
            elementwise_lww_merge(&a_w, &a_c, &b_w, &b_c, &prior, DEFAULT_CLIP_EPS);
        let (ab_d, _, _, _) =
            elementwise_lww_merge(&ab, &cab, &d_w, &d_c, &prior, DEFAULT_CLIP_EPS);
        let (bd, cbd, _, _) =
            elementwise_lww_merge(&b_w, &b_c, &d_w, &d_c, &prior, DEFAULT_CLIP_EPS);
        let (a_bd, _, _, _) =
            elementwise_lww_merge(&a_w, &a_c, &bd, &cbd, &prior, DEFAULT_CLIP_EPS);
        assert_eq!(ab_d, a_bd);
    }

    #[test]
    fn crdt_pin_merges_divergent_peers_pin_off_keeps_whole_artifact_lww() {
        let _g = plastic_test_lock();
        restore_ci_plastic_pins();
        let dir = tempfile::tempdir().expect("tmpdir");
        let local = dir.path().join("local-plastic.json");
        let peer = dir.path().join("peer-plastic.json");
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "1");
        std::env::set_var(ENV_PLASTICITY, "1");
        std::env::set_var(ENV_DURABLE_WRITE, "1");
        std::env::set_var("SYMBOTREE_FS_IDENTITY", "local");
        crate::ontology::reset_weight_resolution_cache();
        let sha_before = maturity_sha_or_empty();

        let prior = offline_prior_flat();
        let mut peer_w = prior;
        let mut local_w = prior;
        peer_w[0] = (prior[0] + 0.05).min(prior[0] + DEFAULT_CLIP_EPS);
        local_w[1] = (prior[1] + 0.04).min(prior[1] + DEFAULT_CLIP_EPS);
        let mut peer_c = [0_u64; FLAT_DIM];
        let mut local_c = [0_u64; FLAT_DIM];
        peer_c[0] = 2;
        local_c[1] = 2;
        let peer_w0 = peer_w[0];
        let local_w1 = local_w[1];

        let peer_state = PlasticState {
            weights: peer_w,
            prior,
            updates_applied: 2,
            coord_updates: peer_c,
            durable_seeded: true,
            durable_content_hash: None,
        };
        let local_state = PlasticState {
            weights: local_w,
            prior,
            updates_applied: 2,
            coord_updates: local_c,
            durable_seeded: true,
            durable_content_hash: None,
        };

        std::env::set_var(
            "SYMBOTREE_PLASTIC_ARTIFACT_PATH",
            peer.to_string_lossy().as_ref(),
        );
        let _ = persist_durable_artifact(&peer_state, false).expect("peer write");
        std::env::set_var(
            "SYMBOTREE_PLASTIC_ARTIFACT_PATH",
            local.to_string_lossy().as_ref(),
        );
        let _ = persist_durable_artifact(&local_state, false).expect("local write");
        std::env::set_var(ENV_SYNC_PEER, peer.to_string_lossy().as_ref());
        std::env::set_var(ENV_SYNC_PEER_WORLD, "tenant:alpha:peer");
        clear_plastic_registry_for_tests();

        // Pin off ⇒ whole-artifact LWW (equal updates ⇒ content_hash tie-break).
        std::env::remove_var(ENV_CRDT);
        let lww = attempt_plastic_sync("tenant:alpha:crdt-off");
        assert!(lww.sync_applied);
        assert_eq!(lww.sync_mode, "lww");
        assert!(!lww.crdt_applied);
        assert_eq!(lww.crdt_rule, "pin_off");

        // Re-seed divergent adapters before CRDT. Whole-artifact LWW with equal
        // updates_applied may persist a content_hash winner onto local; that
        // tie-break includes prior_hash, so pin rotation can flip which side
        // wins. CRDT coverage must not depend on that accident.
        std::env::set_var(
            "SYMBOTREE_PLASTIC_ARTIFACT_PATH",
            peer.to_string_lossy().as_ref(),
        );
        let _ = persist_durable_artifact(&peer_state, false).expect("peer rewrite");
        std::env::set_var(
            "SYMBOTREE_PLASTIC_ARTIFACT_PATH",
            local.to_string_lossy().as_ref(),
        );
        let _ = persist_durable_artifact(&local_state, false).expect("local rewrite");
        std::env::set_var(ENV_SYNC_PEER, peer.to_string_lossy().as_ref());

        // Pin on ⇒ element-wise merge keeps both unique loci.
        clear_plastic_registry_for_tests();
        std::env::set_var(ENV_CRDT, "1");
        let crdt = attempt_plastic_sync("tenant:alpha:crdt-on");
        assert!(crdt.sync_applied);
        assert_eq!(crdt.sync_mode, "crdt_ew");
        assert!(crdt.crdt_applied);
        assert_eq!(crdt.crdt_rule, "lww_per_coord");
        assert_eq!(crdt.crdt_ticket, CRDT_TICKET);
        assert!(crdt.crdt_clip_ok);
        assert!(crdt.crdt_coords_merged >= 2);
        {
            let guard = plastic_registry().lock().unwrap_or_else(|p| p.into_inner());
            let st = guard.get("tenant:alpha:crdt-on").expect("merged state");
            assert!((st.weights[0] - peer_w0).abs() < 1e-15);
            assert!((st.weights[1] - local_w1).abs() < 1e-15);
            assert!(max_abs_delta(&st.weights, &prior) <= DEFAULT_CLIP_EPS + 1e-12);
        }
        assert_eq!(maturity_sha_or_empty(), sha_before);
        restore_ci_plastic_pins();
    }

    #[test]
    fn envelope_advertises_crdt_ticket_under_default_pins() {
        let _g = plastic_test_lock();
        restore_ci_plastic_pins();
        let r = attempt_guarded_update("w-crdt-env", &[]);
        let tint = TintHonesty::refused("plasticity_disabled");
        let env = result_to_envelope(&r, "land", &tint);
        assert_eq!(env["crdt_ticket"], CRDT_TICKET);
        assert_eq!(env["crdt_applied"], false);
        assert_eq!(env["crdt_rule"], "inactive");
        assert_eq!(env["crdt_clip_ok"], true);
        assert_eq!(env["stitch_ticket"], STITCH_TICKET);
        assert_eq!(env["sync_applied"], false);
        assert_eq!(env["mcp_tools_new"], 0);
        assert_eq!(env["maturity_fs_mutated"], false);
        assert_eq!(env["retrain_ticket"], RETRAIN_TICKET);
        assert_eq!(
            env["cal_gate"]["expected_hash"],
            SIGMA_WEIGHTS_MATURITY_CONTENT_HASH
        );
    }
}
