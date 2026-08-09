//! WORLD-3304: deterministic locus ontology (κ/Φ/α) + contextual σ(v|C).
//! WORLD-3404 / COGARCH-3505: calibrated / override weight load (ADR D5).
//! Product-authorized default **ON** (explicit `0`/`false`/`off` disables).
//!
//! No LLM scoring and no per-pack SGD. Fixed w(C) remains the ADR D7 eval
//! pin (set `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`). Runtime default tries calibrated
//! load when an artifact is present:
//!
//! ```text
//! σ(v|C) = tanh(w(C)ᵀ s(v)) ∈ (−1, 1)
//! ```
//!
//! Runtime resolution (ADR D5 / COGARCH-3508):
//! 1. `SYMBOTREE_SIGMA_WEIGHTS` override path (ops escape)
//! 2. else, when load enabled (COGARCH-3505 default **ON**; explicit off → skip):
//!    a. `.symbotree/sigma-weights-v1.json` under search roots
//!    b. `.symbotree/sigma-weights-maturity-v1.json` under search roots
//!    c. committed fixture `docs/.../fixtures/sigma-weights-maturity-v1.json`
//!    d. embedded WORLD-3406 maturity prior (deploy honesty; plane root miss)
//! 3. else frozen 3304 w(C) constants
//!
//! Search roots: `SYMBOTREE_AGENT_WORKSPACE`, `SYMBOTREE_WORKSPACE`, then the
//! Cargo/git workspace root walked from cwd (not cwd alone) — so plane
//! checkout and agent mirrors both resolve the committed maturity artifact.
//!
//! Honesty: locus replies stamp `weight_source` =
//! `fixed | calibrated:<content_hash> | override:<content_hash>`.
//! CI / ADR D7 eval must pin `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`.
//!
//! COGARCH-3516: optional session plastic overlay may tint `QuestContext::weights()`
//! via a thread-local table installed by `online_plasticity::begin_tint_scope`
//! (gates: LOAD≠0 ∧ PLASTICITY ∧ Cal ∧ overlay). Never mutates maturity FS.

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use symbotree_core::Language;

/// Feature dimension count for s(v).
pub const FEATURE_DIM: usize = 10;

/// Soft roam/travel bias multiplier: value *= e^{β σ}. Small so eviction ≻ clamp.
pub const SIGMA_BIAS_BETA: f64 = 0.35;

/// Ops escape: explicit weight artifact path (ADR D5 step 1).
pub const ENV_SIGMA_WEIGHTS: &str = "SYMBOTREE_SIGMA_WEIGHTS";

/// Calibrated-load enable flag (ADR D5 step 2). COGARCH-3505 default **ON**.
/// Explicit off: `0` / `false` / `no` / `off`. Truthy on: `1` / `true` / `yes` / `on`.
/// Unset → ON. Missing/bad artifact still resolves to fixed.
pub const ENV_SIGMA_WEIGHTS_LOAD: &str = "SYMBOTREE_SIGMA_WEIGHTS_LOAD";

/// Runtime artifact relative path for version 1 (WORLD-3403 authority).
pub const SIGMA_WEIGHTS_V1_REL: &str = ".symbotree/sigma-weights-v1.json";

/// WORLD-3406 maturity artifact (COGARCH-3505 default-on fallback when v1 absent).
pub const SIGMA_WEIGHTS_MATURITY_REL: &str = ".symbotree/sigma-weights-maturity-v1.json";

/// Committed canonical maturity prior (COGARCH-3508). Survives gitignored
/// runtime `.symbotree/*` churn and lands on plane_checkout after refresh.
pub const SIGMA_WEIGHTS_MATURITY_FIXTURE_REL: &str =
    "docs/project-files/14-world/fixtures/sigma-weights-maturity-v1.json";

/// WORLD-3406 maturity `content_hash` pin (COGARCH-3508 deploy honesty).
pub const SIGMA_WEIGHTS_MATURITY_CONTENT_HASH: &str =
    "57319b315ba20d4fe6f2178dae4e0cbab68f4ce60e3ae92dbd416dc23de5a740";

/// Embedded maturity prior bytes (same content as the committed fixture).
/// Last-resort when FS search roots miss the artifact after a plane sync gap.
const EMBEDDED_MATURITY_WEIGHTS: &str =
    include_str!("../../../docs/project-files/14-world/fixtures/sigma-weights-maturity-v1.json");

/// Quest / scoring context C.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QuestContext {
    #[default]
    Explore,
    Security,
    Heal,
    Latency,
}

/// Honesty stamp for which w(C) table is active (ADR D5 / D7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WeightSource {
    Fixed,
    Calibrated { content_hash: String },
    Override { content_hash: String },
}

impl WeightSource {
    pub fn as_honesty(&self) -> String {
        match self {
            Self::Fixed => "fixed".to_string(),
            Self::Calibrated { content_hash } => format!("calibrated:{content_hash}"),
            Self::Override { content_hash } => format!("override:{content_hash}"),
        }
    }

    pub fn is_fixed(&self) -> bool {
        matches!(self, Self::Fixed)
    }
}

type ContextWeightTable = [[f64; FEATURE_DIM]; 4];
type LoadedWeights = (ContextWeightTable, String, Option<Value>);

/// COGARCH-3516: active plastic tint table for this thread (session overlay → σ).
struct PlasticTintActive {
    table: ContextWeightTable,
    contexts_touched: Vec<&'static str>,
    weight_lookups: u64,
}

thread_local! {
    static PLASTIC_TINT: RefCell<Option<PlasticTintActive>> = const { RefCell::new(None) };
}

/// Install a 4×FEATURE_DIM plastic weight table for σ tint (COGARCH-3516).
/// Caller must clear via [`clear_plastic_tint`] (prefer `TintScope` Drop).
pub fn install_plastic_tint_table(table: ContextWeightTable) {
    PLASTIC_TINT.with(|cell| {
        *cell.borrow_mut() = Some(PlasticTintActive {
            table,
            contexts_touched: Vec::new(),
            weight_lookups: 0,
        });
    });
}

/// Clear any thread-local plastic tint (fail-closed restore to calibrated/fixed path).
pub fn clear_plastic_tint() {
    PLASTIC_TINT.with(|cell| {
        *cell.borrow_mut() = None;
    });
}

/// Snapshot tint usage for honesty envelopes (contexts that called `weights()`).
pub fn plastic_tint_usage_snapshot() -> Option<(Vec<&'static str>, u64)> {
    PLASTIC_TINT.with(|cell| {
        cell.borrow()
            .as_ref()
            .map(|active| (active.contexts_touched.clone(), active.weight_lookups))
    })
}

/// True when a plastic tint table is currently installed on this thread.
pub fn plastic_tint_installed() -> bool {
    PLASTIC_TINT.with(|cell| cell.borrow().is_some())
}

fn try_plastic_tint_weights(ctx: QuestContext) -> Option<[f64; FEATURE_DIM]> {
    PLASTIC_TINT.with(|cell| {
        let mut slot = cell.borrow_mut();
        let active = slot.as_mut()?;
        let name = ctx.as_str();
        if !active.contexts_touched.contains(&name) {
            active.contexts_touched.push(name);
        }
        active.weight_lookups = active.weight_lookups.saturating_add(1);
        Some(active.table[ctx.index()])
    })
}

#[derive(Debug, Clone)]
struct ResolvedWeights {
    source: WeightSource,
    /// Present only for calibrated / override; fixed uses [`QuestContext::fixed_weights`].
    table: Option<ContextWeightTable>,
    cal_metrics: Option<Value>,
    fingerprint: String,
}

impl ResolvedWeights {
    fn for_context(&self, ctx: QuestContext) -> [f64; FEATURE_DIM] {
        match &self.table {
            Some(table) => table[ctx.index()],
            None => ctx.fixed_weights(),
        }
    }
}

fn weight_cache() -> &'static Mutex<Option<ResolvedWeights>> {
    static CACHE: Mutex<Option<ResolvedWeights>> = Mutex::new(None);
    &CACHE
}

/// Test / rollback helper: drop the process-local weight resolution cache.
pub fn reset_weight_resolution_cache() {
    if let Ok(mut guard) = weight_cache().lock() {
        *guard = None;
    }
}

impl QuestContext {
    pub fn parse(raw: Option<&str>) -> Result<Self, String> {
        match raw.map(str::trim).filter(|s| !s.is_empty()) {
            None => Ok(Self::Explore),
            Some(s) => match s.to_ascii_lowercase().as_str() {
                "explore" => Ok(Self::Explore),
                "security" => Ok(Self::Security),
                "heal" => Ok(Self::Heal),
                "latency" => Ok(Self::Latency),
                other => Err(format!(
                    "pack_context quest `context` must be explore|security|heal|latency, got `{other}`"
                )),
            },
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Explore => "explore",
            Self::Security => "security",
            Self::Heal => "heal",
            Self::Latency => "latency",
        }
    }

    fn index(self) -> usize {
        match self {
            Self::Explore => 0,
            Self::Security => 1,
            Self::Heal => 2,
            Self::Latency => 3,
        }
    }

    /// Frozen WORLD-3304 w(C) constants (always available; E1 never silently mutates these).
    pub fn fixed_weights(self) -> [f64; FEATURE_DIM] {
        match self {
            // Prefer libs / entry / coverage; downweight secret/risk.
            Self::Explore => [1.2, 0.4, -0.8, 0.1, 0.2, 0.9, -0.6, -1.0, -0.5, 0.15],
            // Prefer auth/secret/sast/mask; downweight pure explore libs.
            Self::Security => [-0.2, -0.1, 1.5, 0.2, -0.1, -0.2, 1.2, 1.4, 1.0, 0.05],
            // Prefer heal/surgery/decoder/closed-loop surfaces.
            Self::Heal => [0.1, 0.3, 0.2, 1.5, -0.2, 0.2, 0.3, -0.4, 0.6, 0.1],
            // Prefer hot-path stream/daemon; penalize large dump proxies.
            Self::Latency => [0.3, -0.4, -0.2, -0.1, 1.4, 0.5, -0.3, -0.2, -0.2, -0.9],
        }
    }

    /// ADR D5 resolution: override → calibrated-if-enabled → fixed 3304.
    pub fn weights(self) -> [f64; FEATURE_DIM] {
        // COGARCH-3516: prefer session plastic overlay when a tint scope is armed.
        if let Some(w) = try_plastic_tint_weights(self) {
            return w;
        }
        resolve_weights().for_context(self)
    }
}

/// Whether calibrated σ-weight load is enabled.
///
/// COGARCH-3505: default **ON** when the env var is unset. Explicit
/// `0`/`false`/`no`/`off` disables (rollback to fixed \(w(C)\)). Truthy
/// `1`/`true`/`yes`/`on` enables. Missing/invalid artifact still falls
/// back to fixed in [`resolve_weights_uncached`] (fail-closed load).
pub fn sigma_weights_load_enabled() -> bool {
    match env::var(ENV_SIGMA_WEIGHTS_LOAD) {
        Ok(raw) => {
            let t = raw.trim().to_ascii_lowercase();
            if matches!(t.as_str(), "0" | "false" | "no" | "off") {
                return false;
            }
            if matches!(t.as_str(), "1" | "true" | "yes" | "on") {
                return true;
            }
            // Empty or unrecognized → product default ON.
            true
        }
        Err(_) => true,
    }
}

/// Current honesty `weight_source` string (never silent about calibrated load).
pub fn weight_source_honesty() -> String {
    resolve_weights().source.as_honesty()
}

/// Optional cal metrics blob when calibrated/override artifact carried one.
pub fn weight_cal_metrics() -> Option<Value> {
    resolve_weights().cal_metrics.clone()
}

/// Active [`WeightSource`] enum.
pub fn current_weight_source() -> WeightSource {
    resolve_weights().source.clone()
}

fn workspace_root() -> PathBuf {
    for key in ["SYMBOTREE_AGENT_WORKSPACE", "SYMBOTREE_WORKSPACE"] {
        if let Ok(raw) = env::var(key) {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed);
            }
        }
    }
    discover_repo_root(&env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

/// Walk up from `start` to the Cargo workspace / git root. COGARCH-3508:
/// daemon CWD is often a crate dir under tests; plane CWD is the checkout root.
fn discover_repo_root(start: &Path) -> PathBuf {
    let mut cur = start.to_path_buf();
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
    start.to_path_buf()
}

/// Ordered roots for calibrated artifact search (deduped).
fn search_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    let push = |p: PathBuf, roots: &mut Vec<PathBuf>| {
        if !roots.iter().any(|r| r == &p) {
            roots.push(p);
        }
    };
    for key in ["SYMBOTREE_AGENT_WORKSPACE", "SYMBOTREE_WORKSPACE"] {
        if let Ok(raw) = env::var(key) {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                push(PathBuf::from(trimmed), &mut roots);
            }
        }
    }
    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    push(discover_repo_root(&cwd), &mut roots);
    push(cwd, &mut roots);
    if roots.is_empty() {
        push(PathBuf::from("."), &mut roots);
    }
    roots
}

fn default_calibrated_artifact_path() -> PathBuf {
    workspace_root().join(SIGMA_WEIGHTS_V1_REL)
}

fn maturity_calibrated_artifact_path() -> PathBuf {
    workspace_root().join(SIGMA_WEIGHTS_MATURITY_REL)
}

fn maturity_fixture_artifact_path() -> PathBuf {
    workspace_root().join(SIGMA_WEIGHTS_MATURITY_FIXTURE_REL)
}

/// Relative candidate paths under each search root (COGARCH-3505 + 3508).
fn calibrated_artifact_rel_paths() -> [&'static str; 3] {
    [
        SIGMA_WEIGHTS_V1_REL,
        SIGMA_WEIGHTS_MATURITY_REL,
        SIGMA_WEIGHTS_MATURITY_FIXTURE_REL,
    ]
}

/// Prefer v1, then maturity runtime, then committed fixture (COGARCH-3508).
fn calibrated_artifact_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in search_roots() {
        for rel in calibrated_artifact_rel_paths() {
            let p = root.join(rel);
            if !out.iter().any(|q| q == &p) {
                out.push(p);
            }
        }
    }
    out
}

fn path_meta_fingerprint(path: &Path) -> String {
    fs::metadata(path)
        .ok()
        .map(|m| {
            format!(
                "{}:{}",
                m.len(),
                m.modified()
                    .ok()
                    .map(|t| format!("{t:?}"))
                    .unwrap_or_default()
            )
        })
        .unwrap_or_else(|| "missing".into())
}

fn env_fingerprint() -> String {
    let override_path = env::var(ENV_SIGMA_WEIGHTS).unwrap_or_default();
    let load = if sigma_weights_load_enabled() {
        "1"
    } else {
        "0"
    };
    let art = default_calibrated_artifact_path();
    let mat = maturity_calibrated_artifact_path();
    let fix = maturity_fixture_artifact_path();
    let meta = path_meta_fingerprint(&art);
    let mat_meta = path_meta_fingerprint(&mat);
    let fix_meta = path_meta_fingerprint(&fix);
    let ovr_meta = {
        let p = override_path.trim();
        if p.is_empty() {
            "none".into()
        } else {
            let m = path_meta_fingerprint(Path::new(p));
            format!("{p}:{m}")
        }
    };
    format!(
        "load={load}|ovr={ovr_meta}|art={meta}|mat={mat_meta}|fix={fix_meta}|emb={}",
        SIGMA_WEIGHTS_MATURITY_CONTENT_HASH
    )
}

fn resolve_weights() -> ResolvedWeights {
    let fp = env_fingerprint();
    if let Ok(guard) = weight_cache().lock() {
        if let Some(cached) = guard.as_ref() {
            if cached.fingerprint == fp {
                return cached.clone();
            }
        }
    }
    let resolved = resolve_weights_uncached(fp);
    if let Ok(mut guard) = weight_cache().lock() {
        *guard = Some(resolved.clone());
    }
    resolved
}

fn resolve_weights_uncached(fingerprint: String) -> ResolvedWeights {
    // (a) explicit override path
    if let Ok(raw) = env::var(ENV_SIGMA_WEIGHTS) {
        let path = raw.trim();
        if !path.is_empty() {
            match load_weight_artifact(Path::new(path)) {
                Ok((table, hash, metrics)) => {
                    return ResolvedWeights {
                        source: WeightSource::Override { content_hash: hash },
                        table: Some(table),
                        cal_metrics: metrics,
                        fingerprint,
                    };
                }
                Err(_reason) => {
                    // Refuse bad override → immediate fixed (rollback-safe).
                    return ResolvedWeights {
                        source: WeightSource::Fixed,
                        table: None,
                        cal_metrics: None,
                        fingerprint,
                    };
                }
            }
        }
    }

    // (b) calibrated artifact when load enabled (COGARCH-3505 default ON).
    // Prefer v1 → maturity runtime → committed fixture → embedded prior.
    // Missing/invalid FS candidates fall through; embedded is last resort
    // (COGARCH-3508 deploy honesty). LOAD=0 skips this entire branch.
    if sigma_weights_load_enabled() {
        for path in calibrated_artifact_candidates() {
            match load_weight_artifact(&path) {
                Ok((table, hash, metrics)) => {
                    return ResolvedWeights {
                        source: WeightSource::Calibrated { content_hash: hash },
                        table: Some(table),
                        cal_metrics: metrics,
                        fingerprint,
                    };
                }
                Err(_reason) => continue,
            }
        }
        match load_weight_artifact_bytes(
            EMBEDDED_MATURITY_WEIGHTS.as_bytes(),
            "embedded:maturity-v1",
        ) {
            Ok((table, hash, metrics)) => {
                return ResolvedWeights {
                    source: WeightSource::Calibrated { content_hash: hash },
                    table: Some(table),
                    cal_metrics: metrics,
                    fingerprint,
                };
            }
            Err(_reason) => {
                return ResolvedWeights {
                    source: WeightSource::Fixed,
                    table: None,
                    cal_metrics: None,
                    fingerprint,
                };
            }
        }
    }

    // (c) frozen 3304 constants
    ResolvedWeights {
        source: WeightSource::Fixed,
        table: None,
        cal_metrics: None,
        fingerprint,
    }
}

/// Load + feature-freeze validate a sigma-weights artifact from a filesystem path.
///
/// Refuses when `feature_dim ≠ 10` or any context key is missing / wrong length.
fn load_weight_artifact(path: &Path) -> Result<LoadedWeights, String> {
    let bytes = fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    load_weight_artifact_bytes(&bytes, &path.display().to_string())
}

/// Load + feature-freeze validate sigma-weights JSON bytes (FS or embedded).
fn load_weight_artifact_bytes(bytes: &[u8], label: &str) -> Result<LoadedWeights, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("json {label}: {e}"))?;

    let feature_dim = v
        .get("feature_dim")
        .and_then(|x| x.as_u64())
        .ok_or_else(|| "missing feature_dim".to_string())? as usize;
    if feature_dim != FEATURE_DIM {
        return Err(format!(
            "feature_dim mismatch: artifact={feature_dim} required={FEATURE_DIM}"
        ));
    }

    let weights = v
        .get("weights")
        .and_then(|x| x.as_object())
        .ok_or_else(|| "missing weights object".to_string())?;

    let mut table = [[0.0_f64; FEATURE_DIM]; 4];
    for ctx in [
        QuestContext::Explore,
        QuestContext::Security,
        QuestContext::Heal,
        QuestContext::Latency,
    ] {
        let key = ctx.as_str();
        let arr = weights
            .get(key)
            .and_then(|x| x.as_array())
            .ok_or_else(|| format!("missing weights.{key}"))?;
        if arr.len() != FEATURE_DIM {
            return Err(format!(
                "weights.{key} length {} != FEATURE_DIM {FEATURE_DIM}",
                arr.len()
            ));
        }
        for (i, cell) in arr.iter().enumerate() {
            table[ctx.index()][i] = cell
                .as_f64()
                .ok_or_else(|| format!("weights.{key}[{i}] not a float"))?;
        }
    }

    let content_hash = v
        .get("content_hash")
        .and_then(|x| x.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            let mut hasher = Sha256::new();
            hasher.update(bytes);
            hex::encode(hasher.finalize())
        });

    let cal_metrics = v.get("cal_metrics").cloned().filter(|m| !m.is_null());

    Ok((table, content_hash, cal_metrics))
}

/// Deterministic locus kind κ from Tree-sitter language + path/crate priors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocusKind {
    Module,
    Lib,
    Test,
    Config,
    SecretBearing,
    Bridge,
    HotPath,
    HealSurface,
    Source,
}

impl LocusKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Module => "module",
            Self::Lib => "lib",
            Self::Test => "test",
            Self::Config => "config",
            Self::SecretBearing => "secret_bearing",
            Self::Bridge => "bridge",
            Self::HotPath => "hot_path",
            Self::HealSurface => "heal_surface",
            Self::Source => "source",
        }
    }
}

/// Scored locus ontology + honesty fields.
#[derive(Debug, Clone)]
pub struct LocusOntology {
    pub kind: LocusKind,
    pub properties: Value,
    pub affordances: Vec<&'static str>,
    pub refused_verbs: Vec<&'static str>,
    pub features: [f64; FEATURE_DIM],
    pub score: f64,
    pub score_axes: Value,
    pub confidence: f64,
}

fn path_lower(path: &str) -> String {
    path.replace('\\', "/").to_ascii_lowercase()
}

fn file_name(path: &str) -> &str {
    Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
}

/// Classify κ from language + path priors (deterministic; no LLM).
pub fn classify_kind(path: &str, masked: bool) -> LocusKind {
    let p = path_lower(path);
    let name = file_name(path).to_ascii_lowercase();
    if masked
        || p.contains("secret")
        || p.contains("credential")
        || p.contains("vault")
        || name.contains("secret")
    {
        return LocusKind::SecretBearing;
    }
    if p.contains("/tests/")
        || p.contains("/test/")
        || name.starts_with("test_")
        || name.ends_with("_test.rs")
        || name.ends_with("_test.py")
    {
        return LocusKind::Test;
    }
    if name == "cargo.toml"
        || name.ends_with(".yaml")
        || name.ends_with(".yml")
        || name.ends_with(".json")
        || name == "makefile"
    {
        return LocusKind::Config;
    }
    if p.contains("heal")
        || p.contains("closed_loop")
        || p.contains("surgery")
        || p.contains("decoder")
        || p.contains("promote")
    {
        return LocusKind::HealSurface;
    }
    if p.contains("symbotree-stream")
        || p.contains("symbotree-daemon")
        || p.contains("/rank.")
        || p.contains("/serialize.")
        || p.contains("platform.rs")
    {
        return LocusKind::HotPath;
    }
    if p.contains("orchestrator") || p.contains("bridge") {
        return LocusKind::Bridge;
    }
    if name == "lib.rs" || name == "mod.rs" || name == "__init__.py" {
        return LocusKind::Lib;
    }
    if name == "main.rs" || name == "main.py" || name == "main.go" {
        return LocusKind::Module;
    }
    let lang = Language::from_path(path);
    if matches!(lang, Language::Unknown) {
        LocusKind::Config
    } else {
        LocusKind::Source
    }
}

/// Cheap structural / path / mask / SAST-shape feature vector s(v).
pub fn feature_vector(
    path: &str,
    continent: &str,
    stream_tokens: usize,
    masked: bool,
) -> [f64; FEATURE_DIM] {
    let p = path_lower(path);
    let name = file_name(path).to_ascii_lowercase();
    let c = continent.to_ascii_lowercase();
    let kind = classify_kind(path, masked);

    let path_libness = if matches!(kind, LocusKind::Lib | LocusKind::Module) {
        1.0
    } else if name.ends_with(".rs") || name.ends_with(".py") {
        0.35
    } else {
        0.05
    };
    let path_testness = if matches!(kind, LocusKind::Test) {
        1.0
    } else {
        0.0
    };
    let path_security = if matches!(kind, LocusKind::SecretBearing)
        || p.contains("allowlist")
        || p.contains("auth")
        || p.contains("sast")
        || p.contains("mask")
        || c.contains("sast")
        || c.contains("cache") && (p.contains("secret") || masked)
    {
        1.0
    } else if p.contains("allowlist") || c.contains("sast") {
        0.7
    } else {
        0.0
    };
    let path_heal = if matches!(kind, LocusKind::HealSurface) {
        1.0
    } else if p.contains("heal") || c.contains("decoder") {
        0.6
    } else {
        0.0
    };
    let path_hotpath = if matches!(kind, LocusKind::HotPath) {
        1.0
    } else if c.contains("stream") || c.contains("daemon") {
        0.55
    } else {
        0.1
    };
    let kind_entry = if matches!(kind, LocusKind::Lib | LocusKind::Module) {
        1.0
    } else {
        0.0
    };
    let kind_risk = if matches!(kind, LocusKind::SecretBearing) {
        1.0
    } else if path_security > 0.0 {
        0.55
    } else {
        0.0
    };
    let mask_secret = if masked { 1.0 } else { 0.0 };
    let sast_risk = if c.contains("sast") || p.contains("sast") || p.contains("finding") {
        1.0
    } else if path_security > 0.5 {
        0.45
    } else {
        0.0
    };
    // Log-scaled size proxy in [0, 1].
    let size_proxy = ((stream_tokens as f64 + 1.0).ln() / 8.0).clamp(0.0, 1.0);

    [
        path_libness,
        path_testness,
        path_security,
        path_heal,
        path_hotpath,
        kind_entry,
        kind_risk,
        mask_secret,
        sast_risk,
        size_proxy,
    ]
}

/// σ(v|C) = tanh(w(C)ᵀ s(v)).
pub fn sigma(features: &[f64; FEATURE_DIM], ctx: QuestContext) -> f64 {
    let w = ctx.weights();
    let mut dot = 0.0;
    for i in 0..FEATURE_DIM {
        dot += w[i] * features[i];
    }
    dot.tanh()
}

/// Affordances α gated by kind + mask + path. Illegal verbs listed in refused.
pub fn affordances(kind: LocusKind, masked: bool) -> (Vec<&'static str>, Vec<&'static str>) {
    let mut allowed = vec!["read", "pack", "scan"];
    let mut refused = Vec::new();
    if masked || kind == LocusKind::SecretBearing {
        // Masked / secret-bearing: pack (masked stream) ok; raw pack + edit refused.
        refused.push("raw_pack");
        refused.push("edit");
    } else {
        match kind {
            LocusKind::Config => {
                allowed.push("edit");
                refused.push("heal");
            }
            LocusKind::HealSurface => {
                allowed.push("edit");
                allowed.push("heal");
            }
            LocusKind::HotPath | LocusKind::Lib | LocusKind::Module | LocusKind::Source => {
                allowed.push("edit");
            }
            LocusKind::Test => {
                allowed.push("edit");
                refused.push("heal");
            }
            LocusKind::Bridge => {
                refused.push("heal");
            }
            LocusKind::SecretBearing => {
                refused.push("raw_pack");
                refused.push("edit");
            }
        }
    }
    allowed.sort_unstable();
    allowed.dedup();
    refused.sort_unstable();
    refused.dedup();
    (allowed, refused)
}

/// Full ontology + honesty for one locus under context C.
pub fn score_locus(
    path: &str,
    continent: &str,
    stream_tokens: usize,
    masked: bool,
    ctx: QuestContext,
) -> LocusOntology {
    let kind = classify_kind(path, masked);
    let features = feature_vector(path, continent, stream_tokens, masked);
    let score = sigma(&features, ctx);
    let (aff, refused) = affordances(kind, masked);
    let lang = Language::from_path(path);
    let properties = json!({
        "language": format!("{lang:?}").to_ascii_lowercase(),
        "continent": continent,
        "stream_tokens": stream_tokens,
        "masked": masked,
        "path_priors": {
            "security": features[2],
            "heal": features[3],
            "hot_path": features[4],
        },
    });
    // Confidence: how peaked |σ| is plus feature mass (deterministic proxy).
    let mass: f64 = features.iter().map(|x| x.abs()).sum::<f64>() / FEATURE_DIM as f64;
    let confidence = (0.35 + 0.45 * score.abs() + 0.2 * mass).clamp(0.0, 1.0);
    let score_axes = json!({
        "explore": (sigma(&features, QuestContext::Explore) * 1000.0).round() / 1000.0,
        "security": (sigma(&features, QuestContext::Security) * 1000.0).round() / 1000.0,
        "heal": (sigma(&features, QuestContext::Heal) * 1000.0).round() / 1000.0,
        "latency": (sigma(&features, QuestContext::Latency) * 1000.0).round() / 1000.0,
    });
    LocusOntology {
        kind,
        properties,
        affordances: aff,
        refused_verbs: refused,
        features,
        score: (score * 1000.0).round() / 1000.0,
        score_axes,
        confidence: (confidence * 1000.0).round() / 1000.0,
    }
}

/// Compact honesty + ontology fields for a locus JSON row.
pub fn locus_honesty_fields(onto: &LocusOntology, ctx: QuestContext) -> Value {
    let mut hints = Vec::new();
    for verb in &onto.refused_verbs {
        hints.push(format!("refuse:{verb}"));
    }
    if onto.kind == LocusKind::SecretBearing || onto.refused_verbs.contains(&"raw_pack") {
        hints.push("secret-masked → no raw pack".into());
    }
    let resolved = resolve_weights();
    let mut honesty = json!({
        "kind": onto.kind.as_str(),
        "properties": onto.properties,
        "affordances": onto.affordances,
        "affordance_hints": hints,
        "score": onto.score,
        "score_axes": onto.score_axes,
        "context": ctx.as_str(),
        "confidence": onto.confidence,
        "weight_source": resolved.source.as_honesty(),
    });
    // Optional cal_metrics only when calibrated/override (never on fixed).
    if !resolved.source.is_fixed() {
        if let Some(metrics) = &resolved.cal_metrics {
            if let Some(obj) = honesty.as_object_mut() {
                obj.insert("cal_metrics".into(), metrics.clone());
            }
        }
    }
    honesty
}

/// Merge honesty fields into an existing locus JSON object.
pub fn attach_locus_ontology(row: &mut Value, onto: &LocusOntology, ctx: QuestContext) {
    if let Some(obj) = row.as_object_mut() {
        let honesty = locus_honesty_fields(onto, ctx);
        if let Some(map) = honesty.as_object() {
            for (k, v) in map {
                obj.insert(k.clone(), v.clone());
            }
        }
    }
}

/// e^{β σ} bias factor (β = [`SIGMA_BIAS_BETA`]).
pub fn sigma_bias(score: f64) -> f64 {
    (SIGMA_BIAS_BETA * score).exp()
}

/// Body / path secret signal (CACHE-203 `#CRED_` or secret-kind path).
pub fn is_masked_signal(path: &str, body: &str) -> bool {
    body.contains("#CRED_")
        || path_lower(path).contains("secret")
        || file_name(path).to_ascii_lowercase().contains("secret")
}

/// Continent-level mean σ under C (path prior on crate id when no hubs).
pub fn continent_mean_sigma(
    continent_id: &str,
    hubs: &[(String, usize, bool)],
    ctx: QuestContext,
) -> f64 {
    if hubs.is_empty() {
        let path = format!("crates/{continent_id}/src/lib.rs");
        let features = feature_vector(&path, continent_id, 64, false);
        return (sigma(&features, ctx) * 1000.0).round() / 1000.0;
    }
    let mut sum = 0.0;
    for (path, tokens, masked) in hubs {
        let features = feature_vector(path, continent_id, *tokens, *masked);
        sum += sigma(&features, ctx);
    }
    ((sum / hubs.len() as f64) * 1000.0).round() / 1000.0
}

/// Serialize env-mutating unit tests (LOAD / PLASTICITY / σ override) across modules.
#[cfg(test)]
pub fn sigma_env_test_lock() -> std::sync::MutexGuard<'static, ()> {
    use std::sync::{Mutex, OnceLock};
    static ENV_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    ENV_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|p| p.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn with_clean_env<R>(f: impl FnOnce() -> R) -> R {
        let _g = sigma_env_test_lock();
        env::remove_var(ENV_SIGMA_WEIGHTS);
        // COGARCH-3505: unset ⇒ default ON. Unit tests that need fixed \(w_0\)
        // (ADR D7 eval honesty) must pin an explicit disable.
        env::set_var(ENV_SIGMA_WEIGHTS_LOAD, "0");
        reset_weight_resolution_cache();
        let out = f();
        env::remove_var(ENV_SIGMA_WEIGHTS);
        env::remove_var(ENV_SIGMA_WEIGHTS_LOAD);
        reset_weight_resolution_cache();
        out
    }

    fn write_artifact(dir: &Path, feature_dim: usize, hash: &str) -> PathBuf {
        let path = dir.join("sigma-weights-v1.json");
        let body = json!({
            "schema": "symbotree-sigma-weights-v1",
            "feature_dim": feature_dim,
            "content_hash": hash,
            "weights": {
                "explore": QuestContext::Explore.fixed_weights().to_vec(),
                "security": QuestContext::Security.fixed_weights().to_vec(),
                "heal": QuestContext::Heal.fixed_weights().to_vec(),
                "latency": QuestContext::Latency.fixed_weights().to_vec(),
            },
            "cal_metrics": { "held_cal": 0.5, "note": "fixture" },
        });
        fs::write(&path, serde_json::to_vec_pretty(&body).unwrap()).unwrap();
        path
    }

    #[test]
    fn sigma_explore_vs_security_can_flip_sign_on_secret_fixture() {
        with_clean_env(|| {
            // Default-fixed: secret-bearing / mask path — security ↑, explore ↓.
            let path = "crates/symbotree-cache/src/secret_masking.rs";
            let features = feature_vector(path, "symbotree-cache", 120, true);
            let explore = sigma(&features, QuestContext::Explore);
            let security = sigma(&features, QuestContext::Security);
            assert!(
                explore < 0.0,
                "explore σ should be negative on secret fixture, got {explore}"
            );
            assert!(
                security > 0.0,
                "security σ should be positive on secret fixture, got {security}"
            );
            assert_ne!(explore.signum(), security.signum());
            assert_eq!(weight_source_honesty(), "fixed");
            assert!(!sigma_weights_load_enabled());
        });
    }

    #[test]
    fn sigma_explore_positive_on_lib_fixture() {
        with_clean_env(|| {
            let path = "crates/symbotree-stream/src/lib.rs";
            let features = feature_vector(path, "symbotree-stream", 80, false);
            let explore = sigma(&features, QuestContext::Explore);
            assert!(
                explore > 0.0,
                "explore σ should be positive on lib hub, got {explore}"
            );
        });
    }

    #[test]
    fn affordance_gate_refuses_raw_pack_on_secret_masked() {
        with_clean_env(|| {
            let (allowed, refused) = affordances(LocusKind::SecretBearing, true);
            assert!(allowed.contains(&"pack"));
            assert!(refused.contains(&"raw_pack"));
            assert!(!allowed.contains(&"edit") || refused.contains(&"edit"));
            let onto = score_locus(
                "samples/secrets/api_key.rs",
                "samples",
                40,
                true,
                QuestContext::Security,
            );
            assert_eq!(onto.kind, LocusKind::SecretBearing);
            assert!(onto.refused_verbs.contains(&"raw_pack"));
            let honesty = locus_honesty_fields(&onto, QuestContext::Security);
            let hints = honesty["affordance_hints"].as_array().unwrap();
            assert!(hints.iter().any(|h| h.as_str().unwrap().contains("raw")));
            assert_eq!(honesty["weight_source"], "fixed");
            assert!(honesty.get("cal_metrics").is_none());
        });
    }

    #[test]
    fn no_llm_baseline_is_deterministic() {
        with_clean_env(|| {
            let a = score_locus(
                "crates/symbotree-daemon/src/world.rs",
                "symbotree-daemon",
                200,
                false,
                QuestContext::Explore,
            );
            let b = score_locus(
                "crates/symbotree-daemon/src/world.rs",
                "symbotree-daemon",
                200,
                false,
                QuestContext::Explore,
            );
            assert_eq!(a.score, b.score);
            assert_eq!(a.kind, b.kind);
            assert_eq!(a.confidence, b.confidence);
        });
    }

    #[test]
    fn explicit_disable_keeps_fixed_even_if_artifact_present() {
        with_clean_env(|| {
            let dir = tempdir().unwrap();
            let art = write_artifact(dir.path(), FEATURE_DIM, "abc123");
            // Explicit disable (COGARCH-3505 rollback / ADR D7 eval pin).
            env::set_var(ENV_SIGMA_WEIGHTS_LOAD, "0");
            env::set_var("SYMBOTREE_AGENT_WORKSPACE", dir.path());
            let dest_dir = dir.path().join(".symbotree");
            fs::create_dir_all(&dest_dir).unwrap();
            fs::copy(&art, dest_dir.join("sigma-weights-v1.json")).unwrap();
            reset_weight_resolution_cache();
            assert!(!sigma_weights_load_enabled());
            assert_eq!(weight_source_honesty(), "fixed");
            assert_eq!(
                QuestContext::Explore.weights(),
                QuestContext::Explore.fixed_weights()
            );
            env::remove_var("SYMBOTREE_AGENT_WORKSPACE");
        });
    }

    #[test]
    fn default_on_loads_calibrated_when_artifact_present() {
        with_clean_env(|| {
            let dir = tempdir().unwrap();
            let dest_dir = dir.path().join(".symbotree");
            fs::create_dir_all(&dest_dir).unwrap();
            let art = dest_dir.join("sigma-weights-v1.json");
            let body = json!({
                "schema": "symbotree-sigma-weights-v1",
                "feature_dim": FEATURE_DIM,
                "content_hash": "defaulthash01",
                "weights": {
                    "explore": QuestContext::Explore.fixed_weights().to_vec(),
                    "security": QuestContext::Security.fixed_weights().to_vec(),
                    "heal": QuestContext::Heal.fixed_weights().to_vec(),
                    "latency": QuestContext::Latency.fixed_weights().to_vec(),
                },
            });
            fs::write(&art, serde_json::to_vec_pretty(&body).unwrap()).unwrap();
            env::set_var("SYMBOTREE_AGENT_WORKSPACE", dir.path());
            // Unset → product default ON (COGARCH-3505).
            env::remove_var(ENV_SIGMA_WEIGHTS_LOAD);
            reset_weight_resolution_cache();
            assert!(sigma_weights_load_enabled());
            assert_eq!(weight_source_honesty(), "calibrated:defaulthash01");
            env::remove_var("SYMBOTREE_AGENT_WORKSPACE");
        });
    }

    /// COGARCH-3508: empty search roots still calibrate via embedded maturity
    /// prior when LOAD unset; explicit LOAD=0 forces fixed (ADR D7).
    #[test]
    fn deploy_honesty_embedded_maturity_when_fs_miss_and_load0_fixed() {
        with_clean_env(|| {
            let empty = tempdir().unwrap();
            // Point search roots at an empty tree (no .symbotree, no fixture).
            env::set_var("SYMBOTREE_AGENT_WORKSPACE", empty.path());
            env::set_var("SYMBOTREE_WORKSPACE", empty.path());
            env::remove_var(ENV_SIGMA_WEIGHTS);
            env::remove_var(ENV_SIGMA_WEIGHTS_LOAD);
            reset_weight_resolution_cache();
            assert!(sigma_weights_load_enabled());
            let honesty = weight_source_honesty();
            assert!(
                honesty.starts_with("calibrated:"),
                "expected embedded calibrated honesty, got {honesty}"
            );
            assert_eq!(
                honesty,
                format!("calibrated:{SIGMA_WEIGHTS_MATURITY_CONTENT_HASH}")
            );

            env::set_var(ENV_SIGMA_WEIGHTS_LOAD, "0");
            reset_weight_resolution_cache();
            assert!(!sigma_weights_load_enabled());
            assert_eq!(weight_source_honesty(), "fixed");
            env::remove_var("SYMBOTREE_AGENT_WORKSPACE");
            env::remove_var("SYMBOTREE_WORKSPACE");
        });
    }

    /// COGARCH-3508: committed fixture path under workspace root is discovered.
    #[test]
    fn deploy_honesty_loads_committed_fixture_rel_path() {
        with_clean_env(|| {
            let dir = tempdir().unwrap();
            let fix_dir = dir.path().join("docs/project-files/14-world/fixtures");
            fs::create_dir_all(&fix_dir).unwrap();
            let art = fix_dir.join("sigma-weights-maturity-v1.json");
            let body = json!({
                "schema": "symbotree-sigma-weights-v1",
                "feature_dim": FEATURE_DIM,
                "content_hash": "fixturehash3508",
                "weights": {
                    "explore": QuestContext::Explore.fixed_weights().to_vec(),
                    "security": QuestContext::Security.fixed_weights().to_vec(),
                    "heal": QuestContext::Heal.fixed_weights().to_vec(),
                    "latency": QuestContext::Latency.fixed_weights().to_vec(),
                },
            });
            fs::write(&art, serde_json::to_vec_pretty(&body).unwrap()).unwrap();
            env::set_var("SYMBOTREE_AGENT_WORKSPACE", dir.path());
            env::remove_var(ENV_SIGMA_WEIGHTS_LOAD);
            reset_weight_resolution_cache();
            assert_eq!(weight_source_honesty(), "calibrated:fixturehash3508");
            env::remove_var("SYMBOTREE_AGENT_WORKSPACE");
        });
    }

    #[test]
    fn calibrated_load_requires_explicit_flag_and_stamps_hash() {
        with_clean_env(|| {
            let dir = tempdir().unwrap();
            let dest_dir = dir.path().join(".symbotree");
            fs::create_dir_all(&dest_dir).unwrap();
            let art = dest_dir.join("sigma-weights-v1.json");
            let body = json!({
                "schema": "symbotree-sigma-weights-v1",
                "feature_dim": FEATURE_DIM,
                "content_hash": "deadbeefcal",
                "weights": {
                    "explore": QuestContext::Explore.fixed_weights().to_vec(),
                    "security": QuestContext::Security.fixed_weights().to_vec(),
                    "heal": QuestContext::Heal.fixed_weights().to_vec(),
                    "latency": QuestContext::Latency.fixed_weights().to_vec(),
                },
                "cal_metrics": { "held_cal": 0.42 },
            });
            fs::write(&art, serde_json::to_vec_pretty(&body).unwrap()).unwrap();
            env::set_var("SYMBOTREE_AGENT_WORKSPACE", dir.path());
            env::set_var(ENV_SIGMA_WEIGHTS_LOAD, "1");
            reset_weight_resolution_cache();
            assert!(sigma_weights_load_enabled());
            assert_eq!(weight_source_honesty(), "calibrated:deadbeefcal");
            let onto = score_locus(
                "crates/symbotree-stream/src/lib.rs",
                "symbotree-stream",
                80,
                false,
                QuestContext::Explore,
            );
            let honesty = locus_honesty_fields(&onto, QuestContext::Explore);
            assert_eq!(honesty["weight_source"], "calibrated:deadbeefcal");
            assert_eq!(honesty["cal_metrics"]["held_cal"], 0.42);
            // Rollback: explicit disable → immediate fixed (default-on era).
            env::set_var(ENV_SIGMA_WEIGHTS_LOAD, "0");
            reset_weight_resolution_cache();
            assert_eq!(weight_source_honesty(), "fixed");
            env::remove_var("SYMBOTREE_AGENT_WORKSPACE");
        });
    }

    #[test]
    fn override_path_beats_calibrated_and_stamps_override_hash() {
        with_clean_env(|| {
            let dir = tempdir().unwrap();
            let ovr = write_artifact(dir.path(), FEATURE_DIM, "overridehash99");
            env::set_var(ENV_SIGMA_WEIGHTS, &ovr);
            env::set_var(ENV_SIGMA_WEIGHTS_LOAD, "1"); // would calibrate, but override wins
            reset_weight_resolution_cache();
            assert_eq!(weight_source_honesty(), "override:overridehash99");
            let onto = score_locus(
                "crates/symbotree-stream/src/lib.rs",
                "symbotree-stream",
                40,
                false,
                QuestContext::Heal,
            );
            let honesty = locus_honesty_fields(&onto, QuestContext::Heal);
            assert_eq!(honesty["weight_source"], "override:overridehash99");
            assert!(honesty.get("cal_metrics").is_some());
        });
    }

    #[test]
    fn refuse_load_on_feature_dim_mismatch_falls_back_to_fixed() {
        with_clean_env(|| {
            let dir = tempdir().unwrap();
            let bad = dir.path().join("bad.json");
            let body = json!({
                "feature_dim": 9,
                "content_hash": "bad",
                "weights": {
                    "explore": vec![0.0_f64; 9],
                    "security": vec![0.0_f64; 9],
                    "heal": vec![0.0_f64; 9],
                    "latency": vec![0.0_f64; 9],
                }
            });
            fs::write(&bad, serde_json::to_vec(&body).unwrap()).unwrap();
            env::set_var(ENV_SIGMA_WEIGHTS, &bad);
            reset_weight_resolution_cache();
            assert_eq!(weight_source_honesty(), "fixed");
            assert_eq!(
                QuestContext::Security.weights(),
                QuestContext::Security.fixed_weights()
            );
        });
    }

    #[test]
    fn refuse_load_on_missing_context_keys() {
        with_clean_env(|| {
            let dir = tempdir().unwrap();
            let bad = dir.path().join("bad.json");
            let body = json!({
                "feature_dim": FEATURE_DIM,
                "content_hash": "missingctx",
                "weights": {
                    "explore": QuestContext::Explore.fixed_weights().to_vec(),
                    "security": QuestContext::Security.fixed_weights().to_vec(),
                    // heal + latency missing
                }
            });
            fs::write(&bad, serde_json::to_vec(&body).unwrap()).unwrap();
            env::set_var(ENV_SIGMA_WEIGHTS, &bad);
            reset_weight_resolution_cache();
            assert_eq!(weight_source_honesty(), "fixed");
        });
    }

    #[test]
    fn feature_dim_freeze_constant_is_ten() {
        assert_eq!(FEATURE_DIM, 10);
        for ctx in [
            QuestContext::Explore,
            QuestContext::Security,
            QuestContext::Heal,
            QuestContext::Latency,
        ] {
            assert_eq!(ctx.fixed_weights().len(), FEATURE_DIM);
        }
    }
}
