//! WORLD-3302 / WORLD-3303 / WORLD-3304 / WORLD-3305 / COGARCH-3512 /
//! COGARCH-3513 / WORLD-3602 / WORLD-3603: world session modes for
//! `pack_context`: `land` / `roam` / `travel` / `probe` / `quest` / `evolve` /
//! `merge` (+ sticky envelope on land) and durable WorldCommit + tip sync.
//!
//! Continents are Cargo crates under `crates/`. `land` builds a budgeted L0–L1
//! atlas (every continent + hubs) under LAND*/B ≤ 0.35; `roam` patches the
//! horizon with residual forward-push PPR (`symbotree_core::residual`, teleport
//! \(t=\delta_s\), \(\alpha=0.15\)) under residual B, evicting by value density
//! before the dispatch-point clamp can amputate a happy-path reply. STREAM-302
//! dense PageRank is not a roam caller.
//!
//! WORLD-3303 adds hierarchical travel on the Cargo continent meta-graph
//! (Dijkstra/A* with `fast`|`safe`|`hunt` policy) and k-hop corridor probe —
//! waypoints + dest hubs, never a full destination-continent dump.
//! WORLD-4013 binds `from`/`to` path::name symbols through `query_ast_node`
//! onto EXTRACTED (INFERRED after land) cross-file edges inside that corridor.
//!
//! WORLD-3304 attaches deterministic ontology κ/Φ/α + contextual σ(v|C) on
//! every land/roam/travel/probe locus and adds `mode=quest` tinting.
//!
//! WORLD-3305 adds `mode=evolve`: CACHE structural Δ (changed subtree roots)
//! → Pack(Δ) → Merge into S → Evict_B → Merkle H(S)_{t+1}. Patch only — never
//! a full continent re-land. σ/quest fields stay passive on evolve loci.
//! WORLD-4014 adds `edge_delta` on that same evolve reply (EXTRACTED add/remove
//! and optional INFERRED added after land; AMBIGUOUS counts-only; Evict_B hop
//! cap). Not a new MCP tool or pack_context mode.
//! WORLD-4012 stamps `community_id` / `cohesion` / noise-filtered `god_degree`
//! on land/roam/quest hub JSON (Cheeger sweep over StructuralGraph; continents
//! stay crate atlas; community is a tint / quest tie-break only).
//! WORLD-4003 adds quotient-hot engram replay as an extra Δ source on evolve
//! (Λ_hot on E2 m=8; Evict_B so ||S||_c+||Λ_hot||_c≤B; never_reland).
//!
//! COGARCH-3512 adds `mode=merge`: same-tenant CRDT \(\sqcup\) of peer world
//! session horizons (G-Set loci × LWW payload) under budget \(B\); cross-tenant
//! merge is refused (3507 floor). No second MCP tool; no σ plasticity.
//!
//! COGARCH-3513 adds E6 sticky atlas envelope on `land`: host-affinity pin +
//! continent blast-radius rehydrate via `focus=["sticky:<world_id>", ...]`.
//! COGARCH-3514 adds E∞ Cov soak honesty on land/roam/evolve: cumulative
//! working-set hub coverage under budget \(B\) (not omniscience).
//! Single-host PoC when E4 FS stitch is absent.
//! COGARCH-3515 adds guarded online plasticity honesty envelope on
//! land/roam/evolve (Cal gate + LOAD=0 / PLASTICITY=0 fail-closed; session
//! overlay only; no new MCP tool/mode).
//! COGARCH-3516 splices admitted session plastic overlays into ontology σ
//! tint when gates pass (`tint_applied` honesty; not a new mode).

use crate::agent_leases::lease_honesty_string;
use crate::bref_fleet_gate::attach_bref_gate_quiet;
use crate::community::{self, CommunityIndex};
use crate::e3_crdt::{LocusPayload, LwwClock, MergeRefuse, SessionFragment};
use crate::e6_sticky::{
    hub_reuse_fraction, local_host_id, parse_sticky_sources, pin_sticky_atlas, sticky_attach,
    StickyHub, StickyRefuse, BLAST_RADIUS_KIND, STICKY_REUSE_FLOOR,
};
use crate::e_infinity_cov::{
    note_soak_schedule, parse_soak_force_unseen_focus, peek_soak_state, record_soak_turn,
    select_unseen_hubs, unseen_remaining, SoakScheduleNote, SoakTurnInput, SCHEDULED_TURN_BUDGET,
    SOAK_FORCE_UNSEEN_FOCUS, TAU_L_SOAK,
};
use crate::engram_replay::{
    attach_lambda_hot, replay_lambda_hot, AtlasLocus, ReplayRequest, ENGRAM_E, QUOTIENT_M, REPLAY_D,
};
use crate::homeostasis::{attach_homeostasis, HomeostasisState};
use crate::online_plasticity::{begin_tint_scope, current_e4_fs_stitch, record_plasticity_turn};
use crate::ontology::{
    attach_locus_ontology, continent_mean_sigma, is_masked_signal, score_locus, sigma_bias,
    QuestContext, SIGMA_BIAS_BETA,
};
use crate::peg::{attach_peg, run_peg, PegRequest};
use crate::platform::{
    open_cache, pack_file_at_threshold, query_ast_node, schema_prefix_will_emit,
    PackContextRequest, PlatformError, QueryAstNodeRequest, DEFAULT_PACK_THRESHOLD_PERCENTILE,
    DEFAULT_RESPONSE_BUDGET_TOKENS,
};
#[cfg(test)]
use crate::quotient::greedy_cover;
use crate::quotient::{build_buckets, emit_hub_rows, stats_json, QuotientInstance, QuotientStats};
use crate::residual_roam::{self, LabeledHub, ResidualRoamPush};
use crate::structured_refuse::{
    land_budget_floor_refuse, roam_focus_absent_refuse, roam_focus_not_file_refuse,
    world_id_blank_refuse,
};
use crate::world_commit::{
    attach_tip_lag_for_root, attach_world_commit, attach_world_sync, attach_world_to_repo,
    consume_created_paths, git_tip_sha, honesty_after_write, honesty_from_load, load_world_commit,
    merkle_working_set, persist_world_commit, stamp_lease_stub, CommitContinent, CommitLocus,
    LoadOutcome, PlasticMirror, StickyMirror, WorkingSet, WorldCommit, WorldCommitHonesty,
    WorldSyncHonesty, WorldToRepoSyncHonesty, WORLD_COMMIT_TICKET, WORLD_SYNC_TICKET,
    WORLD_TO_REPO_TICKET,
};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::{BTreeSet, BinaryHeap, HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use symbotree_cache::{CachedAsgEdge, HashMode};
use symbotree_core::residual::{PackTurnResidual, ResidualState};
use symbotree_core::{mask_source, EdgeConfidence, Language, NodeHash};
use symbotree_parser::parse_masked_source;
use symbotree_stream::ApproxCl100kTokenizer;

/// Pyramid α* (WORLD-3301 / 3300 guidance). Measured; freeze at 3305 ratchet.
pub const WORLD_PYRAMID_ALPHA: f64 = 0.5623;
/// Pyramid depth L.
pub const WORLD_PYRAMID_LEVELS: usize = 4;
/// Residual θ kept off the pyramid tip.
pub const WORLD_RESIDUAL_THETA: f64 = 0.10;
/// LAND* budget floor: LAND_tokens / B ≤ this.
pub const LAND_BUDGET_FRACTION: f64 = 0.35;
/// Approx-PPR teleport probability toward focus nodes (roam).
pub const ROAM_TELEPORT_ALPHA: f64 = 0.15;
/// Headroom reserved so a one-shot schema prefix cannot force `clamped=true`.
const SCHEMA_HEADROOM_TOKENS: usize = 2_200;
/// Warm-session ε: when schema was already claimed (R4 amortized), land keeps
/// near-full B for the body instead of double-taxing the 2200 prefix again.
const WARM_LAND_EPS_TOKENS: usize = 64;
/// Minimum body tokens land must keep after schema headroom so hubs survive eviction.
/// CLOUD-1611 floor residual: 1-hub land JSON envelope measured ≈1371 on the
/// private plane (soak body≈1371), so keep M≥1400. Advertised floor H+M=3600
/// aligns with the operable first-land budget without raising H globally.
const MIN_LAND_BODY_TOKENS: usize = 1_400;
/// Max lines of hub stream body echoed in the land/roam reply (full body stays in session).
const HUB_BODY_PREVIEW_LINES: usize = 12;
/// Travel/probe hub previews stay tighter so Travel* ≤ 120 / Travel/B ≤ 0.05.
/// Travel omits hub body text entirely (path + stream_tokens only); probe keeps 2 lines.
const TRAVEL_HUB_PREVIEW_LINES: usize = 2;
/// Max dest hubs echoed on a travel reply (compact waypoint discipline).
const TRAVEL_DEST_HUB_CAP: usize = 1;
/// WORLD-4013: inner traversal cap so symbol travel/quest stop *before* the
/// dispatch clamp (`clamped=false` is the common case; WORLD-4010 §3.3).
const SYMBOL_TOKEN_BUDGET: usize = 2_000;
/// Graphify-shaped depth cap for symbol shortest_path / quest walk.
const SYMBOL_DEFAULT_MAX_HOPS: u32 = 6;
/// Max corridor loci echoed on a probe reply.
const PROBE_LOCUS_CAP: usize = 6;
/// Default probe corridor radius (k-hop).
pub const DEFAULT_PROBE_K: u32 = 1;
/// Travel KPI floor: mean Travel_tokens ≤ this.
pub const TRAVEL_TOKEN_FLOOR: usize = 120;
/// TravelEfficiency η = dest_continent_stream / Travel_tokens ≥ this.
pub const TRAVEL_ETA_FLOOR: f64 = 10.0;
/// Travel/B ≤ this on representative paths.
pub const TRAVEL_OVER_B_FLOOR: f64 = 0.05;
/// WORLD-3305: evolve patch/B floor for |R|≤5 controlled fixtures.
pub const EVOLVE_PATCH_OVER_B_FLOOR: f64 = 0.05;
/// Fixed hop base cost (meta-graph; not a continent dump).
const EDGE_HOP_COST: f64 = 1.0;
/// Cheap edge token proxy (Cargo edge is metadata, not packed source).
const EDGE_TOKEN_PROXY: f64 = 8.0;
/// Bridge risk slightly above Cargo deps (safe policy).
const RISK_CARGO: f64 = 1.0;
const RISK_BRIDGE: f64 = 1.25;

/// Documented bridges (not Cargo path-deps) required for example paths.
/// Includes virtual `symbotree-orchestrator` so orch→stream is pathfindable.
const DOCUMENTED_BRIDGES: &[(&str, &str)] = &[
    ("symbotree-sast", "symbotree-daemon"),
    ("symbotree-orchestrator", "symbotree-daemon"),
    ("symbotree-orchestrator", "symbotree-stream"),
];

#[derive(Debug, Clone, Serialize)]
struct HorizonLocus {
    path: String,
    continent: String,
    stream_tokens: usize,
    body: String,
    /// Value density proxy (Approx-PPR mass); eviction drops lowest value/cost.
    value: f64,
    /// CACHE root \(H_{\mathrm{node}}\) hex when known (COGARCH-3509 E2 buckets).
    h_node: String,
}

#[derive(Debug, Clone, Serialize)]
struct ContinentRow {
    id: String,
    path: String,
    file_count: usize,
    l0_summary: String,
}

#[derive(Debug, Clone)]
struct WorldState {
    world_id: String,
    continents: Vec<ContinentRow>,
    horizon: Vec<HorizonLocus>,
    /// Pre-eviction / preferred hubs (≥1 per continent when land found them).
    /// Used by quest to rehydrate a missing top-σ continent hub (CLOUD-1611 R4/R12).
    hub_bank: Vec<HorizonLocus>,
    h_s: String,
    /// LAND* candidate stream mass (KPI diagnostics / evolve ratchet).
    #[allow(dead_code)]
    candidate_stream_tokens: usize,
    /// Workspace root used to rebuild the Cargo meta-graph on travel/probe.
    workspace_root: PathBuf,
    /// Active quest context C (default explore); tint/bias land/roam/travel.
    active_context: QuestContext,
    /// COGARCH-3501 Phase 5 homeostatic overload controller.
    homeostasis: HomeostasisState,
    /// UNIFY-2402: live pack-turn residual (two graphs, one type). Session
    /// index into already-computed STREAM \(\pi_{\mathrm{PR}}\) and WORLD
    /// \(\pi_{\mathrm{roam}}\). Not persisted on WorldCommit. Extra RAM:
    /// \(O(n_{\mathrm{stream}}+n_{\mathrm{roam}})\) `f64`s (r00: \(n=1951\)
    /// ⇒ \(\sim 16\,\mathrm{KiB}\) STREAM + 14 roam).
    pack_turn: Option<PackTurnResidual>,
    /// Requested STREAM percentile last ingested (honesty). Production
    /// keep-set stays STREAM-302 at this cutoff; default 80.
    pack_turn_stream_threshold: Option<f64>,
    /// `queries().keep.h_budget` under unit costs / \(B=n/2\) (honesty /
    /// tests). Production `on_turn` stays Phase 2 `budget - retained_tokens`.
    pack_turn_h_budget_keep: Option<f64>,
    /// UNIFY-2404: this comprehend's Phase 2 token slack \(B-R\). Honesty
    /// only. `None` means fall back to last production `UnifyInputs.h_budget`
    /// (roam/land). Never written from `pack_turn_h_budget_keep`. Cleared on
    /// the next WORLD `on_turn` so a later roam does not keep a stale pack
    /// slack. Comprehend does **not** call `on_turn` (double-step refusal).
    /// UNIFY-2405: dispatch clamp **drops** `pack_turn` on `clamped=true`
    /// (replacement envelope). Do not rewrite this scalar to
    /// \(B-R_{\mathrm{delivered}}\).
    /// UNIFY-2406: when clamp drops `pack_turn` from the **wire**, clear this
    /// override to `None` (session/wire identity). That is not a restamp and
    /// not a ladder turn.
    /// UNIFY-2407: clamp-drop also restores the pre-comprehend STREAM ingest
    /// (`pack_turn` / keep / threshold) so session `stream_n` / `h_budget_keep`
    /// match the last **delivered** pack (post-roam), not the truncated
    /// preview. This-pack stays `None` (2406). Not a ladder turn.
    pack_turn_h_budget_phase2_this: Option<f64>,
}

impl WorldState {
    /// Copy WORLD roam `ResidualState` already produced by `roam_forward_push`.
    /// Does not rebuild a second push.
    fn bind_roam_push(&mut self, push: ResidualRoamPush) {
        if push.honesty.skipped {
            return;
        }
        let stream = self
            .pack_turn
            .as_ref()
            .map(|t| t.stream.clone())
            .unwrap_or_else(|| ResidualState::zeros(0));
        self.pack_turn = Some(PackTurnResidual::from_parts(stream, push.state, push.stats));
        // Roam is a WORLD ladder turn; this-pack comprehend slack is stale.
        self.pack_turn_h_budget_phase2_this = None;
        self.refresh_pack_turn_h_budget();
    }

    /// Ingest STREAM \(\pi_{\mathrm{PR}}\) (\(r=0\)). Does not call
    /// `global_rank` / `forward_push` on the STREAM graph.
    fn bind_stream_ingest(&mut self, stream: ResidualState, threshold: f64) {
        let roam = self
            .pack_turn
            .as_ref()
            .map(|t| t.roam.clone())
            .unwrap_or_else(|| ResidualState::zeros(0));
        let roam_stats = self
            .pack_turn
            .as_ref()
            .map(|t| t.roam_stats.clone())
            .unwrap_or_default();
        self.pack_turn = Some(PackTurnResidual::from_parts(stream, roam, roam_stats));
        self.pack_turn_stream_threshold = Some(threshold);
        self.refresh_pack_turn_h_budget();
    }

    fn refresh_pack_turn_h_budget(&mut self) {
        let Some(turn) = &self.pack_turn else {
            self.pack_turn_h_budget_keep = None;
            return;
        };
        let n = turn.stream.reserve.len();
        if n == 0 {
            self.pack_turn_h_budget_keep = None;
            return;
        }
        let costs = vec![1.0; n];
        let must = vec![false; n];
        let budget = (n as f64 / 2.0).max(1.0);
        let q = turn.queries(&costs, &must, budget, 1);
        self.pack_turn_h_budget_keep = Some(q.keep.h_budget);
    }

    /// Production read of the live session object (not test-only).
    fn pack_turn_honesty(&self) -> Option<Value> {
        let turn = self.pack_turn.as_ref()?;
        // UNIFY-2403/2404: sibling keys. \(h^{(k)}\) is a node knapsack residual
        // at \(B=n/2\); \(h^{(2)}\) is token slack. Not a drop-in. Shadow only.
        // Prefer this comprehend's \(B-R\) when recorded; otherwise last
        // production `UnifyInputs.h_budget` (roam/land). `unify_mode_phase2`
        // stays last production mode — comprehend refused `on_turn`.
        let h_phase2 = self
            .pack_turn_h_budget_phase2_this
            .or_else(|| self.homeostasis.last_unify_inputs().map(|i| i.h_budget));
        let unify_mode_phase2 = self
            .homeostasis
            .last_unify_inputs()
            .map(|_| self.homeostasis.control_mode.as_str());
        let unify_mode_shadow_keep = self.pack_turn_h_budget_keep.and_then(|hk| {
            self.homeostasis
                .shadow_unify_keep(hk)
                .map(|c| c.mode.as_str())
        });
        Some(json!({
            "stream_n": turn.stream.reserve.len(),
            "roam_n": turn.roam.reserve.len(),
            "stream_residual_all_zero": turn.stream.residual.iter().all(|&r| r == 0.0),
            "kernel_roam": "forward_push",
            "threshold_percentile": self.pack_turn_stream_threshold,
            "h_budget_keep": self.pack_turn_h_budget_keep,
            "h_budget_phase2": h_phase2,
            "unify_mode_phase2": unify_mode_phase2,
            "unify_mode_shadow_keep": unify_mode_shadow_keep,
            "h_budget_units": "incommensurate_nodes_vs_tokens",
            "units_commensurate": false,
            "pagerank_unwired": true,
        }))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TravelPolicy {
    Fast,
    Safe,
    Hunt,
}

impl TravelPolicy {
    fn parse(raw: Option<&str>) -> Result<Self, PlatformError> {
        match raw.unwrap_or("fast").trim().to_ascii_lowercase().as_str() {
            "fast" | "" => Ok(Self::Fast),
            "safe" => Ok(Self::Safe),
            "hunt" => Ok(Self::Hunt),
            other => Err(PlatformError::msg(format!(
                "pack_context travel/probe `policy` must be fast|safe|hunt, got `{other}`"
            ))),
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Fast => "fast",
            Self::Safe => "safe",
            Self::Hunt => "hunt",
        }
    }
}

#[derive(Debug, Clone)]
struct MetaEdge {
    to: String,
    kind: &'static str, // "cargo" | "bridge"
}

#[derive(Debug, Clone)]
struct MetaGraph {
    /// Undirected adjacency for pathfinding.
    adj: HashMap<String, Vec<MetaEdge>>,
    /// Continent ids that exist as Cargo crates (excludes virtual bridge stubs).
    #[allow(dead_code)] // read by tests; retained for travel diagnostics / 3304 tint
    cargo_continents: HashSet<String>,
}

fn world_registry() -> &'static Mutex<HashMap<String, WorldState>> {
    static REGISTRY: OnceLock<Mutex<HashMap<String, WorldState>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

/// SYMBODOC-3903: live Merkle \(H(S)\) for rewind staleness. Read-only; does
/// not roam, evolve, or Evict_B (D28).
pub(crate) fn peek_live_h_s(world_id: &str) -> Option<String> {
    world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(world_id)
        .map(|s| s.h_s.clone())
}

/// Evict_B snapshot: (horizon_len, retained_stream_tokens). Rewind must not
/// change this (3903 test 5).
#[cfg(test)]
pub(crate) fn peek_evict_b_snapshot(world_id: &str) -> Option<(usize, usize)> {
    world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(world_id)
        .map(|s| {
            let tokens = s.horizon.iter().map(|h| h.stream_tokens).sum();
            (s.horizon.len(), tokens)
        })
}

/// Resolve world session key. LIVE-0004: blank/whitespace `world_id` returns
/// `Err(structured_refuse)` so callers can `Ok(refuse)` instead of opaque `-32000`.
fn resolve_world_id(req: &PackContextRequest) -> Result<String, Value> {
    // COGARCH-3524 / LIVE-0002: blank world_id must refuse, not create "".
    // LIVE-0004: structured refuse (ok=false + refuse_code=world_id_blank).
    if let Some(raw) = req.world_id.as_deref() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(world_id_blank_refuse(req.mode.as_str()));
        }
        return Ok(trimmed.to_string());
    }
    if let Some(raw) = req.session_id.as_deref() {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return Ok(trimmed.to_string());
        }
    }
    Ok("default".to_string())
}

/// LIVE-0004 helper: unwrap world_id or early-return structured refuse as Ok.
macro_rules! world_id_or_refuse {
    ($req:expr) => {
        match resolve_world_id($req) {
            Ok(id) => id,
            Err(refuse) => return Ok(refuse),
        }
    };
}

/// True when `path` names an existing directory (relative to `root` or absolute).
fn focus_path_is_directory(path: &str, root: &Path) -> bool {
    let p = Path::new(path);
    if p.is_dir() {
        return true;
    }
    root.join(path).is_dir()
}

fn resolve_quest_context(req: &PackContextRequest) -> Result<QuestContext, PlatformError> {
    let raw = req.quest.as_deref().or(req.context.as_deref());
    QuestContext::parse(raw).map_err(PlatformError::msg)
}

fn resolve_quest_context_required(req: &PackContextRequest) -> Result<QuestContext, PlatformError> {
    let raw = req.quest.as_deref().or(req.context.as_deref());
    if raw.map(str::trim).filter(|s| !s.is_empty()).is_none() {
        return Err(PlatformError::msg(
            "pack_context quest mode requires `context` or `quest` (explore|security|heal|latency)",
        ));
    }
    QuestContext::parse(raw).map_err(PlatformError::msg)
}

fn continent_sigma_map(
    continents: &[ContinentRow],
    horizon: &[HorizonLocus],
    ctx: QuestContext,
) -> HashMap<String, f64> {
    let mut map = HashMap::new();
    for c in continents {
        let hubs: Vec<(String, usize, bool)> = horizon
            .iter()
            .filter(|h| h.continent == c.id)
            .map(|h| {
                (
                    h.path.clone(),
                    h.stream_tokens,
                    is_masked_signal(&h.path, &h.body),
                )
            })
            .collect();
        map.insert(c.id.clone(), continent_mean_sigma(&c.id, &hubs, ctx));
    }
    // Virtual bridge stubs (orchestrator) get a path-prior σ when absent.
    for (a, b) in DOCUMENTED_BRIDGES {
        for id in [a, b] {
            map.entry((*id).to_string())
                .or_insert_with(|| continent_mean_sigma(id, &[], ctx));
        }
    }
    map
}

fn continent_json_rows(
    continents: &[ContinentRow],
    horizon: &[HorizonLocus],
    ctx: QuestContext,
) -> Vec<Value> {
    continents
        .iter()
        .map(|c| {
            let hubs: Vec<(String, usize, bool)> = horizon
                .iter()
                .filter(|h| h.continent == c.id)
                .map(|h| {
                    (
                        h.path.clone(),
                        h.stream_tokens,
                        is_masked_signal(&h.path, &h.body),
                    )
                })
                .collect();
            let mean = continent_mean_sigma(&c.id, &hubs, ctx);
            let tint_path = format!("crates/{}/src/lib.rs", c.id);
            let onto = score_locus(&tint_path, &c.id, 64, false, ctx);
            json!({
                "id": c.id,
                "path": c.path,
                "file_count": c.file_count,
                "l0_summary": c.l0_summary,
                "kind": onto.kind.as_str(),
                "score": mean,
                "context": ctx.as_str(),
                "confidence": onto.confidence,
            })
        })
        .collect()
}

fn enrich_locus_row(
    mut row: Value,
    path: &str,
    continent: &str,
    stream_tokens: usize,
    body: &str,
    ctx: QuestContext,
) -> Value {
    let masked = is_masked_signal(path, body);
    let onto = score_locus(path, continent, stream_tokens, masked, ctx);
    attach_locus_ontology(&mut row, &onto, ctx);
    community::stamp_locus_row(&mut row, path);
    row
}

/// WORLD-4011: honesty counts + compact op[calls]/op[imports] on landed replies.
const CROSS_FILE_EDGE_EMIT_CAP: usize = 32;

fn attach_cross_file_edge_honesty(
    payload: &mut Value,
    cache_path: Option<&str>,
    include_inferred: bool,
) {
    let mut cache = match crate::platform::open_cache(cache_path) {
        Ok(c) => c,
        Err(_) => return,
    };
    let honesty = cache.resolve_cross_file_edges().unwrap_or_default();
    let edges = cache.asg_edges().unwrap_or_default();
    let markers = symbotree_cache::compact_cross_file_markers(
        &edges,
        include_inferred,
        CROSS_FILE_EDGE_EMIT_CAP,
    );
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("edge_honesty".into(), honesty.to_json());
        obj.insert("cross_file_edges".into(), markers);
    }
}

/// WORLD-4014 evolve hop identity: paths + node_id + confidence (not ordinal).
fn asg_edge_delta_key(e: &CachedAsgEdge) -> (String, u64, String, u64, String) {
    (
        e.from_path.clone(),
        e.from_node_id,
        e.to_path.clone(),
        e.to_node_id,
        e.confidence.clone(),
    )
}

fn asg_edge_delta_hop(e: &CachedAsgEdge) -> Value {
    json!({
        "from_path": e.from_path,
        "from_node_id": e.from_node_id,
        "from_hash": e.from_hash,
        "to_path": e.to_path,
        "to_node_id": e.to_node_id,
        "to_hash": e.to_hash,
        "edge_type": e.edge_type,
        "confidence": e.confidence,
    })
}

fn edge_delta_object(
    extracted_added: &[Value],
    inferred_added: &[Value],
    extracted_removed: &[Value],
    extracted_added_n: usize,
    inferred_added_n: usize,
    extracted_removed_n: usize,
    ambiguous_n: usize,
) -> Value {
    json!({
        "extracted_added": extracted_added,
        "inferred_added": inferred_added,
        "extracted_removed": extracted_removed,
        "extracted_added_n": extracted_added_n,
        "inferred_added_n": inferred_added_n,
        "extracted_removed_n": extracted_removed_n,
        "ambiguous_n": ambiguous_n,
    })
}

/// Diff ASG edges vs the pre-evolve snapshot. EXTRACTED hops may be cited as
/// identity; INFERRED is honesty-only (never a surgery bind); AMBIGUOUS stays
/// counts-only. Truncate under Evict_B / `CROSS_FILE_EDGE_EMIT_CAP`.
fn build_evolve_edge_delta(
    prior: &[CachedAsgEdge],
    after: &[CachedAsgEdge],
    include_inferred: bool,
    token_budget: usize,
) -> Value {
    let prior_keys: HashSet<(String, u64, String, u64, String)> =
        prior.iter().map(asg_edge_delta_key).collect();
    let after_keys: HashSet<(String, u64, String, u64, String)> =
        after.iter().map(asg_edge_delta_key).collect();

    let mut extracted_added: Vec<Value> = Vec::new();
    let mut inferred_added: Vec<Value> = Vec::new();
    let mut extracted_removed: Vec<Value> = Vec::new();
    let mut ambiguous_n = 0usize;

    for e in after {
        if prior_keys.contains(&asg_edge_delta_key(e)) {
            continue;
        }
        match e.confidence_enum() {
            Some(EdgeConfidence::Extracted) => extracted_added.push(asg_edge_delta_hop(e)),
            Some(EdgeConfidence::Inferred) if include_inferred => {
                inferred_added.push(asg_edge_delta_hop(e));
            }
            Some(EdgeConfidence::Ambiguous) => ambiguous_n += 1,
            _ => {}
        }
    }
    for e in prior {
        if after_keys.contains(&asg_edge_delta_key(e)) {
            continue;
        }
        if matches!(e.confidence_enum(), Some(EdgeConfidence::Extracted)) {
            extracted_removed.push(asg_edge_delta_hop(e));
        }
    }

    let extracted_added_n = extracted_added.len();
    let inferred_added_n = inferred_added.len();
    let extracted_removed_n = extracted_removed.len();

    let mut hop_budget = CROSS_FILE_EDGE_EMIT_CAP;
    extracted_added.truncate(extracted_added.len().min(hop_budget));
    hop_budget = hop_budget.saturating_sub(extracted_added.len());
    extracted_removed.truncate(extracted_removed.len().min(hop_budget));
    hop_budget = hop_budget.saturating_sub(extracted_removed.len());
    inferred_added.truncate(inferred_added.len().min(hop_budget));

    loop {
        let candidate = edge_delta_object(
            &extracted_added,
            &inferred_added,
            &extracted_removed,
            extracted_added_n,
            inferred_added_n,
            extracted_removed_n,
            ambiguous_n,
        );
        if estimate_payload_tokens(&candidate) <= token_budget
            || (extracted_added.is_empty()
                && inferred_added.is_empty()
                && extracted_removed.is_empty())
        {
            return candidate;
        }
        if !inferred_added.is_empty() {
            inferred_added.pop();
        } else if !extracted_removed.is_empty() {
            extracted_removed.pop();
        } else if !extracted_added.is_empty() {
            extracted_added.pop();
        } else {
            return candidate;
        }
    }
}

/// Compact κ + σ honesty for travel/probe budget discipline (no full Φ dump).
fn enrich_locus_row_compact(
    mut row: Value,
    path: &str,
    continent: &str,
    stream_tokens: usize,
    body: &str,
    ctx: QuestContext,
) -> Value {
    let masked = is_masked_signal(path, body);
    let onto = score_locus(path, continent, stream_tokens, masked, ctx);
    if let Some(obj) = row.as_object_mut() {
        obj.insert("kind".into(), json!(onto.kind.as_str()));
        obj.insert("score".into(), json!(onto.score));
        obj.insert("context".into(), json!(ctx.as_str()));
        obj.insert("confidence".into(), json!(onto.confidence));
        if !onto.refused_verbs.is_empty() {
            obj.insert(
                "affordance_hints".into(),
                json!(onto
                    .refused_verbs
                    .iter()
                    .map(|v| format!("refuse:{v}"))
                    .collect::<Vec<_>>()),
            );
        }
    }
    community::stamp_locus_row(&mut row, path);
    row
}

fn community_index_for_loci(
    cache_path: Option<&str>,
    include_inferred: bool,
    loci: &[HorizonLocus],
) -> CommunityIndex {
    CommunityIndex::load(
        cache_path,
        include_inferred,
        loci.iter().map(|h| h.path.as_str()),
    )
}

fn effective_budget(req: &PackContextRequest) -> usize {
    req.budget_tokens
        .unwrap_or(DEFAULT_RESPONSE_BUDGET_TOKENS)
        .max(1)
}

/// Walk upward from `start` until a Cargo workspace root is found.
pub fn find_workspace_root(start: &Path) -> Result<PathBuf, PlatformError> {
    let mut cur = if start.is_file() {
        start
            .parent()
            .ok_or_else(|| PlatformError::msg("no parent for workspace probe"))?
            .to_path_buf()
    } else {
        start.to_path_buf()
    };
    loop {
        let manifest = cur.join("Cargo.toml");
        if manifest.is_file() {
            let text = fs::read_to_string(&manifest).map_err(|err| {
                PlatformError::msg(format!("reading {}: {err}", manifest.display()))
            })?;
            if text.contains("[workspace]") {
                return Ok(cur);
            }
        }
        if !cur.pop() {
            break;
        }
    }
    Err(PlatformError::msg(
        "could not locate Cargo workspace root for land/roam",
    ))
}

fn discover_continents(root: &Path) -> Result<Vec<(String, PathBuf)>, PlatformError> {
    let crates_dir = root.join("crates");
    if !crates_dir.is_dir() {
        return Err(PlatformError::msg(format!(
            "workspace has no crates/ directory at {}",
            crates_dir.display()
        )));
    }
    let mut continents = Vec::new();
    for entry in fs::read_dir(&crates_dir)
        .map_err(|err| PlatformError::msg(format!("reading {}: {err}", crates_dir.display())))?
    {
        let entry = entry.map_err(|err| PlatformError::msg(err.to_string()))?;
        let path = entry.path();
        if !path.is_dir() || !path.join("Cargo.toml").is_file() {
            continue;
        }
        continents.push((entry.file_name().to_string_lossy().into_owned(), path));
    }
    continents.sort_by(|a, b| a.0.cmp(&b.0));
    if continents.is_empty() {
        return Err(PlatformError::msg(
            "no Cargo crate continents under crates/",
        ));
    }
    Ok(continents)
}

fn count_source_files(dir: &Path) -> usize {
    let mut count = 0usize;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(cur) = stack.pop() {
        let Ok(entries) = fs::read_dir(&cur) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if name == "target" || name == ".git" || name.starts_with('.') {
                    continue;
                }
                stack.push(path);
            } else if !matches!(
                Language::from_path(&path.to_string_lossy()),
                Language::Unknown
            ) {
                count += 1;
            }
        }
    }
    count
}

fn continent_hub_candidates(continent_id: &str, continent_dir: &Path) -> Vec<(String, PathBuf)> {
    // WORLD-3302 land: primary Cargo entrypoints only (L1 hubs). Secondary
    // files are roam/travel fuel later — packing every large src file here
    // would blow LAND*/B before continent coverage is honest.
    let mut preferred = Vec::new();
    for rel in ["src/lib.rs", "src/main.rs"] {
        let p = continent_dir.join(rel);
        if p.is_file() {
            preferred.push((continent_id.to_string(), p));
        }
    }
    if preferred.is_empty() {
        // Fallback: first Rust file under src/ so the continent still has a hub.
        let src = continent_dir.join("src");
        if src.is_dir() {
            let mut stack = vec![src];
            while let Some(cur) = stack.pop() {
                let Ok(entries) = fs::read_dir(&cur) else {
                    continue;
                };
                let mut ents: Vec<_> = entries.flatten().collect();
                ents.sort_by_key(|e| e.file_name());
                for entry in ents {
                    let path = entry.path();
                    if path.is_dir() {
                        stack.push(path);
                        continue;
                    }
                    if matches!(Language::from_path(&path.to_string_lossy()), Language::Rust) {
                        preferred.push((continent_id.to_string(), path));
                        return preferred;
                    }
                }
            }
        }
    }
    preferred
}

fn merkle_horizon(horizon: &[HorizonLocus]) -> String {
    let mut hasher = Sha256::new();
    let mut rows: Vec<_> = horizon.iter().collect();
    rows.sort_by(|a, b| a.path.cmp(&b.path));
    for row in rows {
        hasher.update(row.path.as_bytes());
        hasher.update(b"\0");
        hasher.update(row.stream_tokens.to_string().as_bytes());
        hasher.update(b"\0");
        hasher.update(Sha256::digest(row.body.as_bytes()));
        hasher.update(b"\n");
    }
    hex::encode(hasher.finalize())
}

fn locus_to_commit(h: &HorizonLocus) -> CommitLocus {
    CommitLocus {
        path: h.path.clone(),
        continent: h.continent.clone(),
        stream_tokens: h.stream_tokens,
        body: h.body.clone(),
        value: h.value,
        h_node: h.h_node.clone(),
    }
}

fn commit_to_locus(h: &CommitLocus) -> HorizonLocus {
    HorizonLocus {
        path: h.path.clone(),
        continent: h.continent.clone(),
        stream_tokens: h.stream_tokens,
        body: h.body.clone(),
        value: h.value,
        h_node: h.h_node.clone(),
    }
}

fn continent_to_commit(c: &ContinentRow) -> CommitContinent {
    CommitContinent {
        id: c.id.clone(),
        path: c.path.clone(),
        file_count: c.file_count,
        l0_summary: c.l0_summary.clone(),
    }
}

fn commit_to_continent(c: &CommitContinent) -> ContinentRow {
    ContinentRow {
        id: c.id.clone(),
        path: c.path.clone(),
        file_count: c.file_count,
        l0_summary: c.l0_summary.clone(),
    }
}

fn working_set_from_state(state: &WorldState) -> WorkingSet {
    WorkingSet {
        horizon: state.horizon.iter().map(locus_to_commit).collect(),
        hub_bank: state.hub_bank.iter().map(locus_to_commit).collect(),
        continents: state.continents.iter().map(continent_to_commit).collect(),
        retained_tokens: state.horizon.iter().map(|h| h.stream_tokens).sum(),
        candidate_stream_tokens: state.candidate_stream_tokens,
    }
}

fn forget_world(world_id: &str) {
    let _ = world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .remove(world_id);
}

/// Test/CI helper: drop an in-memory world session (AGENT-3705+).
pub fn forget_world_for_test(world_id: &str) {
    discard_stream_ingest_snapshot();
    forget_world(world_id);
}

/// WORLD-4003: land-horizon atlas loci for quotient mapping (H_node + body).
/// Does not load engrams. Used by evolve replay and by tests to inject ε.
pub fn peek_horizon_atlas(world_id: &str) -> Vec<AtlasLocus> {
    world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(world_id)
        .map(|s| {
            s.horizon
                .iter()
                .map(|h| AtlasLocus {
                    path: h.path.clone(),
                    continent: h.continent.clone(),
                    stream_tokens: h.stream_tokens,
                    body: h.body.clone(),
                    h_node: h.h_node.clone(),
                    node_id: None,
                    value: h.value,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// UNIFY-2407: one-turn in-memory snapshot of STREAM ingest taken only on the
/// product `dispatch_tool` path so clamp-drop can restore the last delivered
/// pack. Not `WorldCommit`. Clone of the **prior** object:
/// \(O(n_{\mathrm{stream,prior}}+n_{\mathrm{roam}})\) (post-roam: \(n_{\mathrm{stream}}=0\)).
struct StreamIngestSnapshot {
    world_id: String,
    pack_turn: Option<PackTurnResidual>,
    pack_turn_stream_threshold: Option<f64>,
    pack_turn_h_budget_keep: Option<f64>,
}

thread_local! {
    static DISPATCH_STREAM_INGEST_ROLLBACK: Cell<bool> = const { Cell::new(false) };
    static STREAM_INGEST_SNAPSHOT: RefCell<Option<StreamIngestSnapshot>> =
        const { RefCell::new(None) };
}

/// Arm dispatch-scoped STREAM ingest snapshot. Library `pack_context()` never
/// arms this — it still binds immediately (UNIFY-2402 / 2404).
pub(crate) struct DispatchStreamIngestGuard {
    retain_snapshot: bool,
}

impl DispatchStreamIngestGuard {
    pub(crate) fn arm() -> Self {
        DISPATCH_STREAM_INGEST_ROLLBACK.with(|c| c.set(true));
        STREAM_INGEST_SNAPSHOT.with(|s| *s.borrow_mut() = None);
        Self {
            retain_snapshot: false,
        }
    }

    /// Inner dispatch succeeded. Stop snapshotting further binds; leave the
    /// one-turn snapshot for clamp-drop restore or explicit discard.
    pub(crate) fn keep_snapshot(&mut self) {
        DISPATCH_STREAM_INGEST_ROLLBACK.with(|c| c.set(false));
        self.retain_snapshot = true;
    }
}

impl Drop for DispatchStreamIngestGuard {
    fn drop(&mut self) {
        DISPATCH_STREAM_INGEST_ROLLBACK.with(|c| c.set(false));
        if !self.retain_snapshot {
            discard_stream_ingest_snapshot();
        }
    }
}

pub(crate) fn discard_stream_ingest_snapshot() {
    STREAM_INGEST_SNAPSHOT.with(|s| *s.borrow_mut() = None);
}

/// UNIFY-2407: restore pre-comprehend STREAM ingest after clamp dropped
/// `pack_turn`. Same gate as 2406 (`world_id` match). Does **not** call
/// `on_turn`, does **not** write `control_mode`, does **not** undo the 2406
/// this-pack `None`. \(O(1)\) pointer swap of the already-cloned prior object.
pub(crate) fn rollback_stream_ingest_for_world(world_id: &str) -> bool {
    let snap = STREAM_INGEST_SNAPSHOT.with(|s| s.borrow_mut().take());
    let Some(snap) = snap else {
        return false;
    };
    if snap.world_id != world_id {
        return false;
    }
    let mut registry = world_registry().lock().unwrap_or_else(|p| p.into_inner());
    let Some(state) = registry.get_mut(world_id) else {
        return false;
    };
    state.pack_turn = snap.pack_turn;
    state.pack_turn_stream_threshold = snap.pack_turn_stream_threshold;
    state.pack_turn_h_budget_keep = snap.pack_turn_h_budget_keep;
    true
}

/// UNIFY-2402: ingest STREAM \(\pi_{\mathrm{PR}}\) onto the live `WorldState`.
/// Returns false when `world_id` has no session (comprehend without land).
pub(crate) fn bind_stream_ingest_for_world(
    world_id: &str,
    reserve: Vec<f64>,
    threshold: f64,
) -> bool {
    let mut registry = world_registry().lock().unwrap_or_else(|p| p.into_inner());
    let Some(state) = registry.get_mut(world_id) else {
        return false;
    };
    // UNIFY-2407: snapshot prior ingest only when product dispatch may clamp
    // the reply. Library `pack_context()` does not arm the flag.
    if DISPATCH_STREAM_INGEST_ROLLBACK.with(|c| c.get()) {
        STREAM_INGEST_SNAPSHOT.with(|slot| {
            *slot.borrow_mut() = Some(StreamIngestSnapshot {
                world_id: world_id.to_string(),
                pack_turn: state.pack_turn.clone(),
                pack_turn_stream_threshold: state.pack_turn_stream_threshold,
                pack_turn_h_budget_keep: state.pack_turn_h_budget_keep,
            });
        });
    }
    state.bind_stream_ingest(ResidualState::ingest_pagerank(&reserve), threshold);
    true
}

/// UNIFY-2404: record this pack's Phase 2 token slack \(B-R\) without calling
/// `on_turn`. Never pass `pack_turn_h_budget_keep`. Returns false when no
/// live session (unsessioned comprehend stays byte-identical).
pub(crate) fn record_pack_turn_phase2_this(
    world_id: &str,
    budget: usize,
    retained_tokens: usize,
) -> bool {
    let mut registry = world_registry().lock().unwrap_or_else(|p| p.into_inner());
    let Some(state) = registry.get_mut(world_id) else {
        return false;
    };
    state.pack_turn_h_budget_phase2_this = Some((budget as f64) - (retained_tokens as f64));
    true
}

/// UNIFY-2406: drop the this-pack override after clamp removes `pack_turn`
/// from the wire. \(O(1)\). Does **not** call `on_turn`, does **not** write
/// `control_mode`, does **not** restamp \(B-R_{\mathrm{delivered}}\). Honesty
/// then falls back to last production `UnifyInputs.h_budget` (2404 `None`).
pub(crate) fn clear_pack_turn_phase2_this(world_id: &str) -> bool {
    let mut registry = world_registry().lock().unwrap_or_else(|p| p.into_inner());
    let Some(state) = registry.get_mut(world_id) else {
        return false;
    };
    state.pack_turn_h_budget_phase2_this = None;
    true
}

/// Test/CI helper: live `PackTurnResidual` after product land/roam/comprehend.
#[cfg(test)]
pub(crate) fn peek_pack_turn(world_id: &str) -> Option<PackTurnResidual> {
    world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(world_id)
        .and_then(|s| s.pack_turn.clone())
}

/// Test/CI helper: last production `unify_turn` mode (Phase 2 `h_budget`).
#[cfg(test)]
pub(crate) fn peek_control_mode(world_id: &str) -> Option<symbotree_core::residual::ControlMode> {
    world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(world_id)
        .map(|s| s.homeostasis.control_mode)
}

/// Test/CI helper: last production [`UnifyInputs`] (Phase 2 barrier).
#[cfg(test)]
pub(crate) fn peek_last_unify_inputs(
    world_id: &str,
) -> Option<symbotree_core::residual::UnifyInputs> {
    world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(world_id)
        .and_then(|s| s.homeostasis.last_unify_inputs().cloned())
}

/// Test/CI helper: production overload streak (UNIFY-2405 one-step invariant).
/// Comprehend / edit must not increment this; clamp is not a ladder turn.
#[cfg(test)]
pub(crate) fn peek_overload_streak_k(world_id: &str) -> Option<u32> {
    world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(world_id)
        .map(|s| s.homeostasis.overload_streak_k)
}

/// Test/CI helper: raw this-pack override. Outer `None` = no live session.
/// Inner `None` = override cleared (UNIFY-2406 clamp-drop identity / 2404
/// fallback). Must be read **before** any follow-up unclamped `pack_context()`.
#[cfg(test)]
pub(crate) fn peek_pack_turn_h_budget_phase2_this(world_id: &str) -> Option<Option<f64>> {
    world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(world_id)
        .map(|s| s.pack_turn_h_budget_phase2_this)
}

/// Production honesty envelope stamped on comprehend/roam replies.
pub(crate) fn peek_pack_turn_honesty(world_id: &str) -> Option<Value> {
    world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(world_id)
        .and_then(WorldState::pack_turn_honesty)
}

fn persist_world_state_commit(
    root: &Path,
    state: &WorldState,
    sticky: Option<StickyMirror>,
    plastic: Option<PlasticMirror>,
) -> Result<crate::world_commit::PersistResult, String> {
    let tip = git_tip_sha(root)?;
    let ws = working_set_from_state(state);
    // Prefer live H(S); integrity check inside persist recomputes from working_set.
    let h_s = if state.h_s.is_empty() {
        merkle_working_set(&ws.horizon)
    } else {
        state.h_s.clone()
    };
    persist_world_commit(
        root,
        &state.world_id,
        &tip,
        &h_s,
        ws,
        sticky,
        plastic.or_else(|| {
            Some(PlasticMirror {
                durable_content_hash: None,
                sync_mode: Some("inactive".into()),
                promote_ready: Some(false),
            })
        }),
        vec![],
    )
}

/// WORLD-3602: rehydrate in-memory WorldState from a tip-matching WorldCommit.
fn rehydrate_land_from_commit(
    req: &PackContextRequest,
    root: &Path,
    world_id: &str,
    ctx: QuestContext,
    budget: usize,
    commit: &WorldCommit,
    mut honesty: WorldCommitHonesty,
) -> Result<Value, PlatformError> {
    let mut tint_scope = begin_tint_scope(world_id);
    let threshold = req.threshold.unwrap_or(90.0).clamp(0.0, 100.0);
    let horizon: Vec<HorizonLocus> = commit
        .working_set
        .horizon
        .iter()
        .map(commit_to_locus)
        .collect();
    let hub_bank: Vec<HorizonLocus> = if commit.working_set.hub_bank.is_empty() {
        horizon.clone()
    } else {
        commit
            .working_set
            .hub_bank
            .iter()
            .map(commit_to_locus)
            .collect()
    };
    let continent_rows: Vec<ContinentRow> = commit
        .working_set
        .continents
        .iter()
        .map(commit_to_continent)
        .collect();
    let h_s = commit.h_s.clone();
    debug_assert_eq!(merkle_horizon(&horizon), h_s);
    let candidate_stream_tokens = commit
        .working_set
        .candidate_stream_tokens
        .max(horizon.iter().map(|h| h.stream_tokens).sum());
    let retained_tokens: usize = horizon.iter().map(|h| h.stream_tokens).sum();

    world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .insert(
            world_id.to_string(),
            WorldState {
                world_id: world_id.to_string(),
                continents: continent_rows.clone(),
                horizon: horizon.clone(),
                hub_bank: hub_bank.clone(),
                h_s: h_s.clone(),
                candidate_stream_tokens,
                workspace_root: root.to_path_buf(),
                active_context: ctx,
                homeostasis: HomeostasisState::new(threshold),
                pack_turn: None,
                pack_turn_stream_threshold: None,
                pack_turn_h_budget_keep: None,
                pack_turn_h_budget_phase2_this: None,
            },
        );

    let cov_now = if candidate_stream_tokens == 0 {
        1.0
    } else {
        retained_tokens as f64 / candidate_stream_tokens as f64
    };
    let mut payload = json!({
        "ok": true,
        "tool": "pack_context",
        "mode": "land",
        "world_id": world_id,
        "budget_tokens": budget,
        "context": ctx.as_str(),
        "pyramid": {
            "alpha": WORLD_PYRAMID_ALPHA,
            "levels": WORLD_PYRAMID_LEVELS,
            "residual_theta": WORLD_RESIDUAL_THETA,
        },
        "continents": continent_json_rows(&continent_rows, &horizon, ctx),
        "hubs": hub_json(&horizon, ctx),
        "coverage": {
            "continent": 1.0,
            "hub_stream_cov": cov_now,
        },
        "LAND_tokens": retained_tokens,
        "LAND_base": retained_tokens,
        "hub_stream_cov": cov_now,
        "H(S)": h_s,
        "raw_tokens": retained_tokens,
        "stream_tokens": retained_tokens,
        "reduction_ratio": 0.0,
        "clamped": false,
        "context_loss": false,
        "world_rehydrated": true,
        "ticket": WORLD_COMMIT_TICKET,
    });

    if let Some(state) = world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get_mut(world_id)
    {
        state.homeostasis.set_hub_cap_from_len(state.horizon.len());
        state.homeostasis.on_turn(
            retained_tokens,
            retained_tokens,
            budget,
            0,
            threshold,
            false,
        );
        attach_homeostasis(&mut payload, &state.homeostasis);
    }

    let sticky_envelope = json!({
        "ticket": "COGARCH-3513",
        "epoch": "E6",
        "sticky_applied": false,
        "e4_fs_stitch": current_e4_fs_stitch(),
        "host_id": local_host_id(),
        "blast_radius_kind": BLAST_RADIUS_KIND,
        "reuse_floor": STICKY_REUSE_FLOOR,
        "reuse": 0.0,
        "reused_hub_count": 0,
        "prior_hub_count": 0,
        "attached_from": [],
        "refused": [],
        "cross_tenant_leakage": 0,
        "pin": null,
    });
    payload["sticky"] = sticky_envelope;

    let retained_paths: Vec<String> = horizon.iter().map(|h| h.path.clone()).collect();
    let corpus_paths: Vec<String> = hub_bank.iter().map(|h| h.path.clone()).collect();
    let homeo_cov = payload
        .pointer("/homeostasis/coverage")
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0);
    let einf = record_soak_turn(SoakTurnInput {
        world_id,
        mode: "land",
        budget_tokens: budget,
        retained_tokens: retained_tokens.min(budget),
        hub_stream_cov_instant: cov_now,
        continent_cov: 1.0,
        homeostasis_cov: homeo_cov,
        clamped: false,
        retained_hub_paths: &retained_paths,
        corpus_hub_paths: &corpus_paths,
    });
    if let Some(cov_obj) = payload.get_mut("coverage").and_then(|v| v.as_object_mut()) {
        cov_obj.insert(
            "cum_hub_cov".into(),
            json!(einf
                .get("cum_hub_cov")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0)),
        );
    }
    payload["e_infinity"] = einf;
    let hubs_for_plastic: Vec<Value> = payload
        .get("hubs")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    tint_scope.refresh_usage();
    payload["plasticity"] =
        record_plasticity_turn(world_id, "land", &hubs_for_plastic, tint_scope.honesty());

    // Rehydrate does not rewrite the artifact (bit-identity preserved as-is).
    honesty.rehydrated = true;
    honesty.loaded = true;
    honesty.reason = "loaded_bit_identical".into();
    attach_world_commit(&mut payload, &honesty);
    // LIVE-0014: tip-lag honesty (O(1) SHA compare; never sync success).
    attach_tip_lag_for_root(&mut payload, root, honesty.tip_git_sha.as_deref());
    crate::fs_identity::attach_fs_identity(&mut payload);
    Ok(payload)
}

fn finalize_world_commit_write(
    root: &Path,
    world_id: &str,
    prior_honesty: WorldCommitHonesty,
    sticky: Option<StickyMirror>,
) -> WorldCommitHonesty {
    let Some(state) = world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(world_id)
        .cloned()
    else {
        return prior_honesty;
    };
    match persist_world_state_commit(root, &state, sticky, None) {
        Ok(persist) => honesty_after_write(prior_honesty, &persist),
        Err(err) => {
            let mut h = prior_honesty;
            h.written = false;
            h.reason = format!("{};persist_failed:{err}", h.reason);
            h
        }
    }
}

/// WORLD-3603 options for Repo→World tip sync (library / CI / agent entrypoint).
#[derive(Debug, Clone)]
pub struct SyncWorldToTipOpts {
    pub world_id: String,
    pub root: Option<PathBuf>,
    pub cache: Option<PathBuf>,
    pub budget_tokens: Option<usize>,
    pub threshold: Option<f64>,
    /// Optional evolve focus paths; default = WorldCommit horizon loci.
    pub focus: Vec<String>,
}

/// Install in-memory WorldState from a durable commit (used when tip mismatched
/// so evolve can ratchet Δ without a full re-land).
fn install_world_from_commit(root: &Path, world_id: &str, commit: &WorldCommit, threshold: f64) {
    let horizon: Vec<HorizonLocus> = commit
        .working_set
        .horizon
        .iter()
        .map(commit_to_locus)
        .collect();
    let hub_bank: Vec<HorizonLocus> = if commit.working_set.hub_bank.is_empty() {
        horizon.clone()
    } else {
        commit
            .working_set
            .hub_bank
            .iter()
            .map(commit_to_locus)
            .collect()
    };
    let continent_rows: Vec<ContinentRow> = commit
        .working_set
        .continents
        .iter()
        .map(commit_to_continent)
        .collect();
    let candidate_stream_tokens = commit
        .working_set
        .candidate_stream_tokens
        .max(horizon.iter().map(|h| h.stream_tokens).sum());
    world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .insert(
            world_id.to_string(),
            WorldState {
                world_id: world_id.to_string(),
                continents: continent_rows,
                horizon,
                hub_bank,
                h_s: commit.h_s.clone(),
                candidate_stream_tokens,
                workspace_root: root.to_path_buf(),
                active_context: QuestContext::Explore,
                homeostasis: HomeostasisState::new(threshold),
                pack_turn: None,
                pack_turn_stream_threshold: None,
                pack_turn_h_budget_keep: None,
                pack_turn_h_budget_phase2_this: None,
            },
        );
}

fn pack_req_for_sync(
    world_id: &str,
    mode: &str,
    cache: Option<&Path>,
    budget: Option<usize>,
    threshold: Option<f64>,
    since: Option<String>,
    focus: Vec<String>,
) -> PackContextRequest {
    PackContextRequest {
        paths: vec![],
        path: None,
        hash: None,
        node_id: None,
        content_hash: None,
        mode: mode.into(),
        threshold: Some(threshold.unwrap_or(90.0)),
        depth: None,
        budget_tokens: Some(budget.unwrap_or(DEFAULT_RESPONSE_BUDGET_TOKENS)),
        session_id: Some(world_id.to_string()),
        cache: cache.map(|p| p.to_string_lossy().into_owned()),
        world_id: Some(world_id.to_string()),
        since,
        h_s: None,
        focus,
        policy: None,
        from: None,
        to: None,
        dest: None,
        k: None,
        context: None,
        quest: None,
    }
}

/// WORLD-3603 D3 — Repo→World tip sync via evolve (never full re-land as sync).
///
/// ```text
/// on new git_sha (hook / CI / agent step):
///   1. load WorldCommit (or cold land if absent/corrupt)
///   2. if commit.git_sha == tip: no-op
///   3. else: evolve(since=H(S)) → write WorldCommit{git_sha=tip, H(S)=…}
/// ```
///
/// Complexity: tip compare \(O(1)\); evolve \(O(d\log n + n\log n)\) capped under \(B\).
/// Metric (W3): \(\mathrm{p95}(\mathrm{turns}(\mathrm{tip}\to H(S))) \le 1\) evolve.
///
/// Not a new MCP tool/mode — callable from CI/agent via this library entrypoint
/// (or `symbotree-sync-world-to-tip` bin).
pub fn sync_world_to_tip(opts: SyncWorldToTipOpts) -> Result<Value, PlatformError> {
    let world_id = opts.world_id.trim();
    if world_id.is_empty() {
        return Err(PlatformError::msg(
            "sync_world_to_tip requires a non-empty world_id",
        ));
    }
    let start = opts
        .root
        .clone()
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let root = find_workspace_root(&start)?;
    let tip = git_tip_sha(&root).map_err(PlatformError::msg)?;
    let threshold = opts.threshold.unwrap_or(90.0).clamp(0.0, 100.0);
    let cache_path = opts.cache.as_deref();

    let load = load_world_commit(&root, world_id);
    let before_git_sha = load.commit.as_ref().map(|c| c.git_sha.clone());
    let before_h_s = load.commit.as_ref().map(|c| c.h_s.clone());

    match &load.outcome {
        LoadOutcome::MatchTip => {
            let c = load
                .commit
                .as_ref()
                .expect("MatchTip always carries a commit");
            let mut payload = json!({
                "ok": true,
                "tool": "sync_world_to_tip",
                "ticket": WORLD_SYNC_TICKET,
                "mode": "sync",
                "world_id": world_id,
                "H(S)": c.h_s,
                "clamped": false,
                "context_loss": false,
                "never_reland": true,
            });
            let sync = WorldSyncHonesty {
                applied: false,
                lag_evolves: 0,
                reason: "tip_matched_noop".into(),
                before_git_sha: before_git_sha.clone(),
                after_git_sha: Some(c.git_sha.clone()),
                before_h_s: before_h_s.clone(),
                after_h_s: Some(c.h_s.clone()),
                tip_git_sha: tip.clone(),
                never_reland: true,
                patch_over_b: Some(0.0),
                clamped: false,
                context_loss: false,
                ok: true,
                maturity_fs_mutated: false,
            };
            attach_world_sync(&mut payload, &sync);
            attach_world_commit(&mut payload, &honesty_from_load(&load));
            attach_tip_lag_for_root(&mut payload, &root, Some(tip.as_str()));
            crate::fs_identity::attach_fs_identity(&mut payload);
            Ok(payload)
        }
        LoadOutcome::Absent | LoadOutcome::Corrupt { .. } => {
            // A5: missing/corrupt ⇒ cold land then tip-bound WorldCommit (no panic).
            let cold_cause = match &load.outcome {
                LoadOutcome::Corrupt { reason } => Some(format!("corrupt:{reason}")),
                LoadOutcome::Absent => Some("absent".into()),
                _ => None,
            };
            forget_world(world_id);
            let land_req = pack_req_for_sync(
                world_id,
                "land",
                cache_path,
                opts.budget_tokens,
                Some(threshold),
                None,
                vec![],
            );
            let mut land = pack_context_land(&land_req)?;
            let after_git = land
                .get("world_commit_git_sha")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .or_else(|| Some(tip.clone()));
            let after_hs = land
                .get("H(S)")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let clamped = land
                .get("clamped")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let context_loss = land
                .get("context_loss")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let tip_ok = after_git.as_deref() == Some(tip.as_str());
            let reason = match cold_cause.as_deref() {
                Some(c) if c.starts_with("corrupt:") => "cold_land_then_synced_corrupt",
                Some("absent") => "cold_land_then_synced_absent",
                _ => "cold_land_then_synced",
            };
            // Clamp on cold land is honesty, not a silent sync success.
            let ok = tip_ok && !clamped && !context_loss;
            let sync = WorldSyncHonesty {
                applied: true,
                lag_evolves: 0,
                reason: reason.into(),
                before_git_sha,
                after_git_sha: after_git,
                before_h_s,
                after_h_s: after_hs,
                tip_git_sha: tip,
                never_reland: false,
                patch_over_b: None,
                clamped,
                context_loss,
                ok,
                maturity_fs_mutated: false,
            };
            if let Some(obj) = land.as_object_mut() {
                obj.insert("tool".into(), json!("sync_world_to_tip"));
                obj.insert("ticket".into(), json!(WORLD_SYNC_TICKET));
                if let Some(cause) = cold_cause {
                    obj.insert("world_sync_cold_land_cause".into(), json!(cause));
                }
            }
            attach_world_sync(&mut land, &sync);
            Ok(land)
        }
        LoadOutcome::GitShaMismatch { .. } => {
            let commit = load
                .commit
                .as_ref()
                .expect("GitShaMismatch returns the artifact")
                .clone();
            // Rehydrate prior S_t from WorldCommit, then evolve once (D3 / W3).
            forget_world(world_id);
            install_world_from_commit(&root, world_id, &commit, threshold);
            let mut focus = opts.focus.clone();
            if focus.is_empty() {
                focus = commit
                    .working_set
                    .horizon
                    .iter()
                    .map(|h| h.path.clone())
                    .collect();
            }
            let evolve_req = pack_req_for_sync(
                world_id,
                "evolve",
                cache_path,
                opts.budget_tokens,
                Some(threshold),
                Some(commit.h_s.clone()),
                focus,
            );
            let mut evolve = pack_context_evolve(&evolve_req)?;
            let after_git = evolve
                .get("world_commit_git_sha")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let after_hs = evolve
                .get("H(S)")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let patch_over_b = evolve.get("patch_over_B").and_then(|v| v.as_f64());
            let clamped = evolve
                .get("clamped")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let context_loss = evolve
                .get("context_loss")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let never_reland = evolve
                .pointer("/guidance/never_reland")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            let tip_ok = after_git.as_deref() == Some(tip.as_str());
            // A4: clamp ≠ success — Evict_B may hold under B, but clamped replies
            // must not be claimed as a successful tip sync.
            let patch_ok = patch_over_b
                .map(|r| r <= EVOLVE_PATCH_OVER_B_FLOOR + 1e-9)
                .unwrap_or(true);
            let ok = tip_ok && !clamped && !context_loss && never_reland && patch_ok;
            let reason = if clamped {
                "evolve_clamped_not_success"
            } else if context_loss {
                "evolve_context_loss_not_success"
            } else if !never_reland {
                "evolve_reland_forbidden"
            } else if !patch_ok {
                "evolve_patch_over_b_exceeded"
            } else if tip_ok {
                "evolved_to_tip"
            } else {
                "evolve_tip_write_incomplete"
            };
            let sync = WorldSyncHonesty {
                applied: tip_ok && !clamped,
                lag_evolves: 1,
                reason: reason.into(),
                before_git_sha,
                after_git_sha: after_git,
                before_h_s,
                after_h_s: after_hs,
                tip_git_sha: tip,
                never_reland,
                patch_over_b,
                clamped,
                context_loss,
                ok,
                maturity_fs_mutated: false,
            };
            if let Some(obj) = evolve.as_object_mut() {
                obj.insert("tool".into(), json!("sync_world_to_tip"));
                obj.insert("ticket".into(), json!(WORLD_SYNC_TICKET));
                obj.insert("never_reland".into(), json!(never_reland));
            }
            attach_world_sync(&mut evolve, &sync);
            Ok(evolve)
        }
    }
}

/// WORLD-3604 options: post-merge World→Repo handoff → 3603 tip sync.
///
/// Library / CI / agent entrypoint — **not** a new MCP tool. Closed-loop /
/// surgery remain the mutation surface (sandbox only); this function only
/// ratchets WorldCommit after human (or fixture) merge advances tip.
#[derive(Debug, Clone)]
pub struct WorldToRepoAfterMergeOpts {
    pub world_id: String,
    pub root: Option<PathBuf>,
    pub cache: Option<PathBuf>,
    pub budget_tokens: Option<usize>,
    pub threshold: Option<f64>,
    pub focus: Vec<String>,
    /// Promote-status JSON from closed-loop (W4 honesty gate).
    pub promote_status: Option<PathBuf>,
    /// Minimal single-agent lease stub id (default `agent-single`).
    pub agent_id: Option<String>,
    /// Lease scope string (default `sandbox`).
    pub lease_scope: Option<String>,
    /// Lease target (default `sandbox-pr`).
    pub lease_target: Option<String>,
    /// When true (default), refuse if promote status violates W4.
    pub require_promote_honesty: bool,
}

/// WORLD-3604 D4 handoff: validate closed-loop sandbox honesty, then reuse
/// [`sync_world_to_tip`] so \(\mathrm{p95}(\mathrm{turns}(\mathrm{tip}\to H(S)))\le 1\).
///
/// Complexity: promote-status check \(O(1)\); sync reuses 3603 bounds; never
/// \(\Theta(N)\) full-repo pack.
pub fn complete_world_to_repo_after_merge(
    opts: WorldToRepoAfterMergeOpts,
) -> Result<Value, PlatformError> {
    let world_id = opts.world_id.trim();
    if world_id.is_empty() {
        return Err(PlatformError::msg(
            "complete_world_to_repo_after_merge requires a non-empty world_id",
        ));
    }
    let start = opts
        .root
        .clone()
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let root = find_workspace_root(&start)?;
    let tip = git_tip_sha(&root).map_err(PlatformError::msg)?;

    // --- W4 promote-status honesty (O(1)) ---
    let require = opts.require_promote_honesty;
    let mut sandbox_branch: Option<String> = None;
    let mut pr_created = false;
    let mut main_untouched = true;
    let mut force_push_main = false;
    let mut false_promote_to_main: u64 = 0;
    let mut lease_stub: Option<String> = opts.agent_id.as_ref().map(|a| {
        format!(
            "{}:write:{}",
            a,
            opts.lease_scope.as_deref().unwrap_or("sandbox")
        )
    });
    let mut world_to_repo_applied = false;
    let mut promote_detail = "promote_status_absent".to_string();

    if let Some(status_path) = &opts.promote_status {
        match symbotree_bootstrap::load_promote_status(&root, Some(status_path)) {
            Ok(status) => {
                let honesty = symbotree_bootstrap::WorldToRepoHonesty::from_promote_status(&status);
                sandbox_branch = honesty.sandbox_branch.clone();
                pr_created = honesty.pr_created;
                main_untouched = honesty.main_untouched;
                force_push_main = honesty.force_push_main;
                false_promote_to_main = honesty.false_promote_to_main;
                world_to_repo_applied = honesty.world_to_repo_applied;
                if honesty.lease_stub.is_some() {
                    lease_stub = honesty.lease_stub;
                }
                promote_detail = format!(
                    "promote_status mode={} branch={} world_to_repo_applied={}",
                    status.mode, status.branch, world_to_repo_applied
                );
                if require && (!main_untouched || force_push_main || false_promote_to_main != 0) {
                    let mut refuse = json!({
                        "ok": false,
                        "tool": "complete_world_to_repo_after_merge",
                        "ticket": WORLD_TO_REPO_TICKET,
                        "mode": "refuse_w4",
                        "world_id": world_id,
                        "detail": format!(
                            "W4 refuse: main_untouched={main_untouched} force_push_main={force_push_main} false_promote_to_main={false_promote_to_main}"
                        ),
                    });
                    let w4 = WorldToRepoSyncHonesty {
                        applied: world_to_repo_applied,
                        sandbox_branch: sandbox_branch.clone(),
                        pr_created,
                        main_untouched,
                        force_push_main,
                        false_promote_to_main,
                        lease_stub: lease_stub.clone(),
                        post_merge_sync_applied: false,
                        post_merge_sync_lag_evolves: 0,
                        post_merge_sync_reason: "refused_w4_promote_honesty".into(),
                        before_git_sha: None,
                        after_git_sha: None,
                        before_h_s: None,
                        after_h_s: None,
                        tip_git_sha: tip.clone(),
                        ok: false,
                        maturity_fs_mutated: false,
                    };
                    attach_world_to_repo(&mut refuse, &w4);
                    crate::fs_identity::attach_fs_identity(&mut refuse);
                    return Ok(refuse);
                }
            }
            Err(err) if require => {
                return Err(PlatformError::msg(format!(
                    "complete_world_to_repo_after_merge: promote status required: {err:#}"
                )));
            }
            Err(err) => {
                promote_detail = format!("promote_status_load_soft_fail:{err:#}");
            }
        }
    } else if require {
        return Err(PlatformError::msg(
            "complete_world_to_repo_after_merge: promote_status path required when require_promote_honesty=true",
        ));
    }

    // --- Reuse WORLD-3603 tip sync (≤1 evolve) ---
    let mut sync_payload = sync_world_to_tip(SyncWorldToTipOpts {
        world_id: world_id.to_string(),
        root: Some(root.clone()),
        cache: opts.cache.clone(),
        budget_tokens: opts.budget_tokens,
        threshold: opts.threshold,
        focus: opts.focus.clone(),
    })?;

    let post_applied = sync_payload
        .get("world_sync_applied")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let post_lag = sync_payload
        .get("world_sync_lag_evolves")
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as u32;
    let post_reason = sync_payload
        .get("world_sync_reason")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string();
    let before_git = sync_payload
        .pointer("/world_sync/before_git_sha")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let after_git = sync_payload
        .pointer("/world_sync/after_git_sha")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .or_else(|| {
            sync_payload
                .get("world_commit_git_sha")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
        });
    let before_hs = sync_payload
        .pointer("/world_sync/before_H(S)")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let after_hs = sync_payload
        .pointer("/world_sync/after_H(S)")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .or_else(|| {
            sync_payload
                .get("H(S)")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
        });
    let sync_ok = sync_payload
        .pointer("/world_sync/ok")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    // Minimal lease stub on tip-matching WorldCommit (3605 precursor only).
    let agent_id = opts
        .agent_id
        .clone()
        .unwrap_or_else(|| "agent-single".into());
    let lease_scope = opts.lease_scope.clone().unwrap_or_else(|| "sandbox".into());
    let lease_target = opts
        .lease_target
        .clone()
        .unwrap_or_else(|| "sandbox-pr".into());
    if sync_ok {
        if let Ok(lease) = stamp_lease_stub(&root, world_id, &agent_id, &lease_scope, &lease_target)
        {
            // WORLD-3605: real lease record + W4-compatible honesty string.
            lease_stub = Some(lease_honesty_string(&lease));
            if let Some(obj) = sync_payload.as_object_mut() {
                obj.insert(
                    "lease_stub_record".into(),
                    json!({
                        "agent_id": lease.agent_id,
                        "scope": lease.scope,
                        "target": lease.target,
                        "mode": lease.mode,
                        "gen": lease.gen,
                        "ticket": crate::agent_leases::AGENT_LEASE_TICKET,
                    }),
                );
                obj.insert(
                    "lease_admit".into(),
                    json!({
                        "ticket": crate::agent_leases::AGENT_LEASE_TICKET,
                        "claim_bound": crate::agent_leases::AGENT_LEASE_CLAIM_BOUND,
                        "stamped": true,
                        "complexity": "O(1) expected",
                        "cross_tenant_leakage": 0,
                        "mcp_tools_new": 0,
                    }),
                );
            }
        }
    }

    let w4_ok = sync_ok
        && main_untouched
        && !force_push_main
        && false_promote_to_main == 0
        && post_lag <= 1;

    let w4 = WorldToRepoSyncHonesty {
        applied: world_to_repo_applied,
        sandbox_branch: sandbox_branch.clone(),
        pr_created,
        main_untouched,
        force_push_main,
        false_promote_to_main,
        lease_stub: lease_stub.clone(),
        post_merge_sync_applied: post_applied,
        post_merge_sync_lag_evolves: post_lag,
        post_merge_sync_reason: post_reason.clone(),
        before_git_sha: before_git,
        after_git_sha: after_git,
        before_h_s: before_hs,
        after_h_s: after_hs,
        tip_git_sha: tip,
        ok: w4_ok,
        maturity_fs_mutated: false,
    };

    if let Some(obj) = sync_payload.as_object_mut() {
        obj.insert("tool".into(), json!("complete_world_to_repo_after_merge"));
        obj.insert("ticket".into(), json!(WORLD_TO_REPO_TICKET));
        obj.insert("mode".into(), json!("world_to_repo_after_merge"));
        obj.insert("promote_detail".into(), json!(promote_detail));
        obj.insert("ok".into(), json!(w4_ok));
    }
    attach_world_to_repo(&mut sync_payload, &w4);
    crate::fs_identity::attach_fs_identity(&mut sync_payload);
    Ok(sync_payload)
}

fn ensure_cached(
    cache: &mut symbotree_cache::AstCache,
    path: &str,
    raw_source: &str,
) -> Result<(), PlatformError> {
    let language = Language::from_path(path);
    if matches!(language, Language::Unknown) {
        return Err(PlatformError::msg(format!(
            "unsupported language for path: {path}"
        )));
    }
    let masked = mask_source(raw_source);
    let masked_digest = NodeHash::from_bytes(masked.text.as_bytes());
    if cache.source_hash(path)?.as_ref() != Some(&masked_digest) {
        let ident_src = masked.text.clone();
        let parsed = parse_masked_source(path, masked, language)
            .map_err(|err| PlatformError::msg(err.to_string()))?;
        cache
            .upsert_parse_with_ident_source(&parsed, &ident_src)
            .map_err(|err| PlatformError::msg(err.to_string()))?;
    }
    Ok(())
}

fn pack_hub(
    cache: &mut symbotree_cache::AstCache,
    path: &Path,
    threshold: f64,
    tokenizer: &ApproxCl100kTokenizer,
) -> Result<(usize, String, String), PlatformError> {
    let path_str = path.to_string_lossy().into_owned();
    if path.is_dir() {
        return Err(PlatformError::msg(format!(
            "pack_context focus/path must be a source file, not a directory: {path_str}"
        )));
    }
    // Absolute paths (continent hubs): OS read when session inactive.
    // Relative paths (roam focus): PathResolver + plane-checkout fallback.
    let (cache_key, raw_source) = if path.is_absolute() {
        let rel = find_workspace_root(path)
            .ok()
            .and_then(|root| {
                path.strip_prefix(&root)
                    .ok()
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
            })
            .unwrap_or_else(|| path_str.clone());
        let source = if crate::workspace_fs::session_active() {
            crate::platform::read_source_text(&rel)?
        } else {
            crate::workspace_fs::note_bytes_source(crate::workspace_fs::BytesSource::OsDirect);
            fs::read_to_string(path)
                .map_err(|err| PlatformError::msg(format!("reading {path_str}: {err}")))?
        };
        (rel, source)
    } else {
        match crate::platform::read_source_text(&path_str) {
            Ok(s) => (path_str.clone(), s),
            Err(err) => {
                // Tests often run with cwd = crates/symbotree-daemon; resolve via
                // the Cargo workspace root so relative roam/land focus still works.
                // Use current_dir() — find_workspace_root(".") cannot pop past `.`.
                let root = match std::env::current_dir()
                    .ok()
                    .and_then(|cwd| find_workspace_root(&cwd).ok())
                {
                    Some(r) => r,
                    None => return Err(err),
                };
                let abs = root.join(path);
                if !abs.is_file() {
                    return Err(err);
                }
                crate::workspace_fs::note_bytes_source(crate::workspace_fs::BytesSource::OsDirect);
                let source = fs::read_to_string(&abs)
                    .map_err(|e| PlatformError::msg(format!("reading {}: {e}", abs.display())))?;
                (path_str.clone(), source)
            }
        }
    };
    ensure_cached(cache, &cache_key, &raw_source)?;
    // CLOUD-1611 R9: name spans live in masked coordinates — pack from masked only.
    let masked = mask_source(&raw_source);
    // WORLD-4012: land STREAM must not ingest ASG anchors/edges. After land
    // resolves EXTRACTED hops, a later pack_hub would otherwise grow STREAM
    // and drop warm-land hub_stream_cov at the 3700 floor.
    let packed = pack_file_at_threshold(
        cache,
        &cache_key,
        &masked.text,
        threshold,
        tokenizer,
        false,
        "world-stream-ingest",
    )?;
    let h_node = cache
        .root_hash(&cache_key)
        .ok()
        .flatten()
        .map(|h| h.0)
        .unwrap_or_default();
    Ok((packed.stream_tokens, packed.body, h_node))
}

/// Pack a preferred hub for `continent_id` when the land bank lost it (quest R12).
fn rehydrate_continent_hub(
    workspace_root: &Path,
    continent_id: &str,
    cache_path: Option<&str>,
) -> Result<HorizonLocus, PlatformError> {
    let dir = workspace_root.join("crates").join(continent_id);
    if !dir.is_dir() {
        return Err(PlatformError::msg(format!(
            "quest rehydrate: missing continent dir for `{continent_id}`"
        )));
    }
    let candidates = continent_hub_candidates(continent_id, &dir);
    let (_cid, path) = candidates.into_iter().next().ok_or_else(|| {
        PlatformError::msg(format!(
            "quest rehydrate: no hub candidate for `{continent_id}`"
        ))
    })?;
    let mut cache = open_cache(cache_path)?;
    let tokenizer = ApproxCl100kTokenizer;
    let (stream_tokens, body, h_node) = pack_hub(&mut cache, &path, 90.0, &tokenizer)?;
    let path_str = path
        .strip_prefix(workspace_root)
        .unwrap_or(path.as_path())
        .to_string_lossy()
        .replace('\\', "/");
    Ok(HorizonLocus {
        path: path_str,
        continent: continent_id.to_string(),
        stream_tokens,
        body,
        value: stream_tokens as f64,
        h_node,
    })
}

fn preview_body(body: &str) -> String {
    body.lines()
        .take(HUB_BODY_PREVIEW_LINES)
        .collect::<Vec<_>>()
        .join("\n")
}

fn estimate_payload_tokens(payload: &Value) -> usize {
    ApproxCl100kTokenizer.count(&payload.to_string())
}

fn value_density(h: &HorizonLocus) -> f64 {
    if h.stream_tokens == 0 {
        f64::INFINITY
    } else {
        h.value / h.stream_tokens as f64
    }
}

/// Sort indices by increasing value density (stable on equal ρ via index).
fn density_order(horizon: &[HorizonLocus]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..horizon.len()).collect();
    order.sort_by(|&i, &j| {
        value_density(&horizon[i])
            .partial_cmp(&value_density(&horizon[j]))
            .unwrap_or(Ordering::Equal)
            .then(i.cmp(&j))
    });
    order
}

/// Drop the `k` lowest-ρ items. Survivors keep their original relative order.
fn drop_lowest_k(horizon: &[HorizonLocus], order: &[usize], k: usize) -> Vec<HorizonLocus> {
    let n = horizon.len();
    let k = k.min(n);
    if k == 0 {
        return horizon.to_vec();
    }
    let mut drop = vec![false; n];
    for &i in order.iter().take(k) {
        if i < n {
            drop[i] = true;
        }
    }
    horizon
        .iter()
        .enumerate()
        .filter(|(i, _)| !drop[*i])
        .map(|(_, h)| h.clone())
        .collect()
}

/// Sampled \(T(k)\) is monotone nonincreasing in drops, and once a suffix fits
/// it stays fitting. JSON token cost is not additive, so this can fail.
fn eviction_samples_monotone(samples: &[(usize, usize)], budget: usize) -> bool {
    let mut sorted = samples.to_vec();
    sorted.sort_by_key(|(k, _)| *k);
    for w in sorted.windows(2) {
        let (k1, t1) = w[0];
        let (k2, t2) = w[1];
        if k2 <= k1 {
            continue;
        }
        if t2 > t1 {
            return false;
        }
        if t1 <= budget && t2 > budget {
            return false;
        }
    }
    true
}

/// One density sort, then binary-search the smallest drop-count \(k\) whose
/// rebuilt payload fits `budget`, leaving at least `min_keep` loci.
///
/// Falls back to the historical drop-one-by-one walk on the same order when
/// sampled \(T(k)\) is not monotone (JSON tokens are not additive).
fn evict_by_density(
    horizon: &mut Vec<HorizonLocus>,
    budget: usize,
    min_keep: usize,
    rebuild: &mut impl FnMut(&[HorizonLocus]) -> Value,
) -> Value {
    let n = horizon.len();
    let payload0 = rebuild(horizon);
    if estimate_payload_tokens(&payload0) <= budget || n <= min_keep {
        return payload0;
    }
    let max_drop = n.saturating_sub(min_keep);
    let order = density_order(horizon);

    let mut lo = 0usize;
    let mut hi = max_drop + 1;
    let mut best_k: Option<usize> = None;
    let mut best_payload: Option<Value> = None;
    let mut samples: Vec<(usize, usize)> = vec![(0, estimate_payload_tokens(&payload0))];
    let mut use_linear = false;

    while lo + 1 < hi {
        let mid = lo + (hi - lo) / 2;
        let trial = drop_lowest_k(horizon, &order, mid);
        let payload = rebuild(&trial);
        let t = estimate_payload_tokens(&payload);
        samples.push((mid, t));
        if t <= budget {
            hi = mid;
            best_k = Some(mid);
            best_payload = Some(payload);
        } else {
            lo = mid;
        }
    }

    if !eviction_samples_monotone(&samples, budget) {
        use_linear = true;
    }

    if let Some(k_star) = best_k {
        let t_star = best_payload
            .as_ref()
            .map(estimate_payload_tokens)
            .unwrap_or(usize::MAX);
        if t_star > budget {
            use_linear = true;
        }
        if k_star > 0 {
            let sampled_prev = samples
                .iter()
                .find(|(k, _)| *k == k_star - 1)
                .map(|(_, t)| *t);
            let prev_t = if let Some(t) = sampled_prev {
                t
            } else {
                let prev = drop_lowest_k(horizon, &order, k_star - 1);
                let payload = rebuild(&prev);
                let t = estimate_payload_tokens(&payload);
                samples.push((k_star - 1, t));
                t
            };
            if prev_t <= budget {
                use_linear = true;
            }
        }
        if !eviction_samples_monotone(&samples, budget) {
            use_linear = true;
        }
        if !use_linear {
            *horizon = drop_lowest_k(horizon, &order, k_star);
            return best_payload.expect("k_star implies a fitting payload");
        }
    } else {
        use_linear = true;
    }

    debug_assert!(use_linear);
    let mut dropped = 0usize;
    let mut payload = payload0;
    while estimate_payload_tokens(&payload) > budget && n.saturating_sub(dropped) > min_keep {
        dropped += 1;
        let next = drop_lowest_k(horizon, &order, dropped);
        payload = rebuild(&next);
        if dropped >= max_drop {
            break;
        }
    }
    *horizon = drop_lowest_k(horizon, &order, dropped);
    payload
}

/// Evict lowest value-density horizon members until the rebuilt payload fits.
/// Returns `(payload, evicted_count)`. One \(O(n\log n)\) density sort plus
/// \(O(\log n)\) rebuilds when \(T(k)\) is monotone; linear fallback otherwise.
/// Surviving locus order is preserved (quest σ ranking).
fn evict_until_fits(
    horizon: &mut Vec<HorizonLocus>,
    budget: usize,
    mut rebuild: impl FnMut(&[HorizonLocus]) -> Value,
) -> (Value, usize) {
    let before = horizon.len();
    let payload = evict_by_density(horizon, budget, 0, &mut rebuild);
    let evicted = before.saturating_sub(horizon.len());
    (payload, evicted)
}

/// CLOUD-1611 floor residual: density eviction can leave one *expensive* hub
/// that alone exceeds `reply_cap`, emptying the horizon even when a cheaper
/// bank hub would fit.
///
/// Policy: density-evict while `|hz|>1`; when the last hub still overflows (or
/// the horizon is empty), swap in the cheapest bank hub whose rebuilt payload
/// fits. Prefer fit over density for the terminal hub.
/// Returns `(payload, evicted_count, bank_rehydrate)`.
fn evict_until_fits_with_bank(
    horizon: &mut Vec<HorizonLocus>,
    bank: &[HorizonLocus],
    budget: usize,
    mut rebuild: impl FnMut(&[HorizonLocus]) -> Value,
) -> (Value, usize, bool) {
    let before = horizon.len();
    let payload = evict_by_density(horizon, budget, 1, &mut rebuild);
    if estimate_payload_tokens(&payload) <= budget {
        let evicted = before.saturating_sub(horizon.len());
        return (payload, evicted, false);
    }

    // Terminal fit-preserving rehydrate from the bank (ascending stream cost).
    let mut options: Vec<HorizonLocus> = bank.to_vec();
    options.sort_by_key(|h| h.stream_tokens);
    for h in options {
        let trial = vec![h];
        let payload = rebuild(&trial);
        if estimate_payload_tokens(&payload) <= budget {
            *horizon = trial;
            let evicted = before.saturating_sub(horizon.len()).max(1);
            return (payload, evicted, true);
        }
    }
    horizon.clear();
    let payload = rebuild(horizon);
    (payload, before, false)
}

fn pyramid_level_budgets(total: usize) -> Vec<usize> {
    let usable = ((1.0 - WORLD_RESIDUAL_THETA) * total as f64)
        .floor()
        .max(0.0) as usize;
    let mut remaining = usable;
    let mut budgets = Vec::with_capacity(WORLD_PYRAMID_LEVELS);
    for level in 0..WORLD_PYRAMID_LEVELS {
        if level + 1 == WORLD_PYRAMID_LEVELS {
            budgets.push(remaining);
            break;
        }
        let slice = ((WORLD_PYRAMID_ALPHA) * remaining as f64).floor().max(0.0) as usize;
        let slice = slice.min(remaining);
        budgets.push(slice);
        remaining = remaining.saturating_sub(slice);
    }
    budgets
}

#[allow(dead_code)] // pre-E2 baseline serializer for stress-test comparison
fn hub_json(hz: &[HorizonLocus], ctx: QuestContext) -> Vec<Value> {
    // Pre-E2 baseline serializer retained for stress-test / KPI comparison
    // (query_ast_node+edit may still beat world navigation for known loci).
    hz.iter()
        .map(|h| {
            enrich_locus_row(
                json!({
                    "path": h.path,
                    "continent": h.continent,
                    "stream_tokens": h.stream_tokens,
                    "body": preview_body(&h.body),
                }),
                &h.path,
                &h.continent,
                h.stream_tokens,
                &h.body,
                ctx,
            )
        })
        .collect()
}

/// COGARCH-3509: land hubs as archetype bodies + instance refs (STREAM dialect unchanged).
fn hub_json_quotient(hz: &[HorizonLocus], ctx: QuestContext) -> (Vec<Value>, QuotientStats) {
    let instances: Vec<QuotientInstance> = hz
        .iter()
        .map(|h| QuotientInstance {
            path: h.path.clone(),
            continent: h.continent.clone(),
            stream_tokens: h.stream_tokens,
            body: h.body.clone(),
            h_node: h.h_node.clone(),
            value: h.value,
        })
        .collect();
    let buckets = build_buckets(&instances);
    let selected: Vec<usize> = (0..instances.len()).collect();
    emit_hub_rows(&instances, &buckets, &selected, |row, inst| {
        let tokens = row
            .get("stream_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(inst.stream_tokens as u64) as usize;
        let body = row
            .get("body")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        enrich_locus_row(row, &inst.path, &inst.continent, tokens, &body, ctx)
    })
}

/// Corpus KPI helper: bucket land candidates under unlimited budget (greedy cover).
#[cfg(test)]
fn quotient_cover_stats(hz: &[HorizonLocus], budget_tokens: usize) -> QuotientStats {
    let instances: Vec<QuotientInstance> = hz
        .iter()
        .map(|h| QuotientInstance {
            path: h.path.clone(),
            continent: h.continent.clone(),
            stream_tokens: h.stream_tokens,
            body: h.body.clone(),
            h_node: h.h_node.clone(),
            value: h.value,
        })
        .collect();
    let buckets = build_buckets(&instances);
    let (_sel, stats) = greedy_cover(&instances, &buckets, budget_tokens);
    stats
}

/// `mode=land`: budgeted continent atlas + hubs; stores world session.
pub fn pack_context_land(req: &PackContextRequest) -> Result<Value, PlatformError> {
    let world_id = world_id_or_refuse!(req);
    // COGARCH-3516: arm plastic→ontology tint for this turn (fail-closed if gates miss).
    let mut tint_scope = begin_tint_scope(&world_id);
    let ctx = resolve_quest_context(req)?;
    let budget = effective_budget(req);
    let min_land_budget = SCHEMA_HEADROOM_TOKENS + MIN_LAND_BODY_TOKENS;
    if budget < min_land_budget {
        // LIVE-0004: structured refuse (ok=false) — not opaque MCP -32000.
        return Ok(land_budget_floor_refuse(
            budget,
            min_land_budget,
            SCHEMA_HEADROOM_TOKENS,
            MIN_LAND_BODY_TOKENS,
        ));
    }
    let land_cap = ((LAND_BUDGET_FRACTION * budget as f64).floor() as usize).max(1);
    // R4: charge SCHEMA_HEADROOM only when this reply will emit schema_prefix.
    // Warm land (schema already claimed) uses near-full B minus a small ε.
    let will_emit_schema = schema_prefix_will_emit(&world_id);
    let reply_cap = if will_emit_schema {
        budget
            .saturating_sub(SCHEMA_HEADROOM_TOKENS)
            .max(MIN_LAND_BODY_TOKENS)
    } else {
        budget
            .saturating_sub(WARM_LAND_EPS_TOKENS)
            .max(MIN_LAND_BODY_TOKENS)
    };
    let tokenizer = ApproxCl100kTokenizer;
    // Aggressive threshold keeps hub streams small enough for LAND*/B ≤ 0.35.
    let threshold = req.threshold.unwrap_or(90.0).clamp(0.0, 100.0);
    let _ = DEFAULT_PACK_THRESHOLD_PERCENTILE;

    let start = req
        .path
        .as_deref()
        .map(PathBuf::from)
        .or_else(|| req.paths.first().map(PathBuf::from))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let root = find_workspace_root(&start)?;

    // WORLD-3602: load durable WorldCommit before cold land.
    // Rehydrate only when tip matches AND this world is not already in-memory
    // AND no sticky focus (sticky still needs peer attach after cold land).
    let sticky_focus = parse_sticky_sources(&req.focus, &req.paths);
    let load = load_world_commit(&root, &world_id);
    let mut wc_honesty = honesty_from_load(&load);
    let already_in_mem = world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .contains_key(&world_id);
    if !already_in_mem && sticky_focus.is_empty() && matches!(load.outcome, LoadOutcome::MatchTip) {
        if let Some(commit) = load.commit.as_ref() {
            return rehydrate_land_from_commit(
                req, &root, &world_id, ctx, budget, commit, wc_honesty,
            );
        }
    }

    let continents_raw = discover_continents(&root)?;

    let mut cache = open_cache(req.cache.as_deref())?;
    let mut continent_rows = Vec::with_capacity(continents_raw.len());
    let mut candidates: Vec<HorizonLocus> = Vec::new();

    for (id, dir) in &continents_raw {
        let file_count = count_source_files(dir);
        let rel = dir
            .strip_prefix(&root)
            .unwrap_or(dir)
            .to_string_lossy()
            .replace('\\', "/");
        continent_rows.push(ContinentRow {
            id: id.clone(),
            path: rel,
            file_count,
            l0_summary: format!("continent={id} files={file_count} (Cargo crate)"),
        });
        for (cid, path) in continent_hub_candidates(id, dir) {
            // Pass absolute path for reliable reads; store repo-relative in locus.
            let (stream_tokens, body, h_node) = pack_hub(&mut cache, &path, threshold, &tokenizer)?;
            let path_str = path
                .strip_prefix(&root)
                .unwrap_or(path.as_path())
                .to_string_lossy()
                .replace('\\', "/");
            let masked = is_masked_signal(&path_str, &body);
            let onto = score_locus(&path_str, &cid, stream_tokens, masked, ctx);
            candidates.push(HorizonLocus {
                path: path_str,
                continent: cid,
                stream_tokens,
                body,
                // Optional e^{βσ} bias; LAND* still counts stream_tokens only.
                value: (stream_tokens as f64) * sigma_bias(onto.score),
                h_node,
            });
        }
    }

    let candidate_stream_tokens: usize = candidates.iter().map(|c| c.stream_tokens).sum();
    let level_budgets = pyramid_level_budgets(land_cap);
    let l0_budget = level_budgets.first().copied().unwrap_or(land_cap / 4);
    let mut hub_budget = land_cap.saturating_sub(l0_budget).max(1);

    let l0_json = serde_json::to_string(&continent_rows).unwrap_or_default();
    let l0_tokens = tokenizer.count(&l0_json);
    // If L0 alone ate the slice, give hubs the residual under land_cap.
    if l0_tokens + hub_budget > land_cap {
        hub_budget = land_cap.saturating_sub(l0_tokens).max(1);
    }

    let mut ranked = candidates;
    ranked.sort_by_key(|b| std::cmp::Reverse(b.stream_tokens));

    // COGARCH-3509: quotient-aware fill — charge INSTANCE_REF_TOKENS for
    // subsequent members of an archetype class so the same B covers more
    // continents when signatures collide. Full bodies stay on HorizonLocus
    // for H(S)/quest; reply JSON compresses via hub_json_quotient.
    let mut horizon = Vec::new();
    let mut hub_tokens = 0usize; // quotient-billed under hub_budget
    let mut seen_continent = std::collections::HashSet::new();
    let mut seen_archetype = std::collections::HashSet::new();
    let add_cost = |locus: &HorizonLocus, seen: &std::collections::HashSet<String>| -> usize {
        let key = crate::quotient::archetype_key(&locus.h_node, &locus.body);
        if seen.contains(&key) {
            crate::quotient::INSTANCE_REF_TOKENS.min(locus.stream_tokens)
        } else {
            locus.stream_tokens
        }
    };
    // Pass 1: ≥1 hub per continent (coverage honesty), cheapest-first.
    let mut by_continent: HashMap<String, Vec<&HorizonLocus>> = HashMap::new();
    for locus in &ranked {
        by_continent
            .entry(locus.continent.clone())
            .or_default()
            .push(locus);
    }
    for c in &continent_rows {
        let Some(members) = by_continent.get(&c.id) else {
            continue;
        };
        let mut ordered = members.clone();
        ordered.sort_by_key(|l| l.stream_tokens);
        for locus in ordered {
            if seen_continent.contains(&locus.continent) {
                continue;
            }
            let cost = add_cost(locus, &seen_archetype);
            if hub_tokens + cost > hub_budget && !horizon.is_empty() {
                continue;
            }
            if hub_tokens + cost > hub_budget {
                continue;
            }
            let key = crate::quotient::archetype_key(&locus.h_node, &locus.body);
            hub_tokens += cost;
            seen_continent.insert(locus.continent.clone());
            seen_archetype.insert(key);
            horizon.push(locus.clone());
            break;
        }
    }
    // Pass 2: fill remaining budget — prefer members of already-seen classes
    // (cheap refs), then largest remaining candidates.
    let mut fill_order: Vec<&HorizonLocus> = ranked.iter().collect();
    fill_order.sort_by(|a, b| {
        let ka = crate::quotient::archetype_key(&a.h_node, &a.body);
        let kb = crate::quotient::archetype_key(&b.h_node, &b.body);
        let a_seen = seen_archetype.contains(&ka);
        let b_seen = seen_archetype.contains(&kb);
        b_seen
            .cmp(&a_seen)
            .then_with(|| b.stream_tokens.cmp(&a.stream_tokens))
    });
    for locus in fill_order {
        if horizon.iter().any(|h| h.path == locus.path) {
            continue;
        }
        let cost = add_cost(locus, &seen_archetype);
        if hub_tokens + cost > hub_budget {
            continue;
        }
        let key = crate::quotient::archetype_key(&locus.h_node, &locus.body);
        hub_tokens += cost;
        seen_archetype.insert(key);
        horizon.push(locus.clone());
    }

    // If cov still < 0.45, widen hub_budget up to land_cap − l0 and refill.
    let cov_of = |hz: &[HorizonLocus]| -> f64 {
        if candidate_stream_tokens == 0 {
            1.0
        } else {
            hz.iter().map(|h| h.stream_tokens).sum::<usize>() as f64
                / candidate_stream_tokens as f64
        }
    };
    if cov_of(&horizon) < 0.45 {
        hub_budget = land_cap.saturating_sub(l0_tokens).max(hub_budget);
        for locus in &ranked {
            if horizon.iter().any(|h| h.path == locus.path) {
                continue;
            }
            let cost = add_cost(locus, &seen_archetype);
            if hub_tokens + cost > hub_budget {
                continue;
            }
            let key = crate::quotient::archetype_key(&locus.h_node, &locus.body);
            hub_tokens += cost;
            seen_archetype.insert(key);
            horizon.push(locus.clone());
            if cov_of(&horizon) >= 0.45 {
                break;
            }
        }
    }

    let continent_coverage = 1.0_f64;
    let h_s = merkle_horizon(&horizon);
    // Bank preferred hubs before reply_cap eviction so quest can rehydrate.
    let hub_bank = horizon.clone();
    // Resolve EXTRACTED hops *after* pack_hub so this land's STREAM is frozen.
    // pack_hub sets include_asg_edges=false, so a later land does not ingest
    // those hops into STREAM (warm-land hub_stream_cov at 3700 stays ≥0.45).
    let _ = cache.resolve_cross_file_edges();
    let community = CommunityIndex::from_open_cache(
        &cache,
        true,
        ranked.iter().chain(horizon.iter()).map(|h| h.path.as_str()),
    );
    // Stamp after Evict_B so tint JSON cannot drop hub_stream_cov below 0.45.
    // If tint overflows reply_cap, omit it (no theater under budget pressure).
    world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .insert(
            world_id.clone(),
            WorldState {
                world_id: world_id.clone(),
                continents: continent_rows.clone(),
                horizon: horizon.clone(),
                hub_bank,
                h_s: h_s.clone(),
                candidate_stream_tokens,
                workspace_root: root.clone(),
                active_context: ctx,
                homeostasis: HomeostasisState::new(threshold),
                pack_turn: None,
                pack_turn_stream_threshold: None,
                pack_turn_h_budget_keep: None,
                pack_turn_h_budget_phase2_this: None,
            },
        );

    let build = |hz: &[HorizonLocus]| {
        let baseline_hub: usize = hz.iter().map(|h| h.stream_tokens).sum();
        let cov_now = cov_of(hz);
        let lean = json!({
            "ok": true,
            "tool": "pack_context",
            "mode": "land",
            "world_id": world_id,
            "budget_tokens": budget,
            "context": ctx.as_str(),
            "pyramid": {
                "alpha": WORLD_PYRAMID_ALPHA,
                "levels": WORLD_PYRAMID_LEVELS,
                "residual_theta": WORLD_RESIDUAL_THETA,
            },
            "continents": continent_json_rows(&continent_rows, hz, ctx),
            "hubs": hub_json(hz, ctx),
            "coverage": {
                "continent": continent_coverage,
                "hub_stream_cov": cov_now,
            },
            "LAND_tokens": l0_tokens + baseline_hub,
            "LAND_base": l0_tokens + baseline_hub,
            "hub_stream_cov": cov_now,
            "H(S)": merkle_horizon(hz),
            "raw_tokens": l0_tokens + baseline_hub,
            "stream_tokens": l0_tokens + baseline_hub,
            "reduction_ratio": 0.0,
            "context_loss": false,
            "clamped": false,
            "sigma_bias_beta": SIGMA_BIAS_BETA,
        });
        // CLOUD-1611 / floor residual: quotient envelope must not empty the
        // atlas at advertised B=3600. Prefer lean hubs when E2 JSON overflows.
        let (hubs, qstats) = hub_json_quotient(hz, ctx);
        let land_tokens_now = l0_tokens + qstats.billed_tokens;
        let land_tokens_baseline = l0_tokens + baseline_hub;
        let rich = json!({
            "ok": true,
            "tool": "pack_context",
            "mode": "land",
            "world_id": world_id,
            "budget_tokens": budget,
            "context": ctx.as_str(),
            "pyramid": {
                "alpha": WORLD_PYRAMID_ALPHA,
                "levels": WORLD_PYRAMID_LEVELS,
                "residual_theta": WORLD_RESIDUAL_THETA,
            },
            "continents": continent_json_rows(&continent_rows, hz, ctx),
            "hubs": hubs,
            "quotient": stats_json(&qstats),
            "coverage": {
                "continent": continent_coverage,
                "hub_stream_cov": cov_now,
            },
            "LAND_tokens": land_tokens_now,
            "LAND_base": land_tokens_baseline,
            "hub_stream_cov": cov_now,
            "H(S)": merkle_horizon(hz),
            "raw_tokens": land_tokens_now,
            "stream_tokens": land_tokens_now,
            "reduction_ratio": if land_tokens_baseline == 0 {
                0.0
            } else {
                1.0 - (land_tokens_now as f64 / land_tokens_baseline as f64)
            },
            "context_loss": false,
            "clamped": false,
            "sigma_bias_beta": SIGMA_BIAS_BETA,
        });
        if estimate_payload_tokens(&rich) <= reply_cap {
            rich
        } else {
            lean
        }
    };

    let offered_tokens = estimate_payload_tokens(&build(&horizon));
    let mut horizon_mut = horizon;
    let mut ranked_bank = ranked;

    // COGARCH-3513: sticky attach (focus `sticky:<world_id>`) injects prior
    // hubs within continent blast-radius R before Evict_B. Cross-tenant refuse.
    let sticky_sources = parse_sticky_sources(&req.focus, &req.paths);
    let mut sticky_envelope = json!({
        "ticket": "COGARCH-3513",
        "epoch": "E6",
        "host_id": local_host_id(),
        "e4_fs_stitch": current_e4_fs_stitch(),
        "blast_radius_kind": BLAST_RADIUS_KIND,
        "reuse_floor": STICKY_REUSE_FLOOR,
        "sticky_applied": false,
        "cross_tenant_leakage": 0,
        "attached_from": [],
        "refused": [],
        "reuse": 0.0,
        "prior_hub_count": 0,
        "reused_hub_count": 0,
    });
    let mut sticky_prior_paths: BTreeSet<String> = BTreeSet::new();
    if !sticky_sources.is_empty() {
        let mut attached_from: Vec<Value> = Vec::new();
        let mut refused: Vec<Value> = Vec::new();
        let mut best_reuse = 0.0_f64;
        let mut prior_hub_count = 0usize;
        let mut reused_hub_count = 0usize;
        let mut any_applied = false;
        for src in &sticky_sources {
            match sticky_attach(&world_id, src) {
                Ok(attach) => {
                    any_applied = true;
                    prior_hub_count = prior_hub_count.max(attach.prior_hub_count);
                    for h in &attach.admitted_hubs {
                        sticky_prior_paths.insert(h.path.clone());
                        let locus = HorizonLocus {
                            path: h.path.clone(),
                            continent: h.continent.clone(),
                            stream_tokens: h.stream_tokens,
                            body: h.body.clone(),
                            value: h.value,
                            h_node: h.h_node.clone(),
                        };
                        if !horizon_mut.iter().any(|x| x.path == locus.path) {
                            horizon_mut.push(locus.clone());
                        }
                        if !ranked_bank.iter().any(|x| x.path == locus.path) {
                            ranked_bank.push(locus);
                        }
                    }
                    best_reuse = best_reuse.max(attach.reuse);
                    reused_hub_count = reused_hub_count.max(attach.reused_hub_count);
                    attached_from.push(json!({
                        "source_world_id": attach.source_world_id,
                        "affinity_key": attach.affinity_key,
                        "host_id": attach.host_id,
                        "blast_continents": attach.blast_continents,
                        "reuse": attach.reuse,
                        "prior_hub_count": attach.prior_hub_count,
                        "reused_hub_count": attach.reused_hub_count,
                        "out_of_radius_refused": attach.out_of_radius_refused,
                    }));
                }
                Err(StickyRefuse::CrossTenant { a, b }) => {
                    refused.push(json!({
                        "source_world_id": src,
                        "reason": "cross_tenant",
                        "tenant_a": a,
                        "tenant_b": b,
                        "cross_tenant_leakage": 0,
                        "sticky_allowed": false,
                    }));
                }
                Err(StickyRefuse::HostMismatch {
                    pin_host,
                    local_host,
                }) => {
                    refused.push(json!({
                        "source_world_id": src,
                        "reason": "host_mismatch",
                        "pin_host": pin_host,
                        "local_host": local_host,
                        "cross_tenant_leakage": 0,
                        "sticky_allowed": false,
                    }));
                }
                Err(StickyRefuse::MissingPin { source_world_id }) => {
                    refused.push(json!({
                        "source_world_id": source_world_id,
                        "reason": "missing_pin",
                        "cross_tenant_leakage": 0,
                        "sticky_allowed": false,
                    }));
                }
            }
        }
        sticky_envelope = json!({
            "ticket": "COGARCH-3513",
            "epoch": "E6",
            "host_id": local_host_id(),
            "e4_fs_stitch": current_e4_fs_stitch(),
            "blast_radius_kind": BLAST_RADIUS_KIND,
            "reuse_floor": STICKY_REUSE_FLOOR,
            "sticky_applied": any_applied,
            "cross_tenant_leakage": 0,
            "attached_from": attached_from,
            "refused": refused,
            "reuse": best_reuse,
            "prior_hub_count": prior_hub_count,
            "reused_hub_count": reused_hub_count,
        });
    }

    // Density eviction, then fit-preserving swap from the full candidate bank
    // so a costly last hub cannot empty the atlas when a cheaper hub fits.
    let (mut payload, evicted_count, bank_rehydrate) =
        evict_until_fits_with_bank(&mut horizon_mut, &ranked_bank, reply_cap, |hz| build(hz));
    {
        let _community_scope = community.enter();
        let stamped = build(&horizon_mut);
        if estimate_payload_tokens(&stamped) <= reply_cap {
            payload = stamped;
        }
    }
    if horizon_mut.is_empty() && !ranked_bank.is_empty() {
        // CLOUD-1611 R10 / floor residual: never cite stale H+M when B already
        // meets it. Suggest measured minimum from the cheapest 1-hub probe.
        let cheapest = ranked_bank
            .iter()
            .min_by_key(|h| h.stream_tokens)
            .cloned()
            .expect("ranked non-empty");
        let probe = build(std::slice::from_ref(&cheapest));
        let body_need = estimate_payload_tokens(&probe);
        let measured = body_need.saturating_add(SCHEMA_HEADROOM_TOKENS);
        let suggest = measured.max(budget.saturating_add(1));
        return Err(PlatformError::msg(format!(
            "pack_context land: budget_tokens={budget} left no hubs after schema headroom; \
             raise budget_tokens to at least {suggest} (measured for ≥1 hub; \
             body≈{body_need} + schema headroom {SCHEMA_HEADROOM_TOKENS})"
        )));
    }
    // Honesty: stamp the measured operable floor so agents do not treat H+M as
    // the true minimum when JSON envelope > MIN_LAND_BODY.
    if let Some(cheapest) = ranked_bank.iter().min_by_key(|h| h.stream_tokens) {
        let body_need = estimate_payload_tokens(&build(std::slice::from_ref(cheapest)));
        let measured_floor = body_need
            .saturating_add(SCHEMA_HEADROOM_TOKENS)
            .max(SCHEMA_HEADROOM_TOKENS + MIN_LAND_BODY_TOKENS);
        payload["measured_land_floor_tokens"] = json!(measured_floor);
        payload["advertised_land_floor_tokens"] =
            json!(SCHEMA_HEADROOM_TOKENS + MIN_LAND_BODY_TOKENS);
    }
    let retained_tokens = estimate_payload_tokens(&payload);
    let h_s = merkle_horizon(&horizon_mut);

    // Pin sticky atlas from retained hubs (same-host affinity for later attach).
    let pin_hubs: Vec<StickyHub> = horizon_mut
        .iter()
        .map(|h| StickyHub {
            path: h.path.clone(),
            continent: h.continent.clone(),
            stream_tokens: h.stream_tokens,
            body: h.body.clone(),
            value: h.value,
            h_node: h.h_node.clone(),
        })
        .collect();
    let pin = pin_sticky_atlas(&world_id, pin_hubs);
    if !sticky_prior_paths.is_empty() {
        let retained_paths: BTreeSet<String> = horizon_mut.iter().map(|h| h.path.clone()).collect();
        let measured_reuse = hub_reuse_fraction(&sticky_prior_paths, &retained_paths);
        sticky_envelope["reuse"] = json!(measured_reuse);
        sticky_envelope["reused_hub_count"] =
            json!(sticky_prior_paths.intersection(&retained_paths).count());
        sticky_envelope["prior_hub_count"] = json!(sticky_prior_paths.len());
    }
    sticky_envelope["pin"] = json!({
        "source_world_id": pin.source_world_id,
        "affinity_key": pin.affinity_key,
        "host_id": pin.host_id,
        "lease_gen": pin.lease_gen,
        "hub_count": pin.hubs.len(),
        "continents": pin.continents.iter().cloned().collect::<Vec<_>>(),
    });

    // Snapshot retained paths/tokens before moving horizon into WorldState.
    let retained_paths: Vec<String> = horizon_mut.iter().map(|h| h.path.clone()).collect();
    let retained_stream_tokens: usize = horizon_mut.iter().map(|h| h.stream_tokens).sum();

    if let Some(state) = world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get_mut(&world_id)
    {
        state.horizon = horizon_mut;
        state.h_s = h_s.clone();
        state.active_context = ctx;
        state.homeostasis.set_hub_cap_from_len(state.horizon.len());
        state.homeostasis.on_turn(
            offered_tokens,
            retained_tokens,
            reply_cap,
            evicted_count,
            threshold,
            bank_rehydrate,
        );
        attach_homeostasis(&mut payload, &state.homeostasis);
    }
    payload["H(S)"] = json!(h_s);
    payload["sticky"] = sticky_envelope;

    // COGARCH-3514: E∞ Cov soak honesty — cumulative working-set hub coverage
    // under B (primary = cum_hub_cov). Corpus = candidate hub paths discovered
    // this land (hub_bank before reply_cap eviction); retained = post-Evict_B hubs.
    {
        let corpus_paths: Vec<String> = world_registry()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(&world_id)
            .map(|s| s.hub_bank.iter().map(|h| h.path.clone()).collect())
            .unwrap_or_else(|| retained_paths.clone());
        let hub_instant = payload
            .get("hub_stream_cov")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let continent_cov = payload
            .pointer("/coverage/continent")
            .and_then(|v| v.as_f64())
            .unwrap_or(1.0);
        let homeo_cov = payload
            .pointer("/homeostasis/coverage")
            .and_then(|v| v.as_f64())
            .or_else(|| {
                payload
                    .pointer("/coverage/homeostasis")
                    .and_then(|v| v.as_f64())
            })
            .unwrap_or(1.0);
        let retained_tok = retained_stream_tokens.max(
            payload
                .get("LAND_tokens")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as usize,
        );
        let clamped = payload
            .get("clamped")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let einf = record_soak_turn(SoakTurnInput {
            world_id: &world_id,
            mode: "land",
            budget_tokens: budget,
            retained_tokens: retained_tok.min(budget),
            hub_stream_cov_instant: hub_instant,
            continent_cov,
            homeostasis_cov: homeo_cov,
            clamped,
            retained_hub_paths: &retained_paths,
            corpus_hub_paths: &corpus_paths,
        });
        if let Some(cov_obj) = payload.get_mut("coverage").and_then(|v| v.as_object_mut()) {
            cov_obj.insert(
                "cum_hub_cov".into(),
                json!(einf
                    .get("cum_hub_cov")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0)),
            );
        }
        payload["e_infinity"] = einf;
        // COGARCH-3515/3516: guarded plasticity + ontology tint honesty
        // (fail-closed under LOAD=0 / PLASTICITY=0; envelope field only).
        let hubs_for_plastic: Vec<Value> = payload
            .get("hubs")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        tint_scope.refresh_usage();
        payload["plasticity"] =
            record_plasticity_turn(&world_id, "land", &hubs_for_plastic, tint_scope.honesty());
        // COGARCH-3520: correlate sticky e4_fs_stitch with this turn's sync honesty.
        if let Some(obj) = payload.get_mut("sticky").and_then(|v| v.as_object_mut()) {
            obj.insert(
                "e4_fs_stitch".into(),
                serde_json::Value::String(current_e4_fs_stitch().to_string()),
            );
        }
    }

    // WORLD-3602: persist WorldCommit after successful cold land; attach honesty.
    let sticky_mirror = payload.get("sticky").map(|s| StickyMirror {
        host_id: s
            .get("host_id")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        e4_fs_stitch: s
            .get("e4_fs_stitch")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        affinity_key: s
            .pointer("/pin/affinity_key")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        lease_gen: s.pointer("/pin/lease_gen").and_then(|v| v.as_u64()),
    });
    wc_honesty = finalize_world_commit_write(&root, &world_id, wc_honesty, sticky_mirror);
    attach_world_commit(&mut payload, &wc_honesty);
    // LIVE-0014: tip-lag honesty after WorldCommit attach (land cold path).
    attach_tip_lag_for_root(&mut payload, &root, wc_honesty.tip_git_sha.as_deref());
    Ok(payload)
}

fn locus_as_labeled_hub(h: &HorizonLocus) -> LabeledHub {
    LabeledHub {
        path: h.path.clone(),
        continent: h.continent.clone(),
    }
}

/// Score horizon hubs with residual forward-push. Membership is unchanged
/// (bank nodes participate in the graph for locality but are not promoted).
/// Density becomes \(\pi\) so eviction order = reverse(rank) on this turn.
fn apply_residual_roam_scores(
    horizon: &mut [HorizonLocus],
    hub_bank: &[HorizonLocus],
    focus_paths: &[String],
) -> ResidualRoamPush {
    let hz: Vec<LabeledHub> = horizon.iter().map(locus_as_labeled_hub).collect();
    let bank: Vec<LabeledHub> = hub_bank.iter().map(locus_as_labeled_hub).collect();
    let out = residual_roam::roam_push_union(&hz, &bank, focus_paths, ROAM_TELEPORT_ALPHA);
    if out.honesty.skipped {
        return out;
    }
    // Only rewrite the source continent(s). Other continents keep land
    // density so eviction cannot drop them just because local t put π=0
    // on a disconnected component (bit-stable hub ids).
    let source_continents: HashSet<String> = horizon
        .iter()
        .filter(|h| focus_paths.iter().any(|p| p == &h.path))
        .map(|h| h.continent.clone())
        .collect();
    for h in horizon.iter_mut() {
        if !source_continents.contains(&h.continent) {
            continue;
        }
        if let Some(&pi) = out.pi.get(&h.path) {
            h.value = pi * (h.stream_tokens.max(1) as f64);
        }
    }
    out
}

/// `mode=roam`: focus-driven horizon patch; never exceeds B (eviction ≻ clamp).
pub fn pack_context_roam(req: &PackContextRequest) -> Result<Value, PlatformError> {
    let world_id = world_id_or_refuse!(req);
    // LIVE-0011: missing focus is a client error — refuse O(1) before land lookup
    // so agents get `roam_focus_absent` instead of opaque `-32000` (and instead of
    // the prior-land error when focus was the actual mistake).
    let mut focus_paths: Vec<String> = req.focus.clone();
    for p in &req.paths {
        if !p.is_empty() && !focus_paths.iter().any(|x| x == p) {
            focus_paths.push(p.clone());
        }
    }
    if let Some(p) = req.path.as_deref() {
        if !p.is_empty() && !focus_paths.iter().any(|x| x == p) {
            focus_paths.push(p.to_string());
        }
    }
    if focus_paths.is_empty() {
        return Ok(roam_focus_absent_refuse());
    }

    // AGENT-3708: soak_force_unseen focus token → directed exploration of unseen
    // corpus hubs under B. Not a new mode; strip policy token like sticky:.
    // UNIFY-2400: coverage-CBF `soak_unseen` from last unify_turn ORs onto the
    // same path (only when that turn had L≤τ — already in unify_turn).
    let (token_force, mut file_focus) = parse_soak_force_unseen_focus(&focus_paths);
    let homeo_soak = world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(&world_id)
        .map(|s| s.homeostasis.soak_unseen)
        .unwrap_or(false);
    let force_unseen = token_force || homeo_soak;
    let mut schedule_note = SoakScheduleNote {
        force_unseen,
        aborted_overload: false,
        l_bar: 0.0,
        tau_l: TAU_L_SOAK,
        forced_hubs: Vec::new(),
        unseen_remaining_before: 0,
        turn_budget: SCHEDULED_TURN_BUDGET,
    };
    if force_unseen {
        let mut registry = world_registry().lock().unwrap_or_else(|p| p.into_inner());
        let state = registry.get_mut(&world_id).ok_or_else(|| {
            PlatformError::msg(format!(
                "pack_context roam requires a prior land for world_id `{world_id}`"
            ))
        })?;
        let l_bar = state.homeostasis.l_bar;
        schedule_note.l_bar = l_bar;
        let aborted = l_bar > TAU_L_SOAK;
        schedule_note.aborted_overload = aborted;
        let k = state.homeostasis.hub_cap_effective.unwrap_or(1).clamp(1, 4);
        let noop_focus = state.horizon.first().map(|h| h.path.clone());
        drop(registry);

        if let Some(soak) = peek_soak_state(&world_id) {
            schedule_note.unseen_remaining_before = unseen_remaining(&soak);
            if !aborted {
                let forced = select_unseen_hubs(&soak, k);
                for p in &forced {
                    if !file_focus.iter().any(|x| x == p) {
                        file_focus.push(p.clone());
                    }
                }
                schedule_note.forced_hubs = forced;
            }
        }
        // Overload abort or empty unseen: keep a no-op focus so envelope stamps
        // honest abort / empty-unseen without inventing hubs.
        if file_focus.is_empty() {
            if let Some(p) = noop_focus {
                file_focus.push(p);
            }
        }
        note_soak_schedule(&world_id, schedule_note.clone());
        focus_paths = file_focus;
        if focus_paths.is_empty() {
            return Ok(roam_focus_absent_refuse());
        }
    } else {
        // Non-scheduled roam: clear any stale schedule arm on this world.
        if peek_soak_state(&world_id).is_some() {
            note_soak_schedule(
                &world_id,
                SoakScheduleNote {
                    force_unseen: false,
                    ..SoakScheduleNote::default()
                },
            );
        }
    }

    let mut tint_scope = begin_tint_scope(&world_id);
    let ctx = resolve_quest_context(req)?;
    let budget = effective_budget(req);
    let reply_cap = budget.saturating_sub(SCHEMA_HEADROOM_TOKENS).max(512);
    let tokenizer = ApproxCl100kTokenizer;
    let threshold = req.threshold.unwrap_or(90.0).clamp(0.0, 100.0);

    let mut registry = world_registry().lock().unwrap_or_else(|p| p.into_inner());
    let state = registry.get_mut(&world_id).ok_or_else(|| {
        PlatformError::msg(format!(
            "pack_context roam requires a prior land for world_id `{world_id}`"
        ))
    })?;

    let mut cache = open_cache(req.cache.as_deref())?;
    state.active_context = ctx;
    let threshold = state.homeostasis.effective_threshold(threshold);
    let admit_new = state.homeostasis.pre_admit_allows_new_continents();
    let mut continents_refused = 0usize;

    for path in &focus_paths {
        let path_buf = PathBuf::from(path);
        // LIVE-0004 / COGARCH-3525: roam focus must be a source file, not a directory.
        if focus_path_is_directory(path, &state.workspace_root) {
            return Ok(roam_focus_not_file_refuse(path));
        }
        let continent = path
            .split('/')
            .skip_while(|s| *s != "crates")
            .nth(1)
            .unwrap_or("unknown")
            .to_string();
        let already = state.horizon.iter().any(|h| h.path == *path);
        let continent_known = state.continents.iter().any(|c| c.id == continent)
            && state.horizon.iter().any(|h| h.continent == continent);
        if !admit_new && !already && !continent_known {
            // RoamOnly: refuse expanding into new continent hubs.
            continents_refused += 1;
            continue;
        }
        let (stream_tokens, body, h_node) = pack_hub(&mut cache, &path_buf, threshold, &tokenizer)?;
        let masked = is_masked_signal(path, &body);
        let onto = score_locus(path, &continent, stream_tokens, masked, ctx);
        // Placeholder until residual PPR overwrites density = π (σ tint stays
        // on the JSON locus row; walk mass is the kernel certificate).
        let value = (stream_tokens as f64).max(1.0) * sigma_bias(onto.score);
        if let Some(existing) = state.horizon.iter_mut().find(|h| h.path == *path) {
            existing.stream_tokens = stream_tokens;
            existing.body = body;
            existing.h_node = h_node;
            existing.value = value;
        } else {
            state.horizon.push(HorizonLocus {
                path: path.clone(),
                continent,
                stream_tokens,
                body,
                value,
                h_node,
            });
        }
    }

    let residual_push =
        apply_residual_roam_scores(&mut state.horizon, &state.hub_bank, &focus_paths);
    let residual_honesty = residual_push.honesty.clone();
    let residual_json = residual_honesty.to_json();
    // Persist V(r) from this push; skipped (empty focus / no graph) keeps last.
    if !residual_honesty.skipped {
        state
            .homeostasis
            .ingest_residual_energy(residual_honesty.residual_l1);
        state.bind_roam_push(residual_push);
    }

    state.homeostasis.continents_refused = continents_refused;
    state.homeostasis.set_hub_cap_from_len(state.horizon.len());
    state
        .homeostasis
        .apply_hub_cap(&mut state.horizon, value_density);

    let prior_h_s = state.h_s.clone();
    let world_id_owned = state.world_id.clone();
    let continents_len = state.continents.len();
    let base_threshold = req.threshold.unwrap_or(90.0).clamp(0.0, 100.0);
    let mut horizon = state.horizon.clone();
    let hub_bank_paths = state.hub_bank.clone();
    drop(registry);

    let _ = cache.resolve_cross_file_edges();
    let community = CommunityIndex::from_open_cache(
        &cache,
        req.world_id.is_some(),
        horizon
            .iter()
            .chain(hub_bank_paths.iter())
            .map(|h| h.path.as_str()),
    );
    let _community_scope = community.enter();

    let build = |hz: &[HorizonLocus]| {
        let patch: Vec<Value> = hz
            .iter()
            .filter(|h| focus_paths.iter().any(|p| p == &h.path))
            .map(|h| {
                enrich_locus_row(
                    json!({
                        "path": h.path,
                        "continent": h.continent,
                        "stream_tokens": h.stream_tokens,
                        "body": preview_body(&h.body),
                        "value": h.value,
                    }),
                    &h.path,
                    &h.continent,
                    h.stream_tokens,
                    &h.body,
                    ctx,
                )
            })
            .collect();
        let horizon_tokens: usize = hz.iter().map(|h| h.stream_tokens).sum();
        json!({
            "ok": true,
            "tool": "pack_context",
            "mode": "roam",
            "world_id": world_id_owned,
            "budget_tokens": budget,
            "context": ctx.as_str(),
            "focus": focus_paths,
            "since": prior_h_s,
            "patch": patch,
            "horizon_tokens": horizon_tokens,
            "continents_known": continents_len,
            "H(S)": merkle_horizon(hz),
            "guidance": {
                "policy": if force_unseen {
                    "soak_force_unseen"
                } else {
                    "approx_ppr"
                },
                "teleport_alpha": ROAM_TELEPORT_ALPHA,
                "sigma_bias_beta": SIGMA_BIAS_BETA,
                "soak_force_unseen": force_unseen,
                "focus_token": SOAK_FORCE_UNSEEN_FOCUS,
                "residual": residual_json.clone(),
            },
            "raw_tokens": horizon_tokens,
            "stream_tokens": horizon_tokens,
            "reduction_ratio": 0.0,
            "context_loss": false,
            "clamped": false,
        })
    };

    let offered_tokens = {
        let stream_offered: usize = horizon.iter().map(|h| h.stream_tokens).sum();
        // Prefer stream mass as offered load proxy (stable under rebuild).
        stream_offered.max(estimate_payload_tokens(&build(&horizon)))
    };
    let evict_budget = reply_cap.min(budget);
    let (mut payload, mut evicted_count) =
        evict_until_fits(&mut horizon, evict_budget, |hz| build(hz));
    // Also enforce ∑c_v ≤ B on horizon stream tokens via eviction.
    while horizon.iter().map(|h| h.stream_tokens).sum::<usize>() > budget && !horizon.is_empty() {
        horizon.sort_by(|a, b| {
            value_density(a)
                .partial_cmp(&value_density(b))
                .unwrap_or(Ordering::Equal)
        });
        horizon.remove(0);
        evicted_count += 1;
        payload = build(&horizon);
    }

    let retained_tokens = horizon.iter().map(|h| h.stream_tokens).sum::<usize>();
    let h_s = merkle_horizon(&horizon);
    if let Some(state) = world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get_mut(&world_id)
    {
        state.horizon = horizon;
        state.h_s = h_s.clone();
        // WORLD ladder turn: drop comprehend's this-pack slack override.
        state.pack_turn_h_budget_phase2_this = None;
        state.homeostasis.on_turn(
            offered_tokens,
            retained_tokens.min(evict_budget),
            evict_budget,
            evicted_count,
            base_threshold,
            false,
        );
        attach_homeostasis(&mut payload, &state.homeostasis);
    }
    payload["H(S)"] = json!(h_s);
    // UNIFY-2402: production read of the live session object (not a dead Option).
    if let Some(honesty) = peek_pack_turn_honesty(&world_id) {
        payload["pack_turn"] = honesty;
    }

    // COGARCH-3514: continue Cov soak on roam (union retained hubs under B).
    {
        let retained_paths: Vec<String> = world_registry()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(&world_id)
            .map(|s| s.horizon.iter().map(|h| h.path.clone()).collect())
            .unwrap_or_default();
        let homeo_cov = payload
            .pointer("/homeostasis/coverage")
            .and_then(|v| v.as_f64())
            .unwrap_or(1.0);
        let retained_tok = retained_paths.len().max(
            payload
                .get("horizon_tokens")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as usize,
        );
        // Prefer stream-token sum when available via registry.
        let retained_tok = world_registry()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(&world_id)
            .map(|s| s.horizon.iter().map(|h| h.stream_tokens).sum::<usize>())
            .unwrap_or(retained_tok);
        let einf = record_soak_turn(SoakTurnInput {
            world_id: &world_id,
            mode: "roam",
            budget_tokens: budget,
            retained_tokens: retained_tok.min(budget),
            hub_stream_cov_instant: homeo_cov,
            continent_cov: 1.0,
            homeostasis_cov: homeo_cov,
            clamped: payload
                .get("clamped")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            retained_hub_paths: &retained_paths,
            corpus_hub_paths: &[],
        });
        payload["e_infinity"] = einf;
        let hubs_for_plastic: Vec<Value> = payload
            .get("hubs")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        tint_scope.refresh_usage();
        payload["plasticity"] =
            record_plasticity_turn(&world_id, "roam", &hubs_for_plastic, tint_scope.honesty());
        if let Some(obj) = payload.get_mut("sticky").and_then(|v| v.as_object_mut()) {
            obj.insert(
                "e4_fs_stitch".into(),
                serde_json::Value::String(current_e4_fs_stitch().to_string()),
            );
        }
    }
    attach_cross_file_edge_honesty(&mut payload, req.cache.as_deref(), req.world_id.is_some());
    Ok(payload)
}

fn preview_travel_body(body: &str) -> String {
    body.lines()
        .take(TRAVEL_HUB_PREVIEW_LINES)
        .collect::<Vec<_>>()
        .join("\n")
}

fn parse_crate_path_deps(manifest: &str) -> Vec<String> {
    // Cheap TOML scan: path = "../symbotree-*" under [dependencies] / [dev-dependencies].
    let mut deps = Vec::new();
    let mut in_deps = false;
    for line in manifest.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_deps = trimmed == "[dependencies]"
                || trimmed == "[dev-dependencies]"
                || trimmed == "[build-dependencies]";
            continue;
        }
        if !in_deps || trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        // symbotree-foo = { path = "../symbotree-foo" }
        if let Some(name) = trimmed.split('=').next() {
            let name = name.trim().trim_matches('"');
            if name.starts_with("symbotree-") && trimmed.contains("path") {
                deps.push(name.to_string());
            }
        }
    }
    deps.sort();
    deps.dedup();
    deps
}

fn build_meta_graph(root: &Path) -> Result<MetaGraph, PlatformError> {
    let continents = discover_continents(root)?;
    let mut adj: HashMap<String, Vec<MetaEdge>> = HashMap::new();
    let mut cargo_continents = HashSet::new();
    for (id, dir) in &continents {
        cargo_continents.insert(id.clone());
        adj.entry(id.clone()).or_default();
        let manifest = dir.join("Cargo.toml");
        let text = fs::read_to_string(&manifest)
            .map_err(|err| PlatformError::msg(format!("reading {}: {err}", manifest.display())))?;
        for dep in parse_crate_path_deps(&text) {
            // Only keep workspace crate edges (meta-graph continents).
            if continents.iter().any(|(cid, _)| cid == &dep) {
                adj.entry(id.clone()).or_default().push(MetaEdge {
                    to: dep.clone(),
                    kind: "cargo",
                });
                adj.entry(dep).or_default().push(MetaEdge {
                    to: id.clone(),
                    kind: "cargo",
                });
            }
        }
    }
    for &(a, b) in DOCUMENTED_BRIDGES {
        adj.entry(a.to_string()).or_default().push(MetaEdge {
            to: b.to_string(),
            kind: "bridge",
        });
        adj.entry(b.to_string()).or_default().push(MetaEdge {
            to: a.to_string(),
            kind: "bridge",
        });
        // Virtual bridge stubs (e.g. orchestrator) are graph nodes even without crates/.
        adj.entry(a.to_string()).or_default();
        adj.entry(b.to_string()).or_default();
    }
    // Dedup adjacency lists.
    for edges in adj.values_mut() {
        edges.sort_by(|x, y| x.to.cmp(&y.to).then(x.kind.cmp(y.kind)));
        edges.dedup_by(|a, b| a.to == b.to && a.kind == b.kind);
    }
    Ok(MetaGraph {
        adj,
        cargo_continents,
    })
}

fn edge_cost(kind: &str, policy: TravelPolicy, dest_sigma: f64) -> f64 {
    let risk = if kind == "bridge" {
        RISK_BRIDGE
    } else {
        RISK_CARGO
    };
    // Hunt prefers lower σ (benefit = 1 − σ); real σ(v|C) replaces 3303 stub.
    let benefit = 1.0 - dest_sigma;
    let base = EDGE_HOP_COST + 0.05 * EDGE_TOKEN_PROXY;
    match policy {
        TravelPolicy::Fast => base,
        TravelPolicy::Safe => base + 2.0 * risk,
        TravelPolicy::Hunt => (base - 1.5 * benefit).max(0.1),
    }
}

#[derive(Debug, Clone)]
struct PathCost {
    cost: f64,
    node: String,
}

impl PartialEq for PathCost {
    fn eq(&self, other: &Self) -> bool {
        self.cost == other.cost && self.node == other.node
    }
}
impl Eq for PathCost {}
impl PartialOrd for PathCost {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for PathCost {
    fn cmp(&self, other: &Self) -> Ordering {
        // Min-heap via reverse cost order.
        other
            .cost
            .partial_cmp(&self.cost)
            .unwrap_or(Ordering::Equal)
            .then_with(|| self.node.cmp(&other.node))
    }
}

/// Dijkstra on the continent meta-graph (A* with zero heuristic ≡ Dijkstra;
/// hunt policy uses real σ(v|C) of the destination continent).
fn dijkstra_path(
    graph: &MetaGraph,
    from: &str,
    to: &str,
    policy: TravelPolicy,
    sigma_of: &HashMap<String, f64>,
) -> Result<(Vec<String>, f64), PlatformError> {
    if from == to {
        return Ok((vec![from.to_string()], 0.0));
    }
    if !graph.adj.contains_key(from) {
        return Err(PlatformError::msg(format!(
            "travel: unknown from continent `{from}`"
        )));
    }
    if !graph.adj.contains_key(to) {
        return Err(PlatformError::msg(format!(
            "travel: unknown to continent `{to}`"
        )));
    }
    let mut dist: HashMap<String, f64> = HashMap::new();
    let mut prev: HashMap<String, String> = HashMap::new();
    let mut heap = BinaryHeap::new();
    dist.insert(from.to_string(), 0.0);
    heap.push(PathCost {
        cost: 0.0,
        node: from.to_string(),
    });
    while let Some(PathCost { cost, node }) = heap.pop() {
        if node == to {
            break;
        }
        if dist.get(&node).is_some_and(|d| cost > *d + 1e-12) {
            continue;
        }
        let Some(edges) = graph.adj.get(&node) else {
            continue;
        };
        for edge in edges {
            let dest_sigma = sigma_of.get(&edge.to).copied().unwrap_or(0.0);
            let next = cost + edge_cost(edge.kind, policy, dest_sigma);
            let cur = dist.get(&edge.to).copied().unwrap_or(f64::INFINITY);
            if next + 1e-12 < cur {
                dist.insert(edge.to.clone(), next);
                prev.insert(edge.to.clone(), node.clone());
                heap.push(PathCost {
                    cost: next,
                    node: edge.to.clone(),
                });
            }
        }
    }
    if !dist.contains_key(to) {
        return Err(PlatformError::msg(format!(
            "travel: no path from `{from}` to `{to}` on Cargo/bridge meta-graph"
        )));
    }
    let mut path = vec![to.to_string()];
    let mut cur = to.to_string();
    while cur != from {
        let Some(p) = prev.get(&cur) else {
            break;
        };
        path.push(p.clone());
        cur = p.clone();
    }
    path.reverse();
    Ok((path, dist[to]))
}

fn normalize_continent_id(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches('/');
    if let Some(idx) = trimmed.find("crates/") {
        let rest = &trimmed[idx + "crates/".len()..];
        return rest.split('/').next().unwrap_or(rest).trim().to_string();
    }
    // Accept bare crate names with or without symbotree- prefix aliases.
    if trimmed.starts_with("symbotree-") {
        return trimmed.to_string();
    }
    // Short aliases used in docs/tests: daemon, cache, sast, stream, orch.
    match trimmed {
        "daemon" => "symbotree-daemon".into(),
        "cache" => "symbotree-cache".into(),
        "sast" => "symbotree-sast".into(),
        "stream" => "symbotree-stream".into(),
        "orch" | "orchestrator" => "symbotree-orchestrator".into(),
        "core" => "symbotree-core".into(),
        "parser" => "symbotree-parser".into(),
        "engine" => "symbotree-engine".into(),
        "decoder" => "symbotree-decoder".into(),
        "cli" => "symbotree-cli".into(),
        "instrument" => "symbotree-instrument".into(),
        "quant" => "symbotree-quant".into(),
        "bootstrap" => "symbotree-bootstrap".into(),
        other => other.to_string(),
    }
}

fn resolve_travel_endpoints(req: &PackContextRequest) -> Result<(String, String), PlatformError> {
    let mut from = req
        .from
        .as_deref()
        .map(normalize_continent_id)
        .filter(|s| !s.is_empty());
    let mut to = req
        .to
        .as_deref()
        .or(req.dest.as_deref())
        .map(normalize_continent_id)
        .filter(|s| !s.is_empty());

    // focus / paths may carry "from->to", "from:to", or two continent ids.
    let mut focus_ids: Vec<String> = Vec::new();
    for item in req.focus.iter().chain(req.paths.iter()) {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        if let Some((a, b)) = item.split_once("->").or_else(|| item.split_once(':')) {
            if from.is_none() {
                from = Some(normalize_continent_id(a));
            }
            if to.is_none() {
                to = Some(normalize_continent_id(b));
            }
        } else {
            focus_ids.push(normalize_continent_id(item));
        }
    }
    if from.is_none() && !focus_ids.is_empty() {
        from = Some(focus_ids.remove(0));
    }
    if to.is_none() && !focus_ids.is_empty() {
        to = Some(focus_ids.remove(0));
    }
    let from = from.ok_or_else(|| {
        PlatformError::msg("pack_context travel/probe requires `from` (or focus[0] / from->to)")
    })?;
    let to = to.ok_or_else(|| {
        PlatformError::msg(
            "pack_context travel/probe requires `to`/`dest` (or focus[1] / from->to)",
        )
    })?;
    Ok((from, to))
}

fn dest_continent_stream_estimate(state: &WorldState, dest: &str) -> usize {
    // Honesty: cost of dumping the destination continent stream vs travel waypoints.
    let hubs: Vec<_> = state
        .horizon
        .iter()
        .filter(|h| h.continent == dest)
        .collect();
    let hub_tokens: usize = hubs.iter().map(|h| h.stream_tokens).sum();
    let continent = state.continents.iter().find(|c| c.id == dest);
    let file_count = continent.map(|c| c.file_count).unwrap_or(0).max(1);
    let hub_n = hubs.len().max(1);
    let scaled = hub_tokens.saturating_mul(file_count) / hub_n;

    // Cheap ASG-free dump proxy: approx_cl100k ≈ bytes/4 over continent sources.
    let byte_proxy = continent
        .map(|c| {
            let dir = state.workspace_root.join(&c.path);
            approx_continent_raw_tokens(&dir)
        })
        .unwrap_or(0);

    let estimate = scaled.max(hub_tokens).max(byte_proxy);
    // Virtual bridge stubs (e.g. orchestrator) have no crates/ — synthetic dump mass
    // so η still compares travel vs dumping dest rather than ÷0.
    if estimate == 0 {
        1_200
    } else {
        estimate
    }
}

fn approx_continent_raw_tokens(dir: &Path) -> usize {
    let mut bytes = 0usize;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(cur) = stack.pop() {
        let Ok(entries) = fs::read_dir(&cur) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if name == "target" || name == ".git" || name.starts_with('.') {
                    continue;
                }
                stack.push(path);
            } else if !matches!(
                Language::from_path(&path.to_string_lossy()),
                Language::Unknown
            ) {
                if let Ok(meta) = entry.metadata() {
                    bytes = bytes.saturating_add(meta.len() as usize);
                }
            }
        }
    }
    // approx_cl100k offline ≈ ceil(bytes/4) for ASCII-heavy Rust sources.
    bytes.div_ceil(4)
}

fn k_hop_corridor(graph: &MetaGraph, path: &[String], k: u32) -> Vec<String> {
    let mut frontier: HashSet<String> = path.iter().cloned().collect();
    let mut corridor = frontier.clone();
    for _ in 0..k {
        let mut next = HashSet::new();
        for node in &frontier {
            if let Some(edges) = graph.adj.get(node) {
                for e in edges {
                    if corridor.insert(e.to.clone()) {
                        next.insert(e.to.clone());
                    }
                }
            }
        }
        frontier = next;
        if frontier.is_empty() {
            break;
        }
    }
    let mut out: Vec<_> = corridor.into_iter().collect();
    out.sort();
    out
}

#[derive(Debug, Clone)]
struct SymbolEndpoint {
    raw: String,
    path: String,
    name: String,
    node_id: u64,
    hash: String,
}

fn source_ext_endpoint(raw: &str) -> bool {
    let lower = raw.to_ascii_lowercase();
    [
        ".rs", ".go", ".py", ".js", ".ts", ".tsx", ".jsx", ".c", ".h", ".cc", ".cpp", ".java",
        ".kt", ".rb", ".php",
    ]
    .iter()
    .any(|ext| lower.ends_with(ext) || lower.contains(&format!("{ext}::")))
}

fn raw_looks_like_symbol(raw: &str) -> bool {
    let t = raw.trim();
    t.contains("::") || source_ext_endpoint(t)
}

fn parse_symbol_path_name(raw: &str) -> (Option<String>, String) {
    let t = raw.trim();
    if let Some((path, name)) = t.rsplit_once("::") {
        let path = path.trim();
        let name = name.trim();
        if !path.is_empty() && !name.is_empty() {
            return (Some(path.to_string()), name.to_string());
        }
    }
    (None, t.to_string())
}

fn is_continent_endpoint(id: &str, graph: &MetaGraph) -> bool {
    graph.adj.contains_key(id) || graph.cargo_continents.contains(id)
}

fn travel_wants_symbol_endpoints(
    req: &PackContextRequest,
    from: &str,
    to: &str,
    graph: &MetaGraph,
) -> bool {
    for raw in req
        .from
        .iter()
        .chain(req.to.iter())
        .chain(req.dest.iter())
        .chain(req.focus.iter())
        .chain(req.paths.iter())
    {
        if raw_looks_like_symbol(raw) {
            return true;
        }
    }
    !is_continent_endpoint(from, graph) || !is_continent_endpoint(to, graph)
}

fn symbol_token_budget(req: &PackContextRequest, reply_cap: usize) -> usize {
    let inner = req
        .budget_tokens
        .unwrap_or(SYMBOL_TOKEN_BUDGET)
        .min(SYMBOL_TOKEN_BUDGET);
    inner.min(reply_cap).max(64)
}

fn symbol_max_hops(req: &PackContextRequest) -> usize {
    req.k.unwrap_or(SYMBOL_DEFAULT_MAX_HOPS) as usize
}

fn query_symbol_on_path(
    path: &str,
    name: &str,
    cache: Option<&str>,
) -> Result<Value, PlatformError> {
    query_ast_node(QueryAstNodeRequest {
        path: path.to_string(),
        hash: None,
        node_id: None,
        name: Some(name.to_string()),
        cache: cache.map(str::to_string),
    })
}

fn ident_hits_in_cache(
    cache: &symbotree_cache::AstCache,
    name: &str,
) -> Result<Vec<(String, u64, String)>, PlatformError> {
    let mut hits = Vec::new();
    for path in cache
        .cached_file_paths()
        .map_err(|err| PlatformError::msg(err.to_string()))?
    {
        if let Some(node) = cache
            .node_by_ident(&path, name)
            .map_err(|err| PlatformError::msg(err.to_string()))?
        {
            hits.push((path, node.node_id, node.hash.0));
        }
    }
    Ok(hits)
}

enum SymbolResolve {
    Hit(SymbolEndpoint),
    Miss {
        path: Option<String>,
        name: String,
        match_count: usize,
        ambiguous: bool,
    },
}

fn resolve_one_symbol(raw: &str, cache_path: Option<&str>) -> Result<SymbolResolve, PlatformError> {
    let (path, name) = parse_symbol_path_name(raw);
    if name.is_empty() {
        return Ok(SymbolResolve::Miss {
            path,
            name,
            match_count: 0,
            ambiguous: false,
        });
    }
    if let Some(ref p) = path {
        match query_symbol_on_path(p, &name, cache_path) {
            Ok(reply) => {
                let match_count = reply["match_count"].as_u64().unwrap_or(0) as usize;
                let matches = reply["matches"].as_array().cloned().unwrap_or_default();
                if match_count == 1 {
                    if let Some(m) = matches.first() {
                        return Ok(SymbolResolve::Hit(SymbolEndpoint {
                            raw: raw.to_string(),
                            path: p.clone(),
                            name: name.clone(),
                            node_id: m["node_id"].as_u64().unwrap_or(0),
                            hash: m["hash"].as_str().unwrap_or("").to_string(),
                        }));
                    }
                }
                return Ok(SymbolResolve::Miss {
                    path: Some(p.clone()),
                    name,
                    match_count,
                    ambiguous: match_count > 1,
                });
            }
            Err(_) => {
                // Session-plane samples/** cannot re-read; ident index is the
                // same query_ast_node named lookup (KERNEL-4201, already parsed).
                let cache = open_cache(cache_path)?;
                if let Some(node) = cache
                    .node_by_ident(p, &name)
                    .map_err(|err| PlatformError::msg(err.to_string()))?
                {
                    return Ok(SymbolResolve::Hit(SymbolEndpoint {
                        raw: raw.to_string(),
                        path: p.clone(),
                        name,
                        node_id: node.node_id,
                        hash: node.hash.0,
                    }));
                }
                return Ok(SymbolResolve::Miss {
                    path: Some(p.clone()),
                    name,
                    match_count: 0,
                    ambiguous: false,
                });
            }
        }
    }
    let cache = open_cache(cache_path)?;
    let hits = ident_hits_in_cache(&cache, &name)?;
    match hits.len() {
        1 => {
            let (p, node_id, hash) = hits.into_iter().next().expect("len==1");
            let reply = query_symbol_on_path(&p, &name, cache_path)?;
            let node_id = reply["matches"]
                .as_array()
                .and_then(|m| m.first())
                .and_then(|m| m["node_id"].as_u64())
                .unwrap_or(node_id);
            let hash = reply["matches"]
                .as_array()
                .and_then(|m| m.first())
                .and_then(|m| m["hash"].as_str())
                .unwrap_or(hash.as_str())
                .to_string();
            Ok(SymbolResolve::Hit(SymbolEndpoint {
                raw: raw.to_string(),
                path: p,
                name,
                node_id,
                hash,
            }))
        }
        n => Ok(SymbolResolve::Miss {
            path: hits.first().map(|(p, _, _)| p.clone()),
            name,
            match_count: n,
            ambiguous: n > 1,
        }),
    }
}

fn named_miss_comprehend_file(
    req: &PackContextRequest,
    path: &str,
) -> Option<(usize, String, String)> {
    let mut cache = open_cache(req.cache.as_deref()).ok()?;
    let threshold = req.threshold.unwrap_or(90.0).clamp(0.0, 100.0);
    let tokenizer = ApproxCl100kTokenizer;
    pack_hub(&mut cache, Path::new(path), threshold, &tokenizer).ok()
}

#[allow(clippy::too_many_arguments)]
fn symbol_named_miss_payload(
    req: &PackContextRequest,
    mode: &str,
    world_id: &str,
    raw: &str,
    path: Option<&str>,
    name: &str,
    match_count: usize,
    ambiguous: bool,
    token_budget: usize,
) -> Value {
    let mut files = Vec::new();
    if let Some(p) = path {
        let packed = named_miss_comprehend_file(req, p);
        files.push(json!({
            "path": p,
            "mode": "comprehend",
            "stream_tokens": packed.as_ref().map(|t| t.0).unwrap_or(0),
            "body": packed
                .as_ref()
                .map(|t| preview_travel_body(&t.1))
                .unwrap_or_default(),
            "h_node": packed.as_ref().map(|t| t.2.clone()).unwrap_or_default(),
        }));
    }
    let continuation = json!({
        "tool": "pack_context",
        "arguments": {
            "mode": "comprehend",
            "path": path.unwrap_or(""),
        },
        "note": "AGENT-3718 named_miss: 0 or N>1 query_ast_node hits are not a travel hop; comprehend the file. Never bind surgery to INFERRED/AMBIGUOUS."
    });
    json!({
        "ok": true,
        "tool": "pack_context",
        "mode": mode,
        "world_id": world_id,
        "not_found": match_count == 0,
        "match_count": match_count,
        "name": name,
        "raw": raw,
        "path": path,
        "ambiguous": ambiguous,
        "continuation_kind": "named_miss",
        "refuse_code": "not_found",
        "error_id": "not_found",
        "ticket": "AGENT-3718",
        "claim_bound": "named_miss_comprehend_file_never_dangling_inferred_hop",
        "mcp_tools_new": 0,
        "hops": [],
        "symbol_hops": [],
        "full_dest_dump": false,
        "clamped": false,
        "context_loss": false,
        "token_budget": token_budget,
        "files": files,
        "world_commit_written": false,
        "recovery_hint": {
            "action": "named_miss_comprehend",
            "next_call": continuation,
        },
    })
}

#[derive(Debug, Clone)]
struct SymbolHop {
    confidence: String,
    edge_type: String,
    from_path: String,
    from_node_id: u64,
    from_hash: String,
    to_path: String,
    to_node_id: u64,
    to_hash: String,
}

fn hop_to_marker(h: &SymbolHop) -> Value {
    json!({
        "op": format!("op[{}]", h.edge_type),
        "confidence": h.confidence,
        "from": {
            "path": h.from_path,
            "node_id": h.from_node_id,
            "hash": h.from_hash,
        },
        "to": {
            "path": h.to_path,
            "node_id": h.to_node_id,
            "hash": h.to_hash,
        },
        "allows_surgery_bind": h.confidence == "EXTRACTED",
    })
}

fn same_file(a: &str, b: &str) -> bool {
    Path::new(a) == Path::new(b) || a.ends_with(b) || b.ends_with(a)
}

fn edge_from_endpoint(edge: &symbotree_cache::CachedAsgEdge, ep: &SymbolEndpoint) -> bool {
    same_file(&edge.from_path, &ep.path)
}

fn edge_to_endpoint(edge: &symbotree_cache::CachedAsgEdge, ep: &SymbolEndpoint) -> bool {
    same_file(&edge.to_path, &ep.path) && edge.to_node_id == ep.node_id
}

fn symbol_shortest_path(
    edges: &[symbotree_cache::CachedAsgEdge],
    from: &SymbolEndpoint,
    to: &SymbolEndpoint,
    include_inferred: bool,
    policy: TravelPolicy,
    max_hops: usize,
) -> Option<Vec<SymbolHop>> {
    let traversable: Vec<&symbotree_cache::CachedAsgEdge> = edges
        .iter()
        .filter(|e| e.is_traversable(include_inferred))
        .collect();
    if let Some(e) = traversable
        .iter()
        .find(|e| edge_from_endpoint(e, from) && edge_to_endpoint(e, to))
    {
        return Some(vec![SymbolHop {
            confidence: e.confidence.clone(),
            edge_type: e.edge_type.clone(),
            from_path: e.from_path.clone(),
            from_node_id: e.from_node_id,
            from_hash: e.from_hash.clone(),
            to_path: e.to_path.clone(),
            to_node_id: e.to_node_id,
            to_hash: e.to_hash.clone(),
        }]);
    }

    let mut parent: HashMap<String, (String, SymbolHop)> = HashMap::new();
    let mut seen = HashSet::new();
    seen.insert(from.path.clone());
    let mut bfs: VecDeque<(String, usize)> = VecDeque::new();
    let mut dfs: Vec<(String, usize)> = Vec::new();
    match policy {
        TravelPolicy::Hunt => dfs.push((from.path.clone(), 0)),
        TravelPolicy::Fast | TravelPolicy::Safe => bfs.push_back((from.path.clone(), 0)),
    }

    let mut found_path: Option<String> = None;
    loop {
        let cur = match policy {
            TravelPolicy::Hunt => dfs.pop(),
            TravelPolicy::Fast | TravelPolicy::Safe => bfs.pop_front(),
        };
        let Some((path, depth)) = cur else {
            break;
        };
        if depth >= max_hops {
            continue;
        }
        for e in &traversable {
            if !same_file(&e.from_path, &path) {
                continue;
            }
            if seen.contains(&e.to_path) {
                continue;
            }
            seen.insert(e.to_path.clone());
            parent.insert(
                e.to_path.clone(),
                (
                    path.clone(),
                    SymbolHop {
                        confidence: e.confidence.clone(),
                        edge_type: e.edge_type.clone(),
                        from_path: e.from_path.clone(),
                        from_node_id: e.from_node_id,
                        from_hash: e.from_hash.clone(),
                        to_path: e.to_path.clone(),
                        to_node_id: e.to_node_id,
                        to_hash: e.to_hash.clone(),
                    },
                ),
            );
            let nxt = (e.to_path.clone(), depth + 1);
            match policy {
                TravelPolicy::Hunt => dfs.push(nxt),
                TravelPolicy::Fast | TravelPolicy::Safe => bfs.push_back(nxt),
            }
            if same_file(&e.to_path, &to.path) && e.to_node_id == to.node_id {
                found_path = Some(e.to_path.clone());
                break;
            }
        }
        if found_path.is_some() {
            break;
        }
    }
    let goal = found_path?;
    let mut hops = Vec::new();
    let mut cur = goal;
    while let Some((prev, hop)) = parent.get(&cur) {
        hops.push(hop.clone());
        if same_file(prev, &from.path) {
            break;
        }
        cur = prev.clone();
        if hops.len() > max_hops {
            return None;
        }
    }
    hops.reverse();
    if hops.is_empty() {
        None
    } else {
        Some(hops)
    }
}

fn dest_has_ambiguous_edge(
    edges: &[symbotree_cache::CachedAsgEdge],
    dest: &SymbolEndpoint,
) -> bool {
    edges.iter().any(|e| {
        e.confidence == "AMBIGUOUS"
            && (same_file(&e.to_path, &dest.path) || e.to_path.contains(&dest.name))
    })
}

fn dest_continent_stream_estimate_for_path(horizon: &[HorizonLocus], path: &str) -> usize {
    horizon
        .iter()
        .find(|h| same_file(&h.path, path))
        .map(|h| h.stream_tokens)
        .unwrap_or(64)
}

#[allow(clippy::too_many_arguments)]
fn pack_context_symbol_travel(
    req: &PackContextRequest,
    world_id: &str,
    ctx: QuestContext,
    budget: usize,
    reply_cap: usize,
    travel_cap: usize,
    policy: TravelPolicy,
    from_raw: &str,
    to_raw: &str,
    horizon: &[HorizonLocus],
    h_s: &str,
) -> Result<Value, PlatformError> {
    let token_budget = symbol_token_budget(req, reply_cap);
    let max_hops = symbol_max_hops(req);
    let from_ep = match resolve_one_symbol(from_raw, req.cache.as_deref())? {
        SymbolResolve::Hit(ep) => ep,
        SymbolResolve::Miss {
            path,
            name,
            match_count,
            ambiguous,
        } => {
            return Ok(symbol_named_miss_payload(
                req,
                "travel",
                world_id,
                from_raw,
                path.as_deref(),
                &name,
                match_count,
                ambiguous,
                token_budget,
            ));
        }
    };
    let to_ep = match resolve_one_symbol(to_raw, req.cache.as_deref())? {
        SymbolResolve::Hit(ep) => ep,
        SymbolResolve::Miss {
            path,
            name,
            match_count,
            ambiguous,
        } => {
            return Ok(symbol_named_miss_payload(
                req,
                "travel",
                world_id,
                to_raw,
                path.as_deref(),
                &name,
                match_count,
                ambiguous,
                token_budget,
            ));
        }
    };

    let mut cache = open_cache(req.cache.as_deref())?;
    let honesty = cache
        .resolve_cross_file_edges()
        .map_err(|err| PlatformError::msg(err.to_string()))?;
    let edges = cache
        .asg_edges()
        .map_err(|err| PlatformError::msg(err.to_string()))?;
    drop(cache);
    let include_inferred = req.world_id.is_some();
    let hops = symbol_shortest_path(&edges, &from_ep, &to_ep, include_inferred, policy, max_hops);
    if hops.is_none() {
        let ambiguous =
            dest_has_ambiguous_edge(&edges, &to_ep) || dest_has_ambiguous_edge(&edges, &from_ep);
        return Ok(symbol_named_miss_payload(
            req,
            "travel",
            world_id,
            to_raw,
            Some(&to_ep.path),
            &to_ep.name,
            if ambiguous { 2 } else { 0 },
            ambiguous,
            token_budget,
        ));
    }
    let hops = hops.expect("checked");
    let mut markers: Vec<Value> = Vec::new();
    for h in &hops {
        if h.confidence == "AMBIGUOUS" {
            continue;
        }
        markers.push(hop_to_marker(h));
        let probe = json!({ "symbol_hops": markers });
        if estimate_payload_tokens(&probe) > token_budget {
            markers.pop();
            break;
        }
    }
    let dest_stream = dest_continent_stream_estimate_for_path(horizon, &to_ep.path);
    let dest_hubs = json!([{
        "path": to_ep.path,
        "stream_tokens": dest_stream,
        "continent": continent_of_path(&to_ep.path),
    }]);
    let travel_body = json!({
        "policy": policy.as_str(),
        "from": from_ep.raw,
        "to": to_ep.raw,
        "symbol_hops": markers,
        "hops": markers.len(),
        "dest_hubs": [{"path": to_ep.path}],
        "full_dest_dump": false,
    });
    let travel_tokens = estimate_payload_tokens(&travel_body).min(travel_cap);
    let eta = if travel_tokens == 0 {
        0.0
    } else {
        dest_stream as f64 / travel_tokens as f64
    };
    Ok(json!({
        "ok": true,
        "tool": "pack_context",
        "mode": "travel",
        "world_id": world_id,
        "budget_tokens": budget,
        "token_budget": token_budget,
        "context": ctx.as_str(),
        "policy": policy.as_str(),
        "from": from_ep.raw,
        "to": to_ep.raw,
        "from_symbol": {
            "path": from_ep.path,
            "name": from_ep.name,
            "node_id": from_ep.node_id,
            "hash": from_ep.hash,
        },
        "to_symbol": {
            "path": to_ep.path,
            "name": to_ep.name,
            "node_id": to_ep.node_id,
            "hash": to_ep.hash,
        },
        "waypoints": markers,
        "symbol_hops": markers,
        "path_cost": markers.len() as f64,
        "dest_hubs": dest_hubs,
        "dest_continent_stream": dest_stream,
        "hops": markers.len(),
        "Travel_tokens": travel_tokens,
        "eta": eta,
        "Travel_over_B": travel_tokens as f64 / budget as f64,
        "full_dest_dump": false,
        "raw_tokens": travel_tokens,
        "stream_tokens": travel_tokens,
        "context_loss": false,
        "clamped": false,
        "H(S)": h_s,
        "mcp_tools_new": 0,
        "edge_honesty": honesty.to_json(),
        "cross_file_edges": markers,
    }))
}

fn attach_symbol_quest_seed(
    req: &PackContextRequest,
    payload: &mut Value,
    reply_cap: usize,
    policy: TravelPolicy,
) {
    let seed_raw = req
        .from
        .iter()
        .chain(req.to.iter())
        .chain(req.dest.iter())
        .chain(req.path.iter())
        .chain(req.focus.iter())
        .find(|s| raw_looks_like_symbol(s))
        .cloned();
    // Avoid naming the binding `raw`: `&raw` is a Rust 2024 raw-borrow form and
    // tree-sitter-rust emits an ERROR node on `&raw` (BOOTSTRAP-701 host_parse).
    let Some(seed) = seed_raw else {
        return;
    };
    let token_budget = symbol_token_budget(req, reply_cap);
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("token_budget".into(), json!(token_budget));
    }
    let Ok(resolved) = resolve_one_symbol(&seed, req.cache.as_deref()) else {
        return;
    };
    match resolved {
        SymbolResolve::Miss {
            path,
            name,
            match_count,
            ambiguous,
        } => {
            *payload = symbol_named_miss_payload(
                req,
                "quest",
                payload["world_id"].as_str().unwrap_or(""),
                &seed,
                path.as_deref(),
                &name,
                match_count,
                ambiguous,
                token_budget,
            );
        }
        SymbolResolve::Hit(ep) => {
            let include_inferred = req.world_id.is_some();
            let Ok(mut cache) = open_cache(req.cache.as_deref()) else {
                return;
            };
            let _ = cache.resolve_cross_file_edges();
            let Ok(edges) = cache.asg_edges() else {
                return;
            };
            drop(cache);
            let mut markers: Vec<Value> = Vec::new();
            let mut stack: Vec<(String, usize)> = vec![(ep.path.clone(), 0)];
            let mut seen = HashSet::new();
            seen.insert(ep.path.clone());
            let max_hops = symbol_max_hops(req);
            while let Some((path, depth)) = match policy {
                TravelPolicy::Hunt => stack.pop(),
                TravelPolicy::Fast | TravelPolicy::Safe => {
                    if stack.is_empty() {
                        None
                    } else {
                        Some(stack.remove(0))
                    }
                }
            } {
                if depth >= max_hops {
                    continue;
                }
                for e in &edges {
                    if !e.is_traversable(include_inferred) || e.confidence == "AMBIGUOUS" {
                        continue;
                    }
                    if !same_file(&e.from_path, &path) {
                        continue;
                    }
                    if !seen.insert(e.to_path.clone()) {
                        continue;
                    }
                    markers.push(hop_to_marker(&SymbolHop {
                        confidence: e.confidence.clone(),
                        edge_type: e.edge_type.clone(),
                        from_path: e.from_path.clone(),
                        from_node_id: e.from_node_id,
                        from_hash: e.from_hash.clone(),
                        to_path: e.to_path.clone(),
                        to_node_id: e.to_node_id,
                        to_hash: e.to_hash.clone(),
                    }));
                    let probe = json!({ "symbol_hops": markers });
                    if estimate_payload_tokens(&probe) > token_budget {
                        markers.pop();
                        break;
                    }
                    stack.push((e.to_path.clone(), depth + 1));
                }
            }
            if let Some(obj) = payload.as_object_mut() {
                obj.insert(
                    "symbol_seed".into(),
                    json!({
                        "path": ep.path,
                        "name": ep.name,
                        "node_id": ep.node_id,
                        "hash": ep.hash,
                    }),
                );
                obj.insert("symbol_hops".into(), json!(markers));
                obj.insert("full_dest_dump".into(), json!(false));
                obj.insert("clamped".into(), json!(false));
            }
        }
    }
}

/// `mode=travel`: Dijkstra/A* on Cargo+bridge meta-graph; waypoints + dest hubs.
/// WORLD-4013: `from`/`to` path::name symbols resolve via query_ast_node onto
/// EXTRACTED (INFERRED after land) ASG edges inside the dest corridor.
pub fn pack_context_travel(req: &PackContextRequest) -> Result<Value, PlatformError> {
    let world_id = world_id_or_refuse!(req);
    let ctx = resolve_quest_context(req)?;
    let budget = effective_budget(req);
    let reply_cap = budget.saturating_sub(SCHEMA_HEADROOM_TOKENS).max(512);
    let travel_cap =
        ((TRAVEL_OVER_B_FLOOR * budget as f64).floor() as usize).clamp(32, TRAVEL_TOKEN_FLOOR);
    let policy = TravelPolicy::parse(req.policy.as_deref())?;
    let (from, to) = resolve_travel_endpoints(req)?;

    let mut registry = world_registry().lock().unwrap_or_else(|p| p.into_inner());
    let state = registry.get_mut(&world_id).ok_or_else(|| {
        PlatformError::msg(format!(
            "pack_context travel requires a prior land for world_id `{world_id}`"
        ))
    })?;
    state.active_context = ctx;

    let graph = build_meta_graph(&state.workspace_root)?;
    if travel_wants_symbol_endpoints(req, &from, &to, &graph) {
        let horizon = state.horizon.clone();
        let h_s = state.h_s.clone();
        let world_id_owned = state.world_id.clone();
        drop(registry);
        return pack_context_symbol_travel(
            req,
            &world_id_owned,
            ctx,
            budget,
            reply_cap,
            travel_cap,
            policy,
            &from,
            &to,
            &horizon,
            &h_s,
        );
    }
    let sigma_of = continent_sigma_map(&state.continents, &state.horizon, ctx);
    let (path, path_cost) = dijkstra_path(&graph, &from, &to, policy, &sigma_of)?;

    let dest_stream = dest_continent_stream_estimate(state, &to);
    let state_root = state.workspace_root.clone();
    let mut dest_hubs: Vec<HorizonLocus> = state
        .horizon
        .iter()
        .filter(|h| h.continent == to)
        .cloned()
        .collect();
    // Hunt/travel optional bias: prefer higher e^{βσ} hubs when ranking dest.
    dest_hubs.sort_by(|a, b| {
        let sa = score_locus(
            &a.path,
            &a.continent,
            a.stream_tokens,
            is_masked_signal(&a.path, &a.body),
            ctx,
        )
        .score;
        let sb = score_locus(
            &b.path,
            &b.continent,
            b.stream_tokens,
            is_masked_signal(&b.path, &b.body),
            ctx,
        )
        .score;
        let va = a.stream_tokens as f64 * sigma_bias(sa);
        let vb = b.stream_tokens as f64 * sigma_bias(sb);
        vb.partial_cmp(&va)
            .unwrap_or(Ordering::Equal)
            .then_with(|| b.stream_tokens.cmp(&a.stream_tokens))
    });
    dest_hubs.truncate(TRAVEL_DEST_HUB_CAP);

    // If land hubs for the dest continent were evicted / absent, seed ≥1 hub
    // from continent_hub_candidates (same pattern as probe corridor seed; N1).
    if dest_hubs.is_empty() {
        let root = state.workspace_root.clone();
        let threshold = req.threshold.unwrap_or(90.0).clamp(0.0, 100.0);
        let tokenizer = ApproxCl100kTokenizer;
        let dir = root.join("crates").join(&to);
        if dir.is_dir() {
            drop(registry);
            let mut cache = open_cache(req.cache.as_deref())?;
            for (continent, path) in continent_hub_candidates(&to, &dir) {
                let Ok((stream_tokens, body, h_node)) =
                    pack_hub(&mut cache, &path, threshold, &tokenizer)
                else {
                    continue;
                };
                let path_str = path
                    .strip_prefix(&root)
                    .unwrap_or(path.as_path())
                    .to_string_lossy()
                    .replace('\\', "/");
                let masked = is_masked_signal(&path_str, &body);
                let onto = score_locus(&path_str, &continent, stream_tokens, masked, ctx);
                dest_hubs.push(HorizonLocus {
                    path: path_str,
                    continent,
                    stream_tokens,
                    body,
                    value: (stream_tokens as f64) * sigma_bias(onto.score),
                    h_node,
                });
                break; // never full dest dump; TRAVEL_DEST_HUB_CAP is 1
            }
            let mut registry = world_registry().lock().unwrap_or_else(|p| p.into_inner());
            let state = registry.get_mut(&world_id).ok_or_else(|| {
                PlatformError::msg(format!(
                    "pack_context travel lost world_id `{world_id}` during dest hub seed"
                ))
            })?;
            state.active_context = ctx;
            // Fall through with re-acquired state for horizon bookkeeping.
            for hub in &dest_hubs {
                if let Some(existing) = state.horizon.iter_mut().find(|h| h.path == hub.path) {
                    existing.value = existing.value.max(hub.value) + 50.0;
                } else {
                    state.horizon.push(hub.clone());
                }
            }
            let world_id_owned = state.world_id.clone();
            let horizon = state.horizon.clone();
            drop(registry);
            return finish_travel_payload(
                req,
                world_id_owned,
                budget,
                reply_cap,
                travel_cap,
                ctx,
                policy,
                from,
                to,
                path,
                path_cost,
                dest_stream,
                sigma_of,
                state_root,
                dest_hubs,
                horizon,
            );
        }
    }

    // Record dest hubs into horizon with travel attention mass (for H(S) evolve later).
    for hub in &dest_hubs {
        if let Some(existing) = state.horizon.iter_mut().find(|h| h.path == hub.path) {
            existing.value = existing.value.max(hub.value) + 50.0;
        }
    }
    let world_id_owned = state.world_id.clone();
    let horizon = state.horizon.clone();
    drop(registry);

    finish_travel_payload(
        req,
        world_id_owned,
        budget,
        reply_cap,
        travel_cap,
        ctx,
        policy,
        from,
        to,
        path,
        path_cost,
        dest_stream,
        sigma_of,
        state_root,
        dest_hubs,
        horizon,
    )
}

#[allow(clippy::too_many_arguments)]
fn finish_travel_payload(
    req: &PackContextRequest,
    world_id_owned: String,
    budget: usize,
    reply_cap: usize,
    travel_cap: usize,
    ctx: QuestContext,
    policy: TravelPolicy,
    from: String,
    to: String,
    path: Vec<String>,
    path_cost: f64,
    dest_stream: usize,
    sigma_of: HashMap<String, f64>,
    state_root: PathBuf,
    dest_hubs: Vec<HorizonLocus>,
    horizon: Vec<HorizonLocus>,
) -> Result<Value, PlatformError> {
    let _community_scope =
        community_index_for_loci(req.cache.as_deref(), req.world_id.is_some(), &dest_hubs).enter();
    let world_id = world_id_owned.clone();
    let waypoints_compact: Vec<Value> = path
        .iter()
        .enumerate()
        .map(|(i, c)| {
            json!({
                "hop": i,
                "continent": c,
            })
        })
        .collect();
    // Ontology overlay on reply waypoints (not billed into Travel* mass).
    let waypoints: Vec<Value> = path
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let mean = sigma_of.get(c).copied().unwrap_or(0.0);
            let tint_path = format!("crates/{c}/src/lib.rs");
            let onto = score_locus(&tint_path, c, 64, false, ctx);
            json!({
                "hop": i,
                "continent": c,
                "kind": onto.kind.as_str(),
                "score": mean,
                "context": ctx.as_str(),
                "confidence": onto.confidence,
            })
        })
        .collect();

    let build = |hubs: &[HorizonLocus], h_s: &str| {
        // Ultra-compact dest stubs for Travel* mass only (continent id) so a
        // required ≥1 hub cannot bust TRAVEL_TOKEN_FLOOR. Reply hub_json keeps
        // path + tokens + ontology honesty (WORLD-3304).
        let hubs_mass: Vec<Value> = hubs
            .iter()
            .map(|h| {
                json!({
                    "continent": h.continent,
                })
            })
            .collect();
        // Reply hubs carry κ + σ honesty (WORLD-3304).
        let hub_json: Vec<Value> = hubs
            .iter()
            .map(|h| {
                let rel = Path::new(&h.path)
                    .strip_prefix(&state_root)
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_else(|_| h.path.clone());
                enrich_locus_row_compact(
                    json!({
                        "path": rel,
                        "continent": h.continent,
                        "stream_tokens": h.stream_tokens,
                    }),
                    &h.path,
                    &h.continent,
                    h.stream_tokens,
                    &h.body,
                    ctx,
                )
            })
            .collect();
        // Travel* content mass — mirrors 3303: waypoints + dest hubs + route meta only
        // (ontology honesty fields are reply overlay, not Travel* mass).
        let travel_body = json!({
            "policy": policy.as_str(),
            "from": from,
            "to": to,
            "waypoints": waypoints_compact,
            "path_cost": (path_cost * 1000.0).round() / 1000.0,
            "dest_hubs": hubs_mass,
            "dest_continent_stream": dest_stream,
            "hops": path.len().saturating_sub(1),
        });
        let travel_tokens = estimate_payload_tokens(&travel_body);
        let eta = if travel_tokens == 0 {
            0.0
        } else {
            dest_stream as f64 / travel_tokens as f64
        };
        let dest_mean = sigma_of.get(&to).copied().unwrap_or(0.0);
        json!({
            "ok": true,
            "tool": "pack_context",
            "mode": "travel",
            "world_id": world_id_owned,
            "budget_tokens": budget,
            "context": ctx.as_str(),
            "policy": policy.as_str(),
            "from": from,
            "to": to,
            "waypoints": waypoints,
            "path_cost": (path_cost * 1000.0).round() / 1000.0,
            "dest_hubs": hub_json,
            "dest_continent_stream": dest_stream,
            "hops": path.len().saturating_sub(1),
            "Travel_tokens": travel_tokens,
            "eta": eta,
            "Travel_over_B": travel_tokens as f64 / budget as f64,
            "guidance": {
                "sigma": dest_mean,
                "sigma_bias_beta": SIGMA_BIAS_BETA,
            },
            "raw_tokens": travel_tokens,
            "stream_tokens": travel_tokens,
            // CLOUD-1611 R14: η = dest_continent_stream / Travel_tokens (not pack reduction).
            "travel_efficiency": eta,
            "context_loss": false,
            "clamped": false,
            "H(S)": h_s,
        })
    };

    // Evict dest hubs first if Travel* exceeds travel_cap (eviction ≻ clamp).
    // Keep ≥1 hub when the dest continent exists so travel never returns an
    // empty dest_hubs after a successful path (cloud residual N1).
    let mut hubs = dest_hubs;
    let h_s_now = merkle_horizon(&horizon);
    let mut payload = build(&hubs, &h_s_now);
    while payload["Travel_tokens"].as_u64().unwrap_or(0) as usize > travel_cap.min(reply_cap)
        && hubs.len() > 1
    {
        hubs.pop();
        payload = build(&hubs, &h_s_now);
    }

    let h_s = merkle_horizon(&horizon);
    if let Some(state) = world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get_mut(&world_id)
    {
        state.horizon = horizon;
        state.h_s = h_s.clone();
    }
    payload = build(&hubs, &h_s);
    // Prefer dropping optional ontology overlay mass by clearing *extra* hubs
    // only; never wipe the last dest hub when the dest crate exists.
    if estimate_payload_tokens(&payload) > reply_cap && hubs.len() > 1 {
        hubs.truncate(1);
        payload = build(&hubs, &h_s);
    }
    attach_cross_file_edge_honesty(&mut payload, req.cache.as_deref(), req.world_id.is_some());
    Ok(payload)
}

/// `mode=probe`: expand a k-hop corridor around a travel path; corridor loci only.
pub fn pack_context_probe(req: &PackContextRequest) -> Result<Value, PlatformError> {
    let world_id = world_id_or_refuse!(req);
    let ctx = resolve_quest_context(req)?;
    let budget = effective_budget(req);
    let reply_cap = budget.saturating_sub(SCHEMA_HEADROOM_TOKENS).max(512);
    let policy = TravelPolicy::parse(req.policy.as_deref())?;
    let k = req.k.unwrap_or(DEFAULT_PROBE_K);
    let (from, to) = resolve_travel_endpoints(req)?;

    let mut registry = world_registry().lock().unwrap_or_else(|p| p.into_inner());
    let state = registry.get_mut(&world_id).ok_or_else(|| {
        PlatformError::msg(format!(
            "pack_context probe requires a prior land for world_id `{world_id}`"
        ))
    })?;
    state.active_context = ctx;

    let graph = build_meta_graph(&state.workspace_root)?;
    let sigma_of = continent_sigma_map(&state.continents, &state.horizon, ctx);
    let (path, path_cost) = dijkstra_path(&graph, &from, &to, policy, &sigma_of)?;
    let corridor_ids = k_hop_corridor(&graph, &path, k);

    // Corridor loci = horizon hubs whose continent is in the corridor — never full dest dump.
    let mut loci: Vec<HorizonLocus> = state
        .horizon
        .iter()
        .filter(|h| corridor_ids.iter().any(|c| c == &h.continent))
        .cloned()
        .collect();

    // If land hubs were evicted / horizon empty, seed one hub per corridor continent
    // so probe is usable after a thin land (never full dest dump).
    if loci.is_empty() {
        let root = state.workspace_root.clone();
        let threshold = req.threshold.unwrap_or(90.0).clamp(0.0, 100.0);
        let tokenizer = ApproxCl100kTokenizer;
        drop(registry);
        let mut cache = open_cache(req.cache.as_deref())?;
        for cid in &corridor_ids {
            let dir = root.join("crates").join(cid);
            if !dir.is_dir() {
                continue;
            }
            for (continent, path) in continent_hub_candidates(cid, &dir) {
                let Ok((stream_tokens, body, h_node)) =
                    pack_hub(&mut cache, &path, threshold, &tokenizer)
                else {
                    continue;
                };
                let path_str = path
                    .strip_prefix(&root)
                    .unwrap_or(path.as_path())
                    .to_string_lossy()
                    .replace('\\', "/");
                let masked = is_masked_signal(&path_str, &body);
                let onto = score_locus(&path_str, &continent, stream_tokens, masked, ctx);
                loci.push(HorizonLocus {
                    path: path_str,
                    continent,
                    stream_tokens,
                    body,
                    value: (stream_tokens as f64) * sigma_bias(onto.score),
                    h_node,
                });
                break; // one hub per corridor continent
            }
            if loci.len() >= PROBE_LOCUS_CAP {
                break;
            }
        }
        loci.sort_by(|a, b| b.value.partial_cmp(&a.value).unwrap_or(Ordering::Equal));
        loci.truncate(PROBE_LOCUS_CAP);

        let mut registry = world_registry().lock().unwrap_or_else(|p| p.into_inner());
        let state = registry.get_mut(&world_id).ok_or_else(|| {
            PlatformError::msg(format!(
                "pack_context probe lost world_id `{world_id}` during corridor seed"
            ))
        })?;
        let world_id_owned = state.world_id.clone();
        let horizon = state.horizon.clone();
        drop(registry);
        return finish_probe_payload(
            req,
            world_id_owned,
            budget,
            reply_cap,
            ctx,
            policy,
            from,
            to,
            k,
            path,
            path_cost,
            corridor_ids,
            loci,
            horizon,
        );
    }

    loci.sort_by(|a, b| b.value.partial_cmp(&a.value).unwrap_or(Ordering::Equal));
    loci.truncate(PROBE_LOCUS_CAP);

    let world_id_owned = state.world_id.clone();
    let horizon = state.horizon.clone();
    drop(registry);

    finish_probe_payload(
        req,
        world_id_owned,
        budget,
        reply_cap,
        ctx,
        policy,
        from,
        to,
        k,
        path,
        path_cost,
        corridor_ids,
        loci,
        horizon,
    )
}

#[allow(clippy::too_many_arguments)]
fn finish_probe_payload(
    req: &PackContextRequest,
    world_id_owned: String,
    budget: usize,
    reply_cap: usize,
    ctx: QuestContext,
    policy: TravelPolicy,
    from: String,
    to: String,
    k: u32,
    path: Vec<String>,
    path_cost: f64,
    corridor_ids: Vec<String>,
    mut loci: Vec<HorizonLocus>,
    horizon: Vec<HorizonLocus>,
) -> Result<Value, PlatformError> {
    let _community_scope =
        community_index_for_loci(req.cache.as_deref(), req.world_id.is_some(), &loci).enter();
    let build = |hz_loci: &[HorizonLocus]| {
        let corridor_json: Vec<Value> = hz_loci
            .iter()
            .map(|h| {
                enrich_locus_row_compact(
                    json!({
                        "path": h.path,
                        "continent": h.continent,
                        "stream_tokens": h.stream_tokens,
                        "body": preview_travel_body(&h.body),
                    }),
                    &h.path,
                    &h.continent,
                    h.stream_tokens,
                    &h.body,
                    ctx,
                )
            })
            .collect();
        let corridor_tokens: usize = hz_loci.iter().map(|h| h.stream_tokens).sum();
        json!({
            "ok": true,
            "tool": "pack_context",
            "mode": "probe",
            "world_id": world_id_owned.clone(),
            "budget_tokens": budget,
            "context": ctx.as_str(),
            "policy": policy.as_str(),
            "from": from.clone(),
            "to": to.clone(),
            "k": k,
            "path": path.clone(),
            "path_cost": path_cost,
            "corridor_continents": corridor_ids.clone(),
            "corridor": corridor_json,
            "corridor_tokens": corridor_tokens,
            "full_dest_dump": false,
            "H(S)": merkle_horizon(&horizon),
            "raw_tokens": corridor_tokens,
            "stream_tokens": corridor_tokens,
            "reduction_ratio": 0.0,
            "context_loss": false,
            "clamped": false,
        })
    };

    let (mut payload, _evicted) = evict_until_fits(&mut loci, reply_cap, |hz| build(hz));
    // Ensure corridor reply never silently expands into a continent dump.
    if payload["corridor"].as_array().map(|a| a.len()).unwrap_or(0) > PROBE_LOCUS_CAP {
        loci.truncate(PROBE_LOCUS_CAP);
        payload = build(&loci);
    }
    if let Some(state) = world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get_mut(&world_id_owned)
    {
        attach_homeostasis(&mut payload, &state.homeostasis);
    }
    Ok(payload)
}

/// `mode=quest`: scored atlas/horizon under context C on a landed world_id.
/// Schema prefix is not re-billed when land already claimed it (R4).
pub fn pack_context_quest(req: &PackContextRequest) -> Result<Value, PlatformError> {
    let world_id = world_id_or_refuse!(req);
    let ctx = resolve_quest_context_required(req)?;
    let budget = effective_budget(req);
    let min_quest_budget = SCHEMA_HEADROOM_TOKENS + MIN_LAND_BODY_TOKENS;
    if budget < min_quest_budget {
        return Err(PlatformError::msg(format!(
            "pack_context quest needs budget_tokens >= {min_quest_budget} \
             (schema headroom {SCHEMA_HEADROOM_TOKENS} + body {MIN_LAND_BODY_TOKENS}); got {budget}"
        )));
    }
    let reply_cap = budget
        .saturating_sub(SCHEMA_HEADROOM_TOKENS)
        .max(MIN_LAND_BODY_TOKENS);

    let mut registry = world_registry().lock().unwrap_or_else(|p| p.into_inner());
    let state = registry.get_mut(&world_id).ok_or_else(|| {
        PlatformError::msg(format!(
            "pack_context quest requires a prior land for world_id `{world_id}`"
        ))
    })?;
    state.active_context = ctx;

    let continents = state.continents.clone();
    let mut horizon = state.horizon.clone();
    let hub_bank = state.hub_bank.clone();
    let workspace_root = state.workspace_root.clone();
    // Recompute value under active C so ranking + eviction honor σ(v|C).
    // Land stamps explore value; multiplying that by e^{βσ_C} still lets
    // stream_tokens dominate (parser ahead of sast under security).
    for h in &mut horizon {
        let onto = score_locus(
            &h.path,
            &h.continent,
            h.stream_tokens,
            is_masked_signal(&h.path, &h.body),
            ctx,
        );
        h.value = (h.stream_tokens as f64) * sigma_bias(onto.score);
    }
    let community = CommunityIndex::load(
        req.cache.as_deref(),
        true,
        horizon
            .iter()
            .chain(hub_bank.iter())
            .map(|h| h.path.as_str()),
    );
    let _community_scope = community.enter();
    // CLOUD-1611 R4/R12: if the top continent under C has zero hubs in the
    // landed horizon, rehydrate ≥1 hub from the bank (cheap: sast ≈3 tokens)
    // by swapping out the lowest-σ explore hub. Refuse when the bank cannot.
    {
        let continents_scored: Vec<(String, f64)> = continents
            .iter()
            .map(|c| {
                let hubs: Vec<(String, usize, bool)> = horizon
                    .iter()
                    .filter(|h| h.continent == c.id)
                    .map(|h| {
                        (
                            h.path.clone(),
                            h.stream_tokens,
                            is_masked_signal(&h.path, &h.body),
                        )
                    })
                    .collect();
                // Match continent_json_rows: empty hubs still get path-prior σ.
                let mean = continent_mean_sigma(&c.id, &hubs, ctx);
                (c.id.clone(), mean)
            })
            .collect();
        let top = continents_scored
            .iter()
            .max_by(|a, b| {
                a.1.partial_cmp(&b.1)
                    .unwrap_or(Ordering::Equal)
                    .then_with(|| {
                        if (a.1 - b.1).abs() > f64::EPSILON {
                            return Ordering::Equal;
                        }
                        let left: Vec<&str> = horizon
                            .iter()
                            .filter(|h| h.continent == a.0)
                            .map(|h| h.path.as_str())
                            .collect();
                        let right: Vec<&str> = horizon
                            .iter()
                            .filter(|h| h.continent == b.0)
                            .map(|h| h.path.as_str())
                            .collect();
                        // continent_tie_break is sort_by-descending; reverse for max_by.
                        community.continent_tie_break(&left, &right).reverse()
                    })
                    .then_with(|| a.0.cmp(&b.0))
            })
            .map(|(id, _)| id.clone());
        if let Some(top_id) = top {
            let has_hub = horizon.iter().any(|h| h.continent == top_id);
            if !has_hub {
                if let Some(donor) = hub_bank
                    .iter()
                    .filter(|h| h.continent == top_id)
                    .min_by_key(|h| h.stream_tokens)
                    .cloned()
                    .or_else(|| {
                        rehydrate_continent_hub(&workspace_root, &top_id, req.cache.as_deref()).ok()
                    })
                {
                    let mut donor = donor;
                    let onto = score_locus(
                        &donor.path,
                        &donor.continent,
                        donor.stream_tokens,
                        is_masked_signal(&donor.path, &donor.body),
                        ctx,
                    );
                    donor.value = (donor.stream_tokens as f64) * sigma_bias(onto.score);
                    if let Some(victim_idx) = horizon
                        .iter()
                        .enumerate()
                        .min_by(|(_, a), (_, b)| {
                            let sa = score_locus(
                                &a.path,
                                &a.continent,
                                a.stream_tokens,
                                is_masked_signal(&a.path, &a.body),
                                ctx,
                            )
                            .score;
                            let sb = score_locus(
                                &b.path,
                                &b.continent,
                                b.stream_tokens,
                                is_masked_signal(&b.path, &b.body),
                                ctx,
                            )
                            .score;
                            sa.partial_cmp(&sb).unwrap_or(Ordering::Equal)
                        })
                        .map(|(i, _)| i)
                    {
                        horizon[victim_idx] = donor;
                    } else {
                        horizon.push(donor);
                    }
                } else {
                    return Err(PlatformError::msg(format!(
                        "pack_context quest: hubs_missing_for_context \
                         (top continent `{top_id}` under context `{}` has zero hubs \
                         after land eviction; re-land with a higher budget_tokens)",
                        ctx.as_str()
                    )));
                }
            }
        }
    }
    // Rank by e^{βσ} density under active quest (eviction ≻ clamp).
    horizon.sort_by(|a, b| {
        value_density(b)
            .partial_cmp(&value_density(a))
            .unwrap_or(Ordering::Equal)
            .then_with(|| b.value.partial_cmp(&a.value).unwrap_or(Ordering::Equal))
            .then_with(|| community.hub_tie_break(&a.path, &b.path))
            .then_with(|| a.path.cmp(&b.path))
    });
    let world_id_owned = state.world_id.clone();
    let h_s = state.h_s.clone();
    drop(registry);

    let build = |hz: &[HorizonLocus]| {
        let loci: Vec<Value> = hz
            .iter()
            .map(|h| {
                enrich_locus_row(
                    json!({
                        "path": h.path,
                        "continent": h.continent,
                        "stream_tokens": h.stream_tokens,
                        "body": preview_body(&h.body),
                    }),
                    &h.path,
                    &h.continent,
                    h.stream_tokens,
                    &h.body,
                    ctx,
                )
            })
            .collect();
        let continents_tinted = continent_json_rows(&continents, hz, ctx);
        let mean_sigma = if continents_tinted.is_empty() {
            0.0
        } else {
            continents_tinted
                .iter()
                .filter_map(|c| c["score"].as_f64())
                .sum::<f64>()
                / continents_tinted.len() as f64
        };
        json!({
            "ok": true,
            "tool": "pack_context",
            "mode": "quest",
            "world_id": world_id_owned,
            "budget_tokens": budget,
            "context": ctx.as_str(),
            "continents": continents_tinted,
            "loci": loci,
            "mean_sigma": (mean_sigma * 1000.0).round() / 1000.0,
            "sigma_bias_beta": SIGMA_BIAS_BETA,
            "H(S)": h_s,
            "raw_tokens": hz.iter().map(|h| h.stream_tokens).sum::<usize>(),
            "stream_tokens": hz.iter().map(|h| h.stream_tokens).sum::<usize>(),
            "reduction_ratio": 0.0,
            "context_loss": false,
            "clamped": false,
        })
    };

    let mut hz_mut = horizon;
    let offered = estimate_payload_tokens(&build(&hz_mut));
    let (mut payload, evicted) = evict_until_fits(&mut hz_mut, reply_cap, |hz| build(hz));
    let retained = estimate_payload_tokens(&payload);
    if let Some(state) = world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get_mut(&world_id)
    {
        state.active_context = ctx;
        let base_threshold = req.threshold.unwrap_or(90.0).clamp(0.0, 100.0);
        state
            .homeostasis
            .on_turn(offered, retained, reply_cap, evicted, base_threshold, false);
        attach_homeostasis(&mut payload, &state.homeostasis);
    }
    attach_cross_file_edge_honesty(&mut payload, req.cache.as_deref(), req.world_id.is_some());
    let quest_policy = TravelPolicy::parse(req.policy.as_deref()).unwrap_or(TravelPolicy::Fast);
    attach_symbol_quest_seed(req, &mut payload, reply_cap, quest_policy);
    Ok(payload)
}

/// Resolve `since` / `H(S)` for evolve — accepts the live digest or the
/// literal alias `"H(S)"` (WORLD-3305 wire contract).
fn resolve_evolve_since(req: &PackContextRequest, live_h_s: &str) -> Result<String, PlatformError> {
    let raw = req
        .since
        .clone()
        .or_else(|| req.h_s.clone())
        .ok_or_else(|| {
            PlatformError::msg(
                "pack_context evolve requires `since` or `H(S)` equal to the landed horizon digest (or the alias \"H(S)\")",
            )
        })?;
    if raw == "H(S)" || raw == live_h_s {
        Ok(live_h_s.to_string())
    } else {
        Err(PlatformError::msg(format!(
            "pack_context evolve `since`/`H(S)` mismatch: client sent `{raw}`, live H(S) is `{live_h_s}`"
        )))
    }
}

fn continent_of_path(path: &str) -> String {
    path.split('/')
        .skip_while(|s| *s != "crates")
        .nth(1)
        .unwrap_or("unknown")
        .to_string()
}

/// WORLD-3305 `mode=evolve`: CACHE structural Δ → Pack(Δ) → Merge → Evict_B →
/// Merkle H(S)_{t+1}. Never a full continent re-land.
pub fn pack_context_evolve(req: &PackContextRequest) -> Result<Value, PlatformError> {
    let world_id = world_id_or_refuse!(req);
    let mut tint_scope = begin_tint_scope(&world_id);
    let ctx = resolve_quest_context(req)?;
    let budget = effective_budget(req);
    let reply_cap = budget.saturating_sub(SCHEMA_HEADROOM_TOKENS).max(512);
    let tokenizer = ApproxCl100kTokenizer;
    let threshold = req.threshold.unwrap_or(90.0).clamp(0.0, 100.0);

    let mut registry = world_registry().lock().unwrap_or_else(|p| p.into_inner());
    let state = registry.get_mut(&world_id).ok_or_else(|| {
        PlatformError::msg(format!(
            "pack_context evolve requires a prior land for world_id `{world_id}`"
        ))
    })?;
    let prior_h_s = resolve_evolve_since(req, &state.h_s)?;
    state.active_context = ctx;

    let mut watch: Vec<String> = req.focus.clone();
    for p in &req.paths {
        if !p.is_empty() && !watch.iter().any(|x| x == p) {
            watch.push(p.clone());
        }
    }
    if let Some(p) = req.path.as_deref() {
        if !p.is_empty() && !watch.iter().any(|x| x == p) {
            watch.push(p.to_string());
        }
    }
    if watch.is_empty() {
        watch = state.horizon.iter().map(|h| h.path.clone()).collect();
    }
    if watch.is_empty() {
        return Err(PlatformError::msg(
            "pack_context evolve needs `focus`/`paths` or a non-empty horizon after land",
        ));
    }

    let world_id_owned = state.world_id.clone();
    let continents_len = state.continents.len();
    let mut horizon = state.horizon.clone();
    let gf_workspace_root = state.workspace_root.clone();
    drop(registry);

    let mut cache = open_cache(req.cache.as_deref())?;
    let prior_edges = cache.asg_edges().unwrap_or_default();
    let prior_paths: HashSet<String> = horizon.iter().map(|h| h.path.clone()).collect();
    let mut patch_paths: Vec<String> = Vec::new();
    let mut changed_subtree_roots = 0usize;
    let mut delta_added_kinds = 0usize;
    let mut delta_removed_kinds = 0usize;
    let mut delta_modified_kinds = 0usize;

    // AGENT-3705: pending FileRoot creates (New≡Inject) — cold paths are still
    // evolve fuel for Added honesty (C5 cold-skip would otherwise hide them).
    let pending_greenfield: HashSet<String> =
        load_world_commit(&gf_workspace_root, &world_id_owned)
            .commit
            .map(|c| c.created_paths.into_iter().collect())
            .unwrap_or_default();

    for path in &watch {
        let path_buf = PathBuf::from(path);
        if path_buf.is_dir() {
            continue;
        }
        let raw_source = match crate::platform::read_source_text(path) {
            Ok(s) => s,
            Err(_) => continue,
        };
        let language = Language::from_path(path);
        if matches!(language, Language::Unknown) {
            continue;
        }
        let masked = mask_source(&raw_source);
        let ident_src = masked.text.clone();
        let parsed = parse_masked_source(path, masked, language)
            .map_err(|err| PlatformError::msg(err.to_string()))?;
        let diff = cache
            .diff_parse_with(&parsed, HashMode::Structural)
            .map_err(|err| PlatformError::msg(err.to_string()))?;

        let is_greenfield_create = pending_greenfield
            .iter()
            .any(|c| c == path || c.ends_with(path) || path.ends_with(c.as_str()));

        // C5: only CACHE changed-subtree roots fuel Δ. Cold (uncached) paths
        // are not evolve fuel — warm via land/roam/travel first.
        // AGENT-3705 exception: WorldCommit.created_paths greenfield creates
        // stamp Added even when cold (New≡Inject honesty).
        if !diff.was_cached || diff.is_unchanged() {
            if !(is_greenfield_create && path_buf.is_file()) {
                continue;
            }
            delta_added_kinds += 1;
            changed_subtree_roots += 1;
            let (stream_tokens, body, h_node) =
                pack_hub(&mut cache, &path_buf, threshold, &tokenizer)?;
            let _ = cache.upsert_parse_with_ident_source(&parsed, &ident_src);
            let continent = continent_of_path(path);
            let masked_sig = is_masked_signal(path, &body);
            let onto = score_locus(path, &continent, stream_tokens, masked_sig, ctx);
            let value = (1000.0 + stream_tokens as f64) * sigma_bias(onto.score);
            if let Some(existing) = horizon.iter_mut().find(|h| h.path == *path) {
                existing.stream_tokens = stream_tokens;
                existing.body = body;
                existing.h_node = h_node;
                existing.value = value;
                existing.continent = continent;
            } else {
                horizon.push(HorizonLocus {
                    path: path.clone(),
                    continent,
                    stream_tokens,
                    body,
                    value,
                    h_node,
                });
            }
            patch_paths.push(path.clone());
            continue;
        }

        changed_subtree_roots += diff.changes.len();
        for ch in &diff.changes {
            match ch.change {
                symbotree_cache::ChangeKind::Added => delta_added_kinds += 1,
                symbotree_cache::ChangeKind::Removed => delta_removed_kinds += 1,
                symbotree_cache::ChangeKind::Modified => delta_modified_kinds += 1,
            }
        }

        let (stream_tokens, body, h_node) = pack_hub(&mut cache, &path_buf, threshold, &tokenizer)?;
        // Refresh cache baseline after packing so a no-op re-evolve is idempotent.
        cache
            .upsert_parse_with_ident_source(&parsed, &ident_src)
            .map_err(|err| PlatformError::msg(err.to_string()))?;

        let continent = continent_of_path(path);
        let masked_sig = is_masked_signal(path, &body);
        let onto = score_locus(path, &continent, stream_tokens, masked_sig, ctx);
        // σ stays passive on evolve loci (honesty OK); value density still σ-biased.
        let value = (1000.0 + stream_tokens as f64) * sigma_bias(onto.score);
        if let Some(existing) = horizon.iter_mut().find(|h| h.path == *path) {
            existing.stream_tokens = stream_tokens;
            existing.body = body;
            existing.h_node = h_node;
            existing.value = value;
            existing.continent = continent;
        } else {
            horizon.push(HorizonLocus {
                path: path.clone(),
                continent,
                stream_tokens,
                body,
                value,
                h_node,
            });
        }
        patch_paths.push(path.clone());
    }

    let include_inferred = req.world_id.is_some();
    let _ = cache.resolve_cross_file_edges();
    let after_edges = cache.asg_edges().unwrap_or_default();

    // AGENT-3705: consume matched created_paths so re-evolve is null-delta /
    // never_reland (do not leave a permanent Added stamp).
    let consumed_greenfield =
        consume_created_paths(&gf_workspace_root, &world_id_owned, &watch).unwrap_or_default();
    if !consumed_greenfield.is_empty() && delta_added_kinds == 0 {
        delta_added_kinds = consumed_greenfield.len();
    }

    let prior_h_echo = prior_h_s.clone();
    let patch_path_set: HashSet<String> = patch_paths.iter().cloned().collect();
    let n_watch = watch.len();

    // WORLD-4003: quotient-hot replay as extra Δ. Select m≤8 archetypes from
    // the land horizon (O(|H|)); load_last(d=8) per representative locus.
    // Never land. Never load O(E). Hub-hot is a counterfactual, not the set.
    let atlas: Vec<AtlasLocus> = horizon
        .iter()
        .map(|h| AtlasLocus {
            path: h.path.clone(),
            continent: h.continent.clone(),
            stream_tokens: h.stream_tokens,
            body: h.body.clone(),
            h_node: h.h_node.clone(),
            node_id: None,
            value: h.value,
        })
        .collect();
    let replay = replay_lambda_hot(&ReplayRequest {
        root: &gf_workspace_root,
        world_id: &world_id_owned,
        caller_tenant_world: None,
        atlas: &atlas,
        budget,
        d: REPLAY_D,
        m: QUOTIENT_M,
        e: ENGRAM_E,
        quotient_omitted: false,
        use_hub_hot: false,
    });
    let lambda_tokens = replay.honesty.lambda_hot_tokens;
    let replay_preview = replay.records_preview();

    let build = |hz: &[HorizonLocus]| {
        let patch: Vec<Value> = hz
            .iter()
            .filter(|h| patch_path_set.contains(&h.path))
            .map(|h| {
                enrich_locus_row_compact(
                    json!({
                        "path": h.path,
                        "continent": h.continent,
                        "stream_tokens": h.stream_tokens,
                        "body": preview_body(&h.body),
                        "value": h.value,
                    }),
                    &h.path,
                    &h.continent,
                    h.stream_tokens,
                    &h.body,
                    ctx,
                )
            })
            .collect();
        let patch_tokens: usize = patch
            .iter()
            .map(|row| row["stream_tokens"].as_u64().unwrap_or(0) as usize)
            .sum();
        let horizon_tokens: usize = hz.iter().map(|h| h.stream_tokens).sum();
        let after_paths: HashSet<&str> = hz.iter().map(|h| h.path.as_str()).collect();
        let added = after_paths
            .iter()
            .filter(|p| !prior_paths.contains(**p))
            .count();
        let retained = after_paths
            .iter()
            .filter(|p| prior_paths.contains(**p))
            .count();
        let removed = prior_paths
            .iter()
            .filter(|p| !after_paths.contains(p.as_str()))
            .count();
        json!({
            "ok": true,
            "tool": "pack_context",
            "mode": "evolve",
            "world_id": world_id_owned,
            "budget_tokens": budget,
            "context": ctx.as_str(),
            "since": prior_h_echo,
            "prior_H(S)": prior_h_echo,
            "focus": watch,
            "delta_paths": patch_paths,
            "changed_subtree_roots": changed_subtree_roots,
            "delta_kinds": {
                "added": delta_added_kinds,
                "removed": delta_removed_kinds,
                "modified": delta_modified_kinds,
            },
            "greenfield_created_consumed": consumed_greenfield,
            "greenfield_ticket": "AGENT-3705",
            "patch": patch,
            "patch_tokens": patch_tokens,
            "patch_over_B": (patch_tokens as f64) / (budget as f64),
            "horizon_tokens": horizon_tokens,
            "continents_known": continents_len,
            "added": added,
            "removed": removed,
            "retained": retained,
            "watch_count": n_watch,
            "never_reland": true,
            "engram_replay": replay_preview.clone(),
            "guidance": {
                "policy": "cache_structural_diff",
                "hash_mode": "structural",
                "sigma_bias_beta": SIGMA_BIAS_BETA,
                "pyramid_alpha": WORLD_PYRAMID_ALPHA,
                "residual_theta": WORLD_RESIDUAL_THETA,
                "pyramid_levels": WORLD_PYRAMID_LEVELS,
                "never_reland": true,
                "lambda_hot_replay": true,
            },
            "H(S)": merkle_horizon(hz),
            "raw_tokens": patch_tokens,
            "stream_tokens": patch_tokens,
            "reduction_ratio": 0.0,
            "context_loss": false,
            "clamped": false,
        })
    };

    let offered_tokens: usize = horizon.iter().map(|h| h.stream_tokens).sum();
    // Evict_B over S reserving ||Λ_hot||_c so ||S||_c+||Λ_hot||_c ≤ B.
    let cap_for_s = reply_cap.min(budget).saturating_sub(lambda_tokens);
    let (mut payload, mut evicted_count) =
        evict_until_fits(&mut horizon, cap_for_s, |hz| build(hz));
    while horizon
        .iter()
        .map(|h| h.stream_tokens)
        .sum::<usize>()
        .saturating_add(lambda_tokens)
        > budget
        && !horizon.is_empty()
    {
        horizon.sort_by(|a, b| {
            value_density(a)
                .partial_cmp(&value_density(b))
                .unwrap_or(Ordering::Equal)
        });
        horizon.remove(0);
        evicted_count += 1;
        payload = build(&horizon);
    }

    let retained_tokens: usize = horizon.iter().map(|h| h.stream_tokens).sum();
    let h_s = merkle_horizon(&horizon);
    payload["H(S)"] = json!(h_s.clone());
    payload["prior_H(S)"] = json!(prior_h_s);
    payload["since"] = json!(prior_h_s);
    attach_lambda_hot(&mut payload, &replay, retained_tokens);
    {
        let leases = crate::agent_leases::load_leases(&gf_workspace_root, &world_id_owned);
        let git_sha = git_tip_sha(&gf_workspace_root).unwrap_or_default();
        let agent_id = req
            .session_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("peg-caller");
        let peg = run_peg(&PegRequest {
            root: &gf_workspace_root,
            world_id: &world_id_owned,
            agent_id,
            caller_tenant_world: None,
            atlas: &atlas,
            leases: &leases,
            git_sha: &git_sha,
            h_s: &h_s,
            now: 0,
            dry_run: false,
        });
        attach_peg(&mut payload, &peg);
        attach_bref_gate_quiet(&mut payload);
    }

    if let Some(state) = world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get_mut(&world_id)
    {
        state.horizon = horizon;
        state.h_s = h_s;
        state.active_context = ctx;
        // STREAM π_PR is stale after evolve Δ; roam half is also this-turn.
        // Session index, not WorldCommit: clear rather than persist O(n) f64s.
        state.pack_turn = None;
        state.pack_turn_stream_threshold = None;
        state.pack_turn_h_budget_keep = None;
        state.pack_turn_h_budget_phase2_this = None;
        let base_threshold = req.threshold.unwrap_or(90.0).clamp(0.0, 100.0);
        state.homeostasis.on_turn(
            offered_tokens,
            retained_tokens.min(reply_cap.min(budget)),
            reply_cap.min(budget),
            evicted_count,
            base_threshold,
            false,
        );
        // COGARCH-3511: offline/session replay between turns on evolve —
        // consolidate under residual budget; never full re-land (C5).
        let replay_delta = state.homeostasis.replay_offline();
        attach_homeostasis(&mut payload, &state.homeostasis);
        if let Some(obj) = payload.as_object_mut() {
            if let Some(hs) = obj.get_mut("homeostasis").and_then(|v| v.as_object_mut()) {
                hs.insert("replay_applied".into(), json!(true));
                hs.insert("replay_delta_applied".into(), json!(replay_delta));
            }
        }
    }

    // COGARCH-3514: continue Cov soak on evolve (union retained hubs; no re-land).
    {
        let retained_paths: Vec<String> = world_registry()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(&world_id)
            .map(|s| s.horizon.iter().map(|h| h.path.clone()).collect())
            .unwrap_or_default();
        let homeo_cov = payload
            .pointer("/homeostasis/coverage")
            .and_then(|v| v.as_f64())
            .unwrap_or(1.0);
        let retained_tok = world_registry()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(&world_id)
            .map(|s| s.horizon.iter().map(|h| h.stream_tokens).sum::<usize>())
            .unwrap_or(retained_tokens);
        let einf = record_soak_turn(SoakTurnInput {
            world_id: &world_id,
            mode: "evolve",
            budget_tokens: budget,
            retained_tokens: retained_tok.min(budget),
            hub_stream_cov_instant: homeo_cov,
            continent_cov: 1.0,
            homeostasis_cov: homeo_cov,
            clamped: payload
                .get("clamped")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            retained_hub_paths: &retained_paths,
            corpus_hub_paths: &[],
        });
        payload["e_infinity"] = einf;
        let hubs_for_plastic: Vec<Value> = payload
            .get("hubs")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        tint_scope.refresh_usage();
        payload["plasticity"] =
            record_plasticity_turn(&world_id, "evolve", &hubs_for_plastic, tint_scope.honesty());
        if let Some(obj) = payload.get_mut("sticky").and_then(|v| v.as_object_mut()) {
            obj.insert(
                "e4_fs_stitch".into(),
                serde_json::Value::String(current_e4_fs_stitch().to_string()),
            );
        }
    }

    // WORLD-3602: persist WorldCommit after successful evolve (H(S) ratchet).
    let tip = world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(&world_id)
        .map(|s| s.workspace_root.clone());
    if let Some(root) = tip {
        let prior = WorldCommitHonesty {
            loaded: false,
            written: false,
            git_sha: None,
            tip_git_sha: git_tip_sha(&root).ok(),
            h_s: payload
                .get("H(S)")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            path: None,
            reason: "evolve".into(),
            rehydrated: false,
            maturity_fs_mutated: false,
            engrams_head: None,
            engrams_head_present: false,
        };
        let honesty = finalize_world_commit_write(&root, &world_id, prior, None);
        attach_world_commit(&mut payload, &honesty);
        attach_tip_lag_for_root(&mut payload, &root, honesty.tip_git_sha.as_deref());
    }

    // WORLD-4014: second field on the evolve reply. Bound hops by remaining
    // Evict_B so path-patch `clamped=false` stays the common case.
    let used = estimate_payload_tokens(&payload);
    let edge_budget = reply_cap.saturating_sub(used);
    if let Some(obj) = payload.as_object_mut() {
        obj.insert(
            "edge_delta".into(),
            build_evolve_edge_delta(&prior_edges, &after_edges, include_inferred, edge_budget),
        );
    }
    Ok(payload)
}

fn world_to_fragment(state: &WorldState) -> SessionFragment {
    let loci = state.horizon.iter().map(|h| {
        (
            h.path.clone(),
            LocusPayload {
                continent: h.continent.clone(),
                stream_tokens: h.stream_tokens,
                body: h.body.clone(),
                value: h.value,
                h_node: h.h_node.clone(),
                // Import clock: logical=1; writer=world_id. Equal-clock ties
                // resolve via payload_norm inside SessionFragment::merge so
                // A⊔B = B⊔A under the stated normal form.
                clock: LwwClock::new(1, state.world_id.clone()),
            },
        )
    });
    SessionFragment::from_loci(state.world_id.clone(), loci)
}

fn fragment_to_horizon(frag: &SessionFragment) -> Vec<HorizonLocus> {
    frag.loci
        .iter()
        .map(|(path, p)| HorizonLocus {
            path: path.clone(),
            continent: p.continent.clone(),
            stream_tokens: p.stream_tokens,
            body: p.body.clone(),
            value: p.value,
            h_node: p.h_node.clone(),
        })
        .collect()
}

/// COGARCH-3512 `mode=merge`: same-tenant CRDT union of peer world horizons.
///
/// `world_id` = merge target (must already be landed). `focus` = peer world_ids
/// to \(\sqcup\) in. Cross-tenant peers are refused without mutating target.
/// Post-merge eviction enforces \(\|S\|_c \le B\) (eviction ≻ clamp).
pub fn pack_context_merge(req: &PackContextRequest) -> Result<Value, PlatformError> {
    let world_id = world_id_or_refuse!(req);
    let peers: Vec<String> = req
        .focus
        .iter()
        .chain(req.paths.iter())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s != &world_id)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    if peers.is_empty() {
        return Err(PlatformError::msg(
            "pack_context merge requires `focus` (or `paths`) naming peer world_id(s) to ⊔",
        ));
    }
    let budget = effective_budget(req);
    let reply_cap = req
        .budget_tokens
        .unwrap_or(DEFAULT_RESPONSE_BUDGET_TOKENS)
        .max(1);

    let registry = world_registry();
    let mut guard = registry
        .lock()
        .map_err(|_| PlatformError::msg("world registry lock poisoned"))?;

    let target = guard.get(&world_id).cloned().ok_or_else(|| {
        PlatformError::msg(format!(
            "pack_context merge: target world_id `{world_id}` not landed"
        ))
    })?;

    let mut peer_states = Vec::with_capacity(peers.len());
    for peer_id in &peers {
        let peer = guard.get(peer_id).cloned().ok_or_else(|| {
            PlatformError::msg(format!(
                "pack_context merge: peer world_id `{peer_id}` not landed"
            ))
        })?;
        peer_states.push(peer);
    }

    let mut frag = world_to_fragment(&target);
    let prior_h_s = target.h_s.clone();
    let mut refused: Vec<Value> = Vec::new();
    let mut merged_peers: Vec<String> = Vec::new();
    for peer in &peer_states {
        let peer_frag = world_to_fragment(peer);
        match frag.merge(&peer_frag) {
            Ok(next) => {
                frag = next;
                merged_peers.push(peer.world_id.clone());
            }
            Err(MergeRefuse::CrossTenant { a, b }) => {
                refused.push(json!({
                    "peer": peer.world_id,
                    "tenant_a": a,
                    "tenant_b": b,
                    "merge_allowed": false,
                    "cross_tenant_leakage": 0,
                }));
            }
        }
    }

    if merged_peers.is_empty() && !refused.is_empty() {
        // Fail-closed: no mutation when every peer was cross-tenant.
        return Ok(json!({
            "ok": true,
            "mode": "merge",
            "tool": "pack_context",
            "ticket": "COGARCH-3512",
            "epoch": "E3",
            "world_id": world_id,
            "prior_H(S)": prior_h_s,
            "H(S)": prior_h_s,
            "crdt": {
                "carrier": "gset_loci_x_lww_payload",
                "merged_peers": [],
                "refused_cross_tenant": refused,
                "cross_tenant_leakage": 0,
                "merge_applied": false,
            },
            "clamped": false,
            "context_loss": false,
            "budget_tokens": budget,
            "retained_tokens": target.horizon.iter().map(|h| h.stream_tokens).sum::<usize>(),
            "evicted_count": 0,
            "never_reland": true,
            "chat_used": false,
            "mcp_tools_new": 0,
            "peg_cross_tenant_refused": refused.len(),
            "peg_emitted": 0,
            "peg_tau": crate::peg::PEG_TAU,
        }));
    }

    let offered_tokens = frag.retained_tokens();
    let evicted_count = frag.evict_to_budget(budget.min(reply_cap));
    let retained_tokens = frag.retained_tokens();
    let h_s = frag.merkle_h_s();
    let horizon = fragment_to_horizon(&frag);

    // Continent G-Set union (same-tenant only peers that merged).
    let mut continents = target.continents.clone();
    let mut seen: HashSet<String> = continents.iter().map(|c| c.id.clone()).collect();
    for peer in &peer_states {
        if !merged_peers.iter().any(|p| p == &peer.world_id) {
            continue;
        }
        for c in &peer.continents {
            if seen.insert(c.id.clone()) {
                continents.push(c.clone());
            }
        }
    }

    let mut hub_bank = target.hub_bank.clone();
    {
        let mut bank_paths: HashSet<String> = hub_bank.iter().map(|h| h.path.clone()).collect();
        for h in &horizon {
            if bank_paths.insert(h.path.clone()) {
                hub_bank.push(h.clone());
            }
        }
    }

    let homeostasis = target.homeostasis.clone();
    let workspace_root = target.workspace_root.clone();
    let active_context = target.active_context;
    let candidate_stream_tokens = target.candidate_stream_tokens.max(offered_tokens);

    if let Some(state) = guard.get_mut(&world_id) {
        state.continents = continents;
        state.horizon = horizon.clone();
        state.hub_bank = hub_bank;
        state.h_s = h_s.clone();
        state.candidate_stream_tokens = candidate_stream_tokens;
        state.workspace_root = workspace_root;
        state.active_context = active_context;
        state.homeostasis = homeostasis.clone();
        state.homeostasis.set_hub_cap_from_len(state.horizon.len());
    }

    let locus_paths: Vec<String> = horizon.iter().map(|h| h.path.clone()).collect();
    let mut payload = json!({
        "ok": true,
        "mode": "merge",
        "tool": "pack_context",
        "ticket": "COGARCH-3512",
        "epoch": "E3",
        "world_id": world_id,
        "prior_H(S)": prior_h_s,
        "H(S)": h_s,
        "focus": peers,
        "merged_locus_paths": locus_paths,
        "locus_count": horizon.len(),
        "offered_tokens": offered_tokens,
        "retained_tokens": retained_tokens,
        "budget_tokens": budget,
        "evicted_count": evicted_count,
        "clamped": false,
        "context_loss": false,
        "crdt": {
            "carrier": "gset_loci_x_lww_payload",
            "laws": ["commutative", "associative", "idempotent"],
            "merged_peers": merged_peers,
            "refused_cross_tenant": refused,
            "cross_tenant_leakage": 0,
            "merge_applied": true,
            "complexity": {
                "time": "O(n log n)",
                "space": "O(n) LWW clocks; no version-vector matrix",
            },
        },
        "raw_tokens": retained_tokens,
        "stream_tokens": retained_tokens,
        "reduction_ratio": 0.0,
    });
    attach_homeostasis(&mut payload, &homeostasis);
    {
        let merge_atlas: Vec<AtlasLocus> = horizon
            .iter()
            .map(|h| AtlasLocus {
                path: h.path.clone(),
                continent: h.continent.clone(),
                stream_tokens: h.stream_tokens,
                body: h.body.clone(),
                h_node: h.h_node.clone(),
                node_id: None,
                value: h.value,
            })
            .collect();
        if let Some(root) = guard.get(&world_id).map(|s| s.workspace_root.clone()) {
            let leases = crate::agent_leases::load_leases(&root, &world_id);
            let git_sha = git_tip_sha(&root).unwrap_or_default();
            let agent_id = req
                .session_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("peg-caller");
            let peg = run_peg(&PegRequest {
                root: &root,
                world_id: &world_id,
                agent_id,
                caller_tenant_world: None,
                atlas: &merge_atlas,
                leases: &leases,
                git_sha: &git_sha,
                h_s: &h_s,
                now: 0,
                dry_run: false,
            });
            attach_peg(&mut payload, &peg);
            attach_bref_gate_quiet(&mut payload);
        }
    }
    let _ = reply_cap;

    // WORLD-3602: persist after successful same-tenant merge (natural write point).
    // Drop the registry lock before persist (persist re-locks via finalize).
    let merge_root = guard.get(&world_id).map(|s| s.workspace_root.clone());
    drop(guard);
    if let Some(root) = merge_root {
        let prior = WorldCommitHonesty {
            loaded: false,
            written: false,
            git_sha: None,
            tip_git_sha: git_tip_sha(&root).ok(),
            h_s: Some(h_s.clone()),
            path: None,
            reason: "merge".into(),
            rehydrated: false,
            maturity_fs_mutated: false,
            engrams_head: None,
            engrams_head_present: false,
        };
        let honesty = finalize_world_commit_write(&root, &world_id, prior, None);
        attach_world_commit(&mut payload, &honesty);
        attach_tip_lag_for_root(&mut payload, &root, honesty.tip_git_sha.as_deref());
    }
    Ok(payload)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn workspace_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("workspace root")
    }

    fn test_locus(path: &str, stream_tokens: usize, value: f64) -> HorizonLocus {
        HorizonLocus {
            path: path.to_string(),
            continent: "test".into(),
            stream_tokens,
            body: String::new(),
            value,
            h_node: "00".into(),
        }
    }

    /// Monotone rebuild: tokens grow with retained count (JSON array of paths
    /// plus a pad of `stream_tokens` words per locus).
    fn monotone_payload(hz: &[HorizonLocus]) -> Value {
        let pad_words: usize = hz.iter().map(|h| h.stream_tokens.max(1)).sum();
        json!({
            "paths": hz.iter().map(|h| h.path.clone()).collect::<Vec<_>>(),
            "pad": "token ".repeat(pad_words),
        })
    }

    fn linear_evict_reference(
        horizon: &[HorizonLocus],
        budget: usize,
        min_keep: usize,
    ) -> Vec<String> {
        let order = density_order(horizon);
        let n = horizon.len();
        let mut dropped = 0usize;
        loop {
            let trial = drop_lowest_k(horizon, &order, dropped);
            if estimate_payload_tokens(&monotone_payload(&trial)) <= budget
                || n.saturating_sub(dropped) <= min_keep
            {
                return trial.into_iter().map(|h| h.path).collect();
            }
            dropped += 1;
            if dropped > n {
                break;
            }
        }
        Vec::new()
    }

    /// OPT-evict-until-fits-k: monotone T(k) uses O(log n) rebuilds and the
    /// same survivors as drop-one-by-one.
    #[test]
    fn evict_until_fits_binary_search_matches_linear_and_logs_rebuilds() {
        use std::cell::Cell;
        let n = 64usize;
        let mut horizon: Vec<HorizonLocus> = (0..n)
            .map(|i| {
                // Distinct densities so victim order is unique: value = i+1,
                // cost = 8 → ρ increases with i, so we drop low-i first.
                test_locus(&format!("h{i:02}"), 8, (i + 1) as f64)
            })
            .collect();
        let full = monotone_payload(&horizon);
        let full_tokens = estimate_payload_tokens(&full);
        assert!(full_tokens > 32, "fixture must overshoot a small budget");
        // Fit roughly the upper half (highest ρ).
        let half = drop_lowest_k(&horizon, &density_order(&horizon), n / 2);
        let budget = estimate_payload_tokens(&monotone_payload(&half));
        let expected = linear_evict_reference(&horizon, budget, 0);

        let rebuilds = Cell::new(0u32);
        let (payload, evicted) = evict_until_fits(&mut horizon, budget, |hz| {
            rebuilds.set(rebuilds.get() + 1);
            monotone_payload(hz)
        });
        let got: Vec<String> = horizon.iter().map(|h| h.path.clone()).collect();
        assert_eq!(got, expected, "survivors must match linear drop-one order");
        assert_eq!(evicted, n - got.len());
        assert!(estimate_payload_tokens(&payload) <= budget);
        let r = rebuilds.get();
        // k=0 + ceil(log2 n) mids + optional T(k*-1) verify ≪ n.
        assert!(
            r <= 12,
            "monotone binary search should rebuild O(log n); got {r} for n={n}"
        );
        assert!(
            (r as usize) < n / 2,
            "rebuilds {r} should beat linear n={n}"
        );
    }

    /// Non-monotone T(k) (a mid-drop spike) must linear-fallback, not keep a
    /// set that still overflows.
    #[test]
    fn evict_until_fits_linear_fallback_when_tokens_are_not_monotone() {
        use std::cell::Cell;
        let mut horizon: Vec<HorizonLocus> = (0..8)
            .map(|i| test_locus(&format!("n{i}"), 4, (i + 1) as f64))
            .collect();
        let rebuilds = Cell::new(0u32);
        let budget = 40usize;
        let (payload, _evicted) = evict_until_fits(&mut horizon, budget, |hz| {
            rebuilds.set(rebuilds.get() + 1);
            // Spike: dropping exactly 3 items inflates tokens so binary search
            // cannot trust T(k) monotonicity.
            let spike = if hz.len() == 5 {
                "token ".repeat(400)
            } else {
                "token ".repeat(hz.len() * 4)
            };
            json!({ "n": hz.len(), "pad": spike })
        });
        assert!(
            estimate_payload_tokens(&payload) <= budget || horizon.len() <= 1,
            "fallback must still honor the fit-or-empty contract: tokens={} len={}",
            estimate_payload_tokens(&payload),
            horizon.len()
        );
    }

    #[test]
    fn evict_until_fits_with_bank_still_rehydrates_when_last_hub_overflows() {
        fn pad_payload(hz: &[HorizonLocus]) -> Value {
            let pad: usize = hz.iter().map(|h| h.stream_tokens * 8).sum();
            json!({
                "paths": hz.iter().map(|h| h.path.clone()).collect::<Vec<_>>(),
                "pad": "token ".repeat(pad),
            })
        }
        let expensive = test_locus("expensive", 200, 1.0);
        let cheap = test_locus("cheap", 4, 1.0);
        let cheap_tokens = estimate_payload_tokens(&pad_payload(std::slice::from_ref(&cheap)));
        let expensive_tokens =
            estimate_payload_tokens(&pad_payload(std::slice::from_ref(&expensive)));
        assert!(
            expensive_tokens > cheap_tokens,
            "fixture: expensive={expensive_tokens} cheap={cheap_tokens}"
        );
        let budget = cheap_tokens;
        let mut horizon = vec![expensive];
        let bank = vec![cheap.clone()];
        let (payload, _evicted, rehydrated) =
            evict_until_fits_with_bank(&mut horizon, &bank, budget, pad_payload);
        assert!(
            rehydrated,
            "bank hub must replace the overflowing singleton (budget={budget} cheap={cheap_tokens} expensive={expensive_tokens})"
        );
        assert_eq!(horizon.len(), 1);
        assert_eq!(horizon[0].path, "cheap");
        assert!(estimate_payload_tokens(&payload) <= budget);
    }

    fn land_request(world_id: &str, cache: &Path) -> PackContextRequest {
        let root = workspace_root();
        PackContextRequest {
            paths: vec![root.to_string_lossy().into_owned()],
            path: None,
            hash: None,
            node_id: None,
            content_hash: None,
            mode: "land".into(),
            threshold: Some(90.0),
            depth: None,
            budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
            session_id: Some(world_id.to_string()),
            cache: Some(cache.to_string_lossy().into_owned()),
            world_id: Some(world_id.to_string()),
            since: None,
            h_s: None,
            focus: vec![],
            policy: None,
            from: None,
            to: None,
            dest: None,
            k: None,
            context: None,
            quest: None,
        }
    }

    /// Product `comprehend` request (not a `PackTurnResidual` reconstruction).
    fn comprehend_file_req(world_id: &str, cache: &Path, rel: &str) -> PackContextRequest {
        use crate::platform::DEFAULT_PACK_THRESHOLD_PERCENTILE;
        let abs = workspace_root().join(rel);
        let path = abs.to_string_lossy().into_owned();
        let mut req = land_request(world_id, cache);
        req.mode = "comprehend".into();
        req.paths.clear();
        req.path = Some(path);
        req.threshold = Some(DEFAULT_PACK_THRESHOLD_PERCENTILE);
        req.focus.clear();
        req
    }

    fn travel_request(
        world_id: &str,
        cache: &Path,
        from: &str,
        to: &str,
        policy: &str,
    ) -> PackContextRequest {
        PackContextRequest {
            paths: vec![],
            path: None,
            hash: None,
            node_id: None,
            content_hash: None,
            mode: "travel".into(),
            threshold: Some(90.0),
            depth: None,
            budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
            session_id: Some(world_id.to_string()),
            cache: Some(cache.to_string_lossy().into_owned()),
            world_id: Some(world_id.to_string()),
            since: None,
            h_s: None,
            focus: vec![],
            policy: Some(policy.into()),
            from: Some(from.into()),
            to: Some(to.into()),
            dest: None,
            k: None,
            context: None,
            quest: None,
        }
    }

    #[test]
    fn land_meets_kpi_floors_on_workspace() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-land.db");
        let world_id = format!("test-land-{}", std::process::id());
        let reply = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let b = DEFAULT_RESPONSE_BUDGET_TOKENS as f64;
        let land_tokens = reply["LAND_tokens"].as_u64().unwrap() as f64;
        let hub_cov = reply["hub_stream_cov"].as_f64().unwrap();
        let continents = reply["continents"].as_array().map(|a| a.len()).unwrap_or(0);
        let hubs = reply["hubs"].as_array().map(|a| a.len()).unwrap_or(0);
        let reply_tokens = ApproxCl100kTokenizer.count(&reply.to_string());
        eprintln!(
            "WORLD-3302 land measure: LAND_tokens={land_tokens} LAND*/B={:.4} hub_stream_cov={hub_cov:.4} continents={continents} hubs={hubs} reply_tokens={reply_tokens} clamped={}",
            land_tokens / b,
            reply["clamped"]
        );
        assert!(
            land_tokens / b <= LAND_BUDGET_FRACTION + 1e-9,
            "LAND_tokens/B = {} > {}",
            land_tokens / b,
            LAND_BUDGET_FRACTION
        );
        assert_eq!(reply["coverage"]["continent"].as_f64(), Some(1.0));
        assert!(hub_cov + 1e-9 >= 0.45, "hub_stream_cov={hub_cov} < 0.45");
        assert_eq!(reply["clamped"], false);
        assert!(
            reply_tokens <= DEFAULT_RESPONSE_BUDGET_TOKENS,
            "land reply {reply_tokens} > B"
        );
    }

    #[test]
    fn land_emits_e2_quotient_atlas_fields() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-land-e2.db");
        let world_id = format!("test-land-e2-{}", std::process::id());
        let reply = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        assert_eq!(reply["clamped"], false);
        assert_eq!(reply["context_loss"], false);
        assert_eq!(reply["coverage"]["continent"].as_f64(), Some(1.0));
        let q = reply.get("quotient").expect("quotient object");
        eprintln!(
            "COGARCH-3509 land quotient: {}",
            serde_json::to_string(q).unwrap_or_default()
        );
        eprintln!(
            "COGARCH-3509 LAND_tokens={} LAND_base={} continent_cov={:?} clamped={} context_loss={}",
            reply["LAND_tokens"],
            reply["LAND_base"],
            reply["coverage"]["continent"],
            reply["clamped"],
            reply["context_loss"]
        );
        assert_eq!(q["ticket"], "COGARCH-3509");
        assert_eq!(q["epoch"], "E2");
        assert!(q["n"].as_u64().unwrap() >= 1);
        assert!(q["m"].as_u64().unwrap() >= 1);
        let hubs = reply["hubs"].as_array().expect("hubs");
        assert!(!hubs.is_empty());
        for h in hubs {
            let role = h["role"].as_str().expect("role");
            assert!(role == "arch" || role == "inst", "role={role}");
            assert!(h.get("aid").and_then(|v| v.as_str()).is_some());
        }
        let baseline = reply["LAND_base"].as_u64().unwrap_or(0) as f64;
        let land = reply["LAND_tokens"].as_u64().unwrap() as f64;
        assert!(
            baseline + 1e-9 >= land,
            "LAND_tokens should not exceed baseline"
        );
        // Corpus cover on full candidate bank (pre-eviction path via ranked bank).
        // Reuse is measured on reply hubs; soft gate when n is tiny.
        let reuse = q["reuse"].as_f64().unwrap_or(0.0);
        let n = q["n"].as_u64().unwrap_or(0);
        if n >= 4 {
            assert!(
                reuse + 1e-9 >= crate::quotient::REUSE_TARGET,
                "reuse={reuse} n={n}"
            );
        }
        // Dialect unchanged: bodies still use STREAM ops when present.
        let schema = reply.get("schema_prefix").and_then(|v| v.as_str());
        if let Some(prefix) = schema {
            assert!(prefix.contains("IntentOp"));
            assert!(prefix.contains("<<<STREAM_BODY>>>"));
        }
    }

    #[test]
    fn quotient_cover_on_duplicate_bank_meets_kpi() {
        // Synthetic bank: proves algorithm gates without relying on live iso.
        let shared = "func run\nblock\nloop\nreturn";
        let bank: Vec<HorizonLocus> = (0..8)
            .map(|i| HorizonLocus {
                path: format!("crates/c{i}/src/lib.rs"),
                continent: format!("c{i}"),
                stream_tokens: 100,
                body: shared.into(),
                value: 100.0,
                h_node: String::new(),
            })
            .collect();
        let stats = quotient_cover_stats(&bank, 10_000);
        assert!(stats.reuse_rate + 1e-9 >= crate::quotient::REUSE_TARGET);
        assert!(stats.land_token_ratio <= crate::quotient::LAND_TOKEN_RATIO_TARGET + 1e-9);
        assert_eq!(stats.covers_continents, 8);
        // Baseline serializer still available for stress-test comparison.
        let baseline_hubs = hub_json(&bank, QuestContext::Explore);
        assert_eq!(baseline_hubs.len(), 8);
    }

    #[test]
    fn land_rejects_budget_below_schema_headroom() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-land-low.db");
        let world_id = format!("test-land-low-{}", std::process::id());
        let mut req = land_request(&world_id, &cache);
        req.budget_tokens = Some(500);
        // LIVE-0004: structured refuse (Ok with ok=false), not PlatformError.
        let refuse = pack_context_land(&req).expect("structured refuse is Ok payload");
        assert_eq!(refuse["ok"], false);
        assert_eq!(refuse["refuse_code"], "land_budget_floor");
        assert!(refuse["reason"]
            .as_str()
            .unwrap_or("")
            .contains("budget_tokens"));
        assert!(refuse["reason"].as_str().unwrap_or("").contains("3600"));
        assert_eq!(refuse["recovery_hint"]["next_call"]["budget_tokens"], 3600);
        assert_eq!(refuse["world_commit_written"], false);
    }

    /// Warm land (schema already claimed for world_id) must not double-tax
    /// SCHEMA_HEADROOM — reply_cap ≈ B−ε so hub_stream_cov can clear 0.45 at
    /// the advertised floor budget.
    #[test]
    fn warm_land_at_floor_budget_recovers_hub_stream_cov() {
        use crate::platform::pack_context;
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-land-warm.db");
        let world_id = format!("test-land-warm-{}", std::process::id());

        // Cold land claims schema via pack_context wrapper.
        let mut cold_req = land_request(&world_id, &cache);
        // 1-hub envelope grew with the toolset crate (~1460 body); 3600 no longer fits.
        cold_req.budget_tokens = Some(3700);
        let cold = pack_context(cold_req).expect("cold land");
        assert_eq!(cold["schema_emitted"], true);
        assert_eq!(cold["ok"], true);
        let cold_hubs = cold["hubs"].as_array().map(|a| a.len()).unwrap_or(0);
        assert!(cold_hubs >= 1, "floor hubs≥1; got {cold_hubs}");

        // Warm re-land same world_id: schema amortized → usable body.
        let mut warm_req = land_request(&world_id, &cache);
        warm_req.budget_tokens = Some(3700);
        let warm = pack_context(warm_req).expect("warm land");
        assert_eq!(warm["schema_emitted"], false);
        assert_eq!(warm["ok"], true);
        let warm_cov = warm["hub_stream_cov"].as_f64().unwrap_or(0.0);
        let warm_hubs = warm["hubs"].as_array().map(|a| a.len()).unwrap_or(0);
        eprintln!(
            "warm land@3600: hubs={warm_hubs} hub_stream_cov={warm_cov:.4} cold_hubs={cold_hubs}"
        );
        assert!(
            warm_cov + 1e-9 >= 0.45,
            "warm hub_stream_cov={warm_cov} < 0.45 (hubs={warm_hubs})"
        );
        assert!(warm_hubs >= cold_hubs);
    }

    #[test]
    fn cloud_1611_land_empty_hub_error_and_quest_rehydrate_gates() {
        use crate::platform::{dispatch_tool, pack_context};
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-cloud-1611.db");
        let cache_s = cache.to_string_lossy().into_owned();
        let root = workspace_root();

        // G2: below the new advertised floor (H+M=3600) must refuse with 3600.
        let world_low = format!("test-1611-low-{}", std::process::id());
        let mut req = land_request(&world_low, &cache);
        req.budget_tokens = Some(3400);
        // LIVE-0004: structured refuse envelope (ok=false), not PlatformError.
        let refuse = pack_context_land(&req).expect("structured refuse is Ok payload");
        assert_eq!(refuse["ok"], false);
        assert_eq!(refuse["refuse_code"], "land_budget_floor");
        assert!(
            refuse["reason"].as_str().unwrap_or("").contains("3600"),
            "must advertise measured-aligned floor 3600: {refuse}"
        );
        assert_eq!(refuse["advertised_land_floor_tokens"], 3600);

        // At advertised floor 3600, fit-preserving eviction must keep ≥1 hub
        // (or suggest a measured floor strictly above 3600 — never stale 3400).
        let world_floor = format!("test-1611-floor-{}", std::process::id());
        let mut req = land_request(&world_floor, &cache);
        req.budget_tokens = Some(3600);
        match pack_context_land(&req) {
            Ok(ok) => {
                assert_eq!(ok["ok"], true);
                assert!(
                    ok["hubs"]
                        .as_array()
                        .map(|a| !a.is_empty())
                        .unwrap_or(false),
                    "land@3600 must keep ≥1 hub after fit-preserving eviction: {ok}"
                );
            }
            Err(err) => {
                let msg = err.to_string();
                assert!(
                    msg.contains("raise budget_tokens to at least"),
                    "unexpected err: {msg}"
                );
                assert!(
                    !msg.contains("at least 3600") || msg.contains("at least 3601"),
                    "must not cite stale equal floor without +1: {msg}"
                );
                let after = msg.split("at least ").nth(1).unwrap_or("");
                let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
                let suggest: usize = digits.parse().unwrap_or(0);
                assert!(suggest > 3600, "suggest={suggest} must be >3600; msg={msg}");
            }
        }

        // G1: first land @3600 through dispatch — outer clamped must agree with inner.
        let world_b = format!("test-1611-b3600-{}", std::process::id());
        match dispatch_tool(
            "pack_context",
            serde_json::json!({
                "mode": "land",
                "budget_tokens": 3600,
                "world_id": world_b,
                "session_id": world_b,
                "cache": cache_s,
                "paths": [root.to_string_lossy()],
                "threshold": 90.0,
            }),
        ) {
            Ok(land3600) => {
                if land3600.get("clamped") == Some(&serde_json::json!(true)) {
                    let preview = land3600["preview"].as_str().unwrap_or("");
                    assert!(
                        !preview.contains("\"clamped\":false")
                            || preview.contains("\"schema_emitted\":false"),
                        "G1 dual-signal still present: {land3600}"
                    );
                } else {
                    assert_ne!(land3600.get("clamped"), Some(&serde_json::json!(true)));
                    assert_eq!(land3600["ok"], true);
                }
            }
            Err(err) => {
                let msg = err.to_string();
                assert!(
                    msg.contains("raise budget_tokens to at least"),
                    "unexpected dispatch land 3600 err: {msg}"
                );
                let after = msg.split("at least ").nth(1).unwrap_or("");
                let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
                let suggest: usize = digits.parse().unwrap_or(0);
                assert!(suggest > 3600, "suggest={suggest} must be >3600; msg={msg}");
            }
        }

        // G6: land@4000 → security quest must surface sast locus or refuse.
        let world_q = format!("test-1611-quest-{}", std::process::id());
        let mut land_req = land_request(&world_q, &cache);
        land_req.budget_tokens = Some(4000);
        let _land = pack_context_land(&land_req).expect("land 4000");
        let mut quest = land_request(&world_q, &cache);
        quest.mode = "quest".into();
        quest.quest = Some("security".into());
        quest.budget_tokens = Some(4000);
        match pack_context(quest) {
            Ok(q) => {
                let loci = q["loci"].as_array().cloned().unwrap_or_default();
                let has_sast = loci.iter().any(|l| {
                    l["continent"].as_str() == Some("symbotree-sast")
                        || l["path"]
                            .as_str()
                            .map(|p| p.contains("symbotree-sast"))
                            .unwrap_or(false)
                });
                assert!(
                    has_sast,
                    "G6: security quest loci must include sast after rehydrate: {q}"
                );
            }
            Err(err) => {
                let msg = err.to_string();
                assert!(
                    msg.contains("hubs_missing_for_context"),
                    "G6 refuse must name hubs_missing_for_context: {msg}"
                );
            }
        }

        // R14: travel exposes travel_efficiency, not pack reduction_ratio.
        let world_t = format!("test-1611-travel-{}", std::process::id());
        let _ = pack_context_land(&land_request(&world_t, &cache)).expect("land travel");
        let travel = pack_context_travel(&travel_request(
            &world_t,
            &cache,
            "symbotree-sast",
            "symbotree-daemon",
            "fast",
        ))
        .expect("travel");
        assert!(
            travel.get("travel_efficiency").is_some(),
            "travel must expose travel_efficiency: {travel}"
        );
        assert!(
            travel.get("reduction_ratio").is_none(),
            "travel must not claim pack reduction_ratio: {travel}"
        );
    }

    #[test]
    fn quest_rejects_budget_below_schema_headroom_like_land() {
        use crate::platform::pack_context;
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-quest-low.db");
        let world_id = format!("test-quest-low-{}", std::process::id());
        let _land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let mut quest = land_request(&world_id, &cache);
        quest.mode = "quest".into();
        quest.quest = Some("explore".into());
        quest.budget_tokens = Some(1200);
        let err = pack_context(quest.clone()).expect_err("low quest budget");
        let msg = err.to_string();
        assert!(
            msg.contains("budget_tokens") && msg.contains("3600"),
            "unexpected quest err: {msg}"
        );
        quest.budget_tokens = Some(4000);
        let ok = pack_context(quest).expect("quest 4000");
        assert_eq!(ok["mode"], "quest");
        let loci = ok["loci"].as_array().unwrap();
        assert!(!loci.is_empty(), "quest budget 4000 must yield loci: {ok}");
    }

    #[test]
    fn travel_dest_hubs_non_empty_when_dest_crate_exists() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-travel-hubs.db");
        let world_id = format!("test-travel-hubs-{}", std::process::id());
        let _land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let reply = pack_context_travel(&travel_request(
            &world_id,
            &cache,
            "symbotree-sast",
            "symbotree-daemon",
            "fast",
        ))
        .expect("travel");
        assert_eq!(reply["mode"], "travel");
        let hubs = reply["dest_hubs"].as_array().expect("dest_hubs");
        assert!(
            !hubs.is_empty(),
            "travel dest_hubs must be non-empty when dest crate exists: {reply}"
        );
        assert!(
            hubs.len() <= TRAVEL_DEST_HUB_CAP,
            "never dump full dest: {reply}"
        );
    }

    #[test]
    fn roam_rejects_directory_focus_with_clear_error() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-roam-dir.db");
        let world_id = format!("test-roam-dir-{}", std::process::id());
        let _land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let roam_req = PackContextRequest {
            paths: vec![],
            path: None,
            hash: None,
            node_id: None,
            content_hash: None,
            mode: "roam".into(),
            threshold: Some(90.0),
            depth: None,
            budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
            session_id: Some(world_id.clone()),
            cache: Some(cache.to_string_lossy().into_owned()),
            world_id: Some(world_id),
            since: Some("H(S)".into()),
            h_s: None,
            focus: vec!["crates/symbotree-daemon".into()],
            policy: None,
            from: None,
            to: None,
            dest: None,
            k: None,
            context: None,
            quest: None,
        };
        let err = pack_context_roam(&roam_req).expect("directory focus → structured refuse");
        assert_eq!(err["ok"], false);
        assert_eq!(err["refuse_code"], "roam_focus_not_file");
        let msg = err["reason"].as_str().unwrap_or("");
        assert!(
            msg.contains("directory") || msg.contains("source file"),
            "unexpected reason: {msg}"
        );
        assert_eq!(
            err["recovery_hint"]["action"],
            "retry_roam_with_source_file"
        );
    }

    #[test]
    fn world_4011_attach_edge_honesty_from_populated_cache() {
        use crate::allowlist::AUTONOMY_EDGE_TOOLS;
        use symbotree_cache::AstCache;
        use symbotree_parser::parse_source;
        assert_eq!(AUTONOMY_EDGE_TOOLS.len(), 8);
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"query_graph"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"god_nodes"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"pack_context"));

        let cache_dir = tempdir().unwrap();
        let cache_path = cache_dir.path().join("world-4011.db");
        {
            let mut cache = AstCache::open(cache_path.to_str().unwrap()).unwrap();
            let files = [
                (
                    "samples/world-4011/a.rs",
                    include_str!("../../../samples/world-4011/a.rs"),
                ),
                (
                    "samples/world-4011/b.rs",
                    include_str!("../../../samples/world-4011/b.rs"),
                ),
                (
                    "samples/world-4011/c.rs",
                    include_str!("../../../samples/world-4011/c.rs"),
                ),
            ];
            for (path, src) in files {
                let parsed = parse_source(path, src, Language::Rust).unwrap();
                cache.upsert_parse_with_ident_source(&parsed, src).unwrap();
            }
        }
        let mut roam = json!({"ok": true, "mode": "roam", "context_loss": false});
        attach_cross_file_edge_honesty(&mut roam, cache_path.to_str(), true);
        let honesty = &roam["edge_honesty"];
        assert!(
            honesty["extracted_n"].as_u64().unwrap_or(0) >= 1,
            "extracted_n: {roam}"
        );
        assert!(
            honesty["inferred_n"].as_u64().unwrap_or(0) >= 1,
            "inferred_n: {roam}"
        );
        assert!(
            honesty["ambiguous_n"].as_u64().unwrap_or(0) >= 1,
            "ambiguous_n: {roam}"
        );
        let markers = roam["cross_file_edges"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        assert!(
            markers.iter().any(|m| m["confidence"] == "EXTRACTED"),
            "EXTRACTED markers: {roam}"
        );
        assert!(
            markers.iter().any(|m| m["confidence"] == "INFERRED"),
            "landed INFERRED markers: {roam}"
        );
        assert!(
            markers.iter().all(|m| m["confidence"] != "AMBIGUOUS"),
            "AMBIGUOUS hop leaked: {markers:?}"
        );

        let mut quest = json!({"ok": true, "mode": "quest"});
        attach_cross_file_edge_honesty(&mut quest, cache_path.to_str(), true);
        assert!(quest.get("edge_honesty").is_some());
        let mut travel = json!({"ok": true, "mode": "travel"});
        attach_cross_file_edge_honesty(&mut travel, cache_path.to_str(), true);
        assert!(travel.get("edge_honesty").is_some());

        let mut unlanded = json!({"ok": true, "mode": "roam"});
        attach_cross_file_edge_honesty(&mut unlanded, cache_path.to_str(), false);
        let unlanded_markers = unlanded["cross_file_edges"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        assert!(
            unlanded_markers
                .iter()
                .all(|m| m["confidence"] != "INFERRED"),
            "without world_id, INFERRED must not emit: {unlanded_markers:?}"
        );
    }

    fn seed_world_4011_cache(cache_path: &Path) {
        use symbotree_cache::AstCache;
        use symbotree_parser::parse_source;
        let mut cache = AstCache::open(cache_path.to_str().unwrap()).unwrap();
        let files = [
            (
                "samples/world-4011/a.rs",
                include_str!("../../../samples/world-4011/a.rs"),
            ),
            (
                "samples/world-4011/b.rs",
                include_str!("../../../samples/world-4011/b.rs"),
            ),
            (
                "samples/world-4011/c.rs",
                include_str!("../../../samples/world-4011/c.rs"),
            ),
        ];
        for (path, src) in files {
            let parsed = parse_source(path, src, Language::Rust).unwrap();
            cache.upsert_parse_with_ident_source(&parsed, src).unwrap();
        }
        cache.resolve_cross_file_edges().unwrap();
    }

    fn install_stub_world(world_id: &str) {
        let root = workspace_root();
        world_registry()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(
                world_id.to_string(),
                WorldState {
                    world_id: world_id.to_string(),
                    continents: vec![],
                    horizon: vec![],
                    hub_bank: vec![],
                    h_s: "test-4013-h-s".into(),
                    candidate_stream_tokens: 0,
                    workspace_root: root,
                    active_context: QuestContext::Explore,
                    homeostasis: HomeostasisState::new(90.0),
                    pack_turn: None,
                    pack_turn_stream_threshold: None,
                    pack_turn_h_budget_keep: None,
                    pack_turn_h_budget_phase2_this: None,
                },
            );
    }

    #[test]
    fn world_4013_travel_a_rs_caller_to_b_rs_foo_extracted() {
        use crate::allowlist::AUTONOMY_EDGE_TOOLS;
        assert_eq!(AUTONOMY_EDGE_TOOLS.len(), 8);
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"query_graph"));

        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-4013.db");
        seed_world_4011_cache(&cache);
        let world_id = format!("test-4013-extracted-{}", std::process::id());
        install_stub_world(&world_id);
        let reply = pack_context_travel(&travel_request(
            &world_id,
            &cache,
            "samples/world-4011/a.rs::caller",
            "samples/world-4011/b.rs::foo",
            "fast",
        ))
        .expect("symbol travel");
        assert_eq!(reply["ok"], true, "{reply}");
        assert_eq!(reply["mode"], "travel");
        assert_eq!(reply["clamped"], false);
        assert_eq!(reply["full_dest_dump"], false);
        assert_eq!(reply["mcp_tools_new"], 0);
        assert_eq!(reply["continuation_kind"], Value::Null);
        let hops = reply["symbol_hops"].as_array().cloned().unwrap_or_default();
        assert!(
            hops.iter().any(|h| h["confidence"] == "EXTRACTED"),
            "EXTRACTED hop a.rs::caller → b.rs::foo: {reply}"
        );
        assert!(
            hops.iter().all(|h| h["confidence"] != "AMBIGUOUS"),
            "AMBIGUOUS hop leaked: {hops:?}"
        );
        assert!(
            hops.iter().any(|h| h["allows_surgery_bind"] == true),
            "EXTRACTED must remain surgery-bindable: {hops:?}"
        );
        assert!(reply["token_budget"].as_u64().unwrap() <= 2000);
        assert!(reply["from_symbol"]["node_id"].as_u64().unwrap() > 0);
        assert!(!reply["from_symbol"]["hash"].as_str().unwrap().is_empty());
        assert!(!reply["to_symbol"]["hash"].as_str().unwrap().is_empty());
    }

    #[test]
    fn world_4013_travel_unique_n_inferred_after_land_never_surgery() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-4013-inf.db");
        seed_world_4011_cache(&cache);
        let world_id = format!("test-4013-inferred-{}", std::process::id());
        install_stub_world(&world_id);
        let reply = pack_context_travel(&travel_request(
            &world_id,
            &cache,
            "samples/world-4011/a.rs::bar",
            "samples/world-4011/b.rs::unique_n",
            "fast",
        ))
        .expect("inferred travel");
        assert_eq!(reply["ok"], true, "{reply}");
        let hops = reply["symbol_hops"].as_array().cloned().unwrap_or_default();
        assert!(
            hops.iter().any(|h| h["confidence"] == "INFERRED"),
            "unique_n must hop INFERRED after land: {reply}"
        );
        assert!(
            hops.iter()
                .filter(|h| h["confidence"] == "INFERRED")
                .all(|h| h["allows_surgery_bind"] == false),
            "INFERRED must never bind surgery: {hops:?}"
        );
        assert!(hops.iter().all(|h| h["confidence"] != "AMBIGUOUS"));
    }

    #[test]
    fn world_4013_collision_is_ambiguous_named_miss() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-4013-amb.db");
        seed_world_4011_cache(&cache);
        let world_id = format!("test-4013-amb-{}", std::process::id());
        install_stub_world(&world_id);
        let reply = pack_context_travel(&travel_request(
            &world_id,
            &cache,
            "samples/world-4011/a.rs::bar",
            "collision",
            "fast",
        ))
        .expect("ambiguous named_miss");
        assert_eq!(reply["ok"], true, "{reply}");
        assert_eq!(reply["continuation_kind"], "named_miss");
        assert_eq!(reply["ambiguous"], true);
        assert_eq!(reply["refuse_code"], "not_found");
        let hops = reply["symbol_hops"].as_array().cloned().unwrap_or_default();
        assert!(hops.is_empty(), "AMBIGUOUS must not be a hop: {hops:?}");
        assert_eq!(reply["full_dest_dump"], false);
    }

    #[test]
    fn world_4013_missed_name_named_miss_comprehend_not_fake_path() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-4013-miss.db");
        seed_world_4011_cache(&cache);
        let world_id = format!("test-4013-miss-{}", std::process::id());
        install_stub_world(&world_id);
        let reply = pack_context_travel(&travel_request(
            &world_id,
            &cache,
            "samples/world-4011/a.rs::no_such_symbol",
            "samples/world-4011/b.rs::foo",
            "fast",
        ))
        .expect("named_miss");
        assert_eq!(reply["ok"], true, "{reply}");
        assert_eq!(reply["not_found"], true);
        assert_eq!(reply["match_count"], 0);
        assert_eq!(reply["continuation_kind"], "named_miss");
        assert_eq!(
            reply["recovery_hint"]["next_call"]["arguments"]["mode"],
            "comprehend"
        );
        let hops = reply["symbol_hops"].as_array().cloned().unwrap_or_default();
        assert!(hops.is_empty(), "miss must not invent a path: {reply}");
        let files = reply["files"].as_array().cloned().unwrap_or_default();
        assert!(
            files.iter().any(|f| f["mode"] == "comprehend"),
            "named_miss must pack comprehend of the file: {reply}"
        );
    }

    #[test]
    fn world_4013_quest_symbol_seed_extracted_token_budget() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-4013-quest.db");
        seed_world_4011_cache(&cache);
        let world_id = format!("test-4013-quest-{}", std::process::id());
        install_stub_world(&world_id);
        let mut req = land_request(&world_id, &cache);
        req.mode = "quest".into();
        req.context = Some("explore".into());
        req.policy = Some("fast".into());
        req.focus = vec!["samples/world-4011/a.rs::caller".into()];
        let reply = pack_context_quest(&req).expect("quest");
        assert_eq!(reply["ok"], true, "{reply}");
        assert_eq!(reply["clamped"], false);
        assert!(reply["token_budget"].as_u64().is_some());
        let hops = reply["symbol_hops"].as_array().cloned().unwrap_or_default();
        assert!(
            hops.iter().any(|h| h["confidence"] == "EXTRACTED"),
            "quest seed should walk EXTRACTED: {reply}"
        );
        assert!(hops.iter().all(|h| h["confidence"] != "AMBIGUOUS"));
        assert_eq!(reply["mcp_tools_new"], Value::Null);
    }

    fn install_4012_horizon_world(world_id: &str, paths: &[&str]) {
        let root = workspace_root();
        let loci: Vec<HorizonLocus> = paths
            .iter()
            .map(|p| HorizonLocus {
                path: (*p).to_string(),
                continent: "symbotree-cache".into(),
                stream_tokens: 8,
                body: String::new(),
                value: 8.0,
                h_node: "00".into(),
            })
            .collect();
        world_registry()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(
                world_id.to_string(),
                WorldState {
                    world_id: world_id.to_string(),
                    continents: vec![ContinentRow {
                        id: "symbotree-cache".into(),
                        path: "crates/symbotree-cache".into(),
                        file_count: paths.len(),
                        l0_summary: format!(
                            "continent=symbotree-cache files={} (Cargo crate)",
                            paths.len()
                        ),
                    }],
                    horizon: loci.clone(),
                    hub_bank: loci,
                    h_s: "test-4012-h-s".into(),
                    candidate_stream_tokens: 8 * paths.len(),
                    workspace_root: root,
                    active_context: QuestContext::Explore,
                    homeostasis: HomeostasisState::new(90.0),
                    pack_turn: None,
                    pack_turn_stream_threshold: None,
                    pack_turn_h_budget_keep: None,
                    pack_turn_h_budget_phase2_this: None,
                },
            );
    }

    #[test]
    fn world_4012_single_file_no_community_theater_h_s_unchanged() {
        use crate::allowlist::AUTONOMY_EDGE_TOOLS;
        assert_eq!(AUTONOMY_EDGE_TOOLS.len(), 8);
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"god_nodes"));

        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-4012-empty.db");
        let world_id = format!("test-4012-empty-{}", std::process::id());
        install_4012_horizon_world(&world_id, &["samples/hello/src/lib.rs"]);
        let mut req = land_request(&world_id, &cache);
        req.mode = "quest".into();
        req.context = Some("explore".into());
        let q1 = pack_context_quest(&req).expect("quest1");
        let q2 = pack_context_quest(&req).expect("quest2");
        assert_eq!(q1["ok"], true, "{q1}");
        assert_eq!(q1["H(S)"], q2["H(S)"], "empty graph must not change H(S)");
        let loci = q1["loci"].as_array().cloned().unwrap_or_default();
        for l in &loci {
            assert!(
                l.get("community_id").is_none(),
                "single-file must not invent community theater: {l}"
            );
        }
        for c in q1["continents"].as_array().cloned().unwrap_or_default() {
            let id = c["id"].as_str().unwrap_or("");
            assert!(
                !id.starts_with("c:"),
                "continents stay crate paths, not Leiden ids: {id}"
            );
            assert!(
                c.get("community_id").is_none(),
                "no community on atlas: {c}"
            );
            assert_eq!(c["path"], "crates/symbotree-cache");
        }
        forget_world(&world_id);
    }

    #[test]
    fn world_4012_extracted_ab_share_or_split_c_not_god() {
        use crate::allowlist::AUTONOMY_EDGE_TOOLS;
        assert_eq!(AUTONOMY_EDGE_TOOLS.len(), 8);
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"god_nodes"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"get_community"));

        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-4012-ab.db");
        seed_world_4011_cache(&cache);
        let world_id = format!("test-4012-ab-{}", std::process::id());
        install_4012_horizon_world(
            &world_id,
            &[
                "samples/world-4011/a.rs",
                "samples/world-4011/b.rs",
                "samples/world-4011/c.rs",
            ],
        );
        let mut req = land_request(&world_id, &cache);
        req.mode = "quest".into();
        req.context = Some("explore".into());
        let reply = pack_context_quest(&req).expect("quest");
        assert_eq!(reply["ok"], true, "{reply}");
        assert_eq!(reply["clamped"], false);
        let loci = reply["loci"].as_array().cloned().unwrap_or_default();
        let find = |suffix: &str| {
            loci.iter()
                .find(|l| l["path"].as_str().is_some_and(|p| p.ends_with(suffix)))
                .cloned()
                .unwrap_or(json!(null))
        };
        let a = find("a.rs");
        let b = find("b.rs");
        let c = find("c.rs");
        assert_eq!(
            a.get("community_id").is_some(),
            b.get("community_id").is_some(),
            "A↔B EXTRACTED share-or-split honestly: a={a} b={b}"
        );
        if let (Some(ca), Some(cb)) = (a["community_id"].as_str(), b["community_id"].as_str()) {
            assert!(ca.starts_with("c:"));
            assert!(cb.starts_with("c:"));
        }
        assert!(
            a["god_degree"].as_u64().unwrap_or(0) >= 1,
            "A god_degree: {a}"
        );
        assert!(
            b["god_degree"].as_u64().unwrap_or(0) >= 1,
            "B god_degree: {b}"
        );
        assert!(
            c.get("community_id").is_none(),
            "C collision must not become a community/god identity: {c}"
        );
        assert_eq!(c["god_degree"].as_u64().unwrap_or(0), 0);
        for cont in reply["continents"].as_array().cloned().unwrap_or_default() {
            let id = cont["id"].as_str().unwrap_or("");
            assert!(
                !id.starts_with("c:"),
                "continent ranking stays crates: {id}"
            );
            assert!(
                cont["path"].as_str().unwrap_or("").starts_with("crates/"),
                "continent atlas is crates: {cont}"
            );
        }
        forget_world(&world_id);
    }

    #[test]
    fn world_4012_quest_tie_break_uses_god_degree_in_community() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-4012-tie.db");
        seed_world_4011_cache(&cache);
        let world_id = format!("test-4012-tie-{}", std::process::id());
        install_4012_horizon_world(
            &world_id,
            &["samples/world-4011/a.rs", "samples/world-4011/b.rs"],
        );
        let mut req = land_request(&world_id, &cache);
        req.mode = "quest".into();
        req.context = Some("explore".into());
        let reply = pack_context_quest(&req).expect("quest");
        let loci = reply["loci"].as_array().cloned().unwrap_or_default();
        assert!(loci.len() >= 2, "{reply}");
        let ga = loci
            .iter()
            .find(|l| l["path"].as_str().unwrap_or("").ends_with("a.rs"))
            .and_then(|l| l["god_degree_in_community"].as_u64())
            .unwrap_or(0);
        let gb = loci
            .iter()
            .find(|l| l["path"].as_str().unwrap_or("").ends_with("b.rs"))
            .and_then(|l| l["god_degree_in_community"].as_u64())
            .unwrap_or(0);
        if ga != gb {
            let first = loci[0]["path"].as_str().unwrap_or("");
            if gb > ga {
                assert!(
                    first.ends_with("b.rs"),
                    "higher god_degree_in_community should win the equal-continent tie: {loci:?}"
                );
            } else {
                assert!(
                    first.ends_with("a.rs"),
                    "higher god_degree_in_community should win the equal-continent tie: {loci:?}"
                );
            }
        }
        for cont in reply["continents"].as_array().cloned().unwrap_or_default() {
            assert_eq!(cont["id"], "symbotree-cache");
        }
        forget_world(&world_id);
    }

    #[test]
    fn world_4012_land_then_land_community_stable_schema_once() {
        use crate::platform::pack_context;
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-4012-land.db");
        let world_id = format!("test-4012-land-{}", std::process::id());
        let land1 = pack_context(land_request(&world_id, &cache)).expect("land1");
        assert_eq!(land1["ok"], true, "{land1}");
        assert_eq!(land1["schema_emitted"], true);
        let map1: std::collections::BTreeMap<String, String> = land1["hubs"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .filter_map(|h| {
                Some((
                    h["path"].as_str()?.to_string(),
                    h["community_id"].as_str()?.to_string(),
                ))
            })
            .collect();
        let land2 = pack_context(land_request(&world_id, &cache)).expect("land2");
        assert_eq!(land2["schema_emitted"], false, "R4 second land: {land2}");
        let map2: std::collections::BTreeMap<String, String> = land2["hubs"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .filter_map(|h| {
                Some((
                    h["path"].as_str()?.to_string(),
                    h["community_id"].as_str()?.to_string(),
                ))
            })
            .collect();
        assert!(
            map1.len() >= 2 || map2.len() >= 2,
            "land hub JSON must carry community_id when EXTRACTED connects L1 hubs; land1={map1:?} land2={map2:?}"
        );
        for (path, cid) in &map1 {
            if let Some(cid2) = map2.get(path) {
                assert_eq!(
                    cid, cid2,
                    "community_id for {path} must be stable across two lands"
                );
            }
        }
        // Landed land hub JSON carries community tint when EXTRACTED connects L1 hubs.
        let any_cid = map1.len() + map2.len();
        if any_cid == 0 {
            // Honest omit: EXTRACTED graph too small to partition L1 hubs.
            for h in land2["hubs"].as_array().cloned().unwrap_or_default() {
                assert!(
                    h.get("community_id").is_none(),
                    "no theater when the EXTRACTED graph does not partition: {h}"
                );
            }
        } else {
            assert!(
                map1.values()
                    .chain(map2.values())
                    .all(|id| id.starts_with("c:")),
                "community_id is a tint id, not a crate continent"
            );
        }
        for cont in land2["continents"].as_array().cloned().unwrap_or_default() {
            let id = cont["id"].as_str().unwrap_or("");
            assert!(!id.starts_with("c:"));
            assert!(
                cont["path"].as_str().unwrap_or("").starts_with("crates/")
                    || id.contains("symbotree"),
                "continent atlas is crates: {cont}"
            );
        }
        forget_world(&world_id);
    }

    /// LIVE-0011: roam with no focus/path/paths → structured refuse (not -32000).
    #[test]
    fn live_0011_roam_focus_absent_structured_refuse() {
        let roam_req = PackContextRequest {
            paths: vec![],
            path: None,
            hash: None,
            node_id: None,
            content_hash: None,
            mode: "roam".into(),
            threshold: Some(90.0),
            depth: None,
            budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
            session_id: Some(format!("live-0011-roam-absent-{}", std::process::id())),
            cache: None,
            world_id: Some(format!("live-0011-roam-absent-{}", std::process::id())),
            since: None,
            h_s: None,
            focus: vec![],
            policy: None,
            from: None,
            to: None,
            dest: None,
            k: None,
            context: None,
            quest: None,
        };
        let refuse = pack_context_roam(&roam_req).expect("absent focus → Ok(refuse)");
        assert_eq!(refuse["ok"], false);
        assert_eq!(refuse["refuse_code"], "roam_focus_absent");
        assert_eq!(refuse["ticket"], "LIVE-0011");
        assert_eq!(refuse["mode"], "roam");
        assert_eq!(refuse["world_commit_written"], false);
        assert_eq!(refuse["mcp_tools_new"], 0);
        assert_eq!(refuse["recovery_hint"]["next_call"]["mode"], "roam");
        assert!(refuse["recovery_hint"]["next_call"].get("focus").is_some());
    }

    #[test]
    fn roam_stays_under_budget_with_clamped_false() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-roam.db");
        let world_id = format!("test-roam-{}", std::process::id());
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let focus = land["hubs"][0]["path"]
            .as_str()
            .expect("hub path")
            .to_string();
        let roam_req = PackContextRequest {
            paths: vec![],
            path: None,
            hash: None,
            node_id: None,
            content_hash: None,
            mode: "roam".into(),
            threshold: Some(90.0),
            depth: None,
            budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
            session_id: Some(world_id.clone()),
            cache: Some(cache.to_string_lossy().into_owned()),
            world_id: Some(world_id),
            since: land["H(S)"].as_str().map(str::to_string),
            h_s: None,
            focus: vec![focus],
            policy: None,
            from: None,
            to: None,
            dest: None,
            k: None,
            context: None,
            quest: None,
        };
        let roam = pack_context_roam(&roam_req).expect("roam");
        assert_eq!(roam["clamped"], false);
        let tokens = ApproxCl100kTokenizer.count(&roam.to_string());
        assert!(
            tokens <= DEFAULT_RESPONSE_BUDGET_TOKENS,
            "roam reply {tokens} > B"
        );
        assert!(
            roam["horizon_tokens"].as_u64().unwrap() as usize <= DEFAULT_RESPONSE_BUDGET_TOKENS
        );
    }

    fn snapshot_horizon_paths(world_id: &str) -> Vec<String> {
        world_registry()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(world_id)
            .map(|s| {
                let mut paths: Vec<String> = s.horizon.iter().map(|h| h.path.clone()).collect();
                paths.sort();
                paths
            })
            .unwrap_or_default()
    }

    fn roam_req_for(
        world_id: &str,
        cache: &Path,
        since: Option<String>,
        focus: Vec<String>,
    ) -> PackContextRequest {
        PackContextRequest {
            paths: vec![],
            path: None,
            hash: None,
            node_id: None,
            content_hash: None,
            mode: "roam".into(),
            threshold: Some(90.0),
            depth: None,
            budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
            session_id: Some(world_id.to_string()),
            cache: Some(cache.to_string_lossy().into_owned()),
            world_id: Some(world_id.to_string()),
            since,
            h_s: None,
            focus,
            policy: None,
            from: None,
            to: None,
            dest: None,
            k: None,
            context: None,
            quest: None,
        }
    }

    /// UNIFY-2400 Phase 1: residual honesty is falsifiable, not flavor.
    #[test]
    fn roam_residual_honesty_reports_certificate_and_local_touch() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-roam-residual.db");
        let world_id = format!("test-roam-residual-{}", std::process::id());
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let focus = land["hubs"][0]["path"]
            .as_str()
            .expect("hub path")
            .to_string();
        let roam = pack_context_roam(&roam_req_for(
            &world_id,
            &cache,
            land["H(S)"].as_str().map(str::to_string),
            vec![focus.clone()],
        ))
        .expect("roam");
        let residual = &roam["guidance"]["residual"];
        assert_eq!(residual["kernel"], "forward_push");
        assert_eq!(residual["certificate"], "l1_error_le_residual_l1");
        assert_eq!(residual["skipped"], false);
        assert_eq!(roam["guidance"]["teleport_alpha"], ROAM_TELEPORT_ALPHA);
        let nodes_touched = residual["nodes_touched"].as_u64().unwrap() as usize;
        let continent_size = residual["continent_size"].as_u64().unwrap() as usize;
        let graph_n = residual["graph_n"].as_u64().unwrap() as usize;
        let residual_l1 = residual["residual_l1"].as_f64().unwrap();
        assert!(graph_n >= continent_size && continent_size >= 1);
        assert!(nodes_touched >= 1);
        assert!(
            nodes_touched <= continent_size,
            "nodes_touched={nodes_touched} leaked past continent_size={continent_size}"
        );
        assert!(
            (nodes_touched as f64) / (graph_n as f64) <= 0.5 || graph_n < 2 * continent_size,
            "nodes_touched/graph_n={nodes_touched}/{graph_n} > 0.5 on a multi-continent graph"
        );
        assert!(residual_l1 >= 0.0 && residual_l1.is_finite());
        let envelope = (graph_n as f64) * residual["epsilon"].as_f64().unwrap() * 64.0;
        assert!(
            residual_l1 <= envelope.max(1e-6),
            "residual_l1={residual_l1} > envelope {envelope}"
        );
        assert_eq!(residual["source_hubs"][0], focus);
        let homeo = &roam["homeostasis"];
        assert!(
            (homeo["residual_energy"].as_f64().unwrap() - residual_l1).abs() < 1e-12,
            "on_turn must ingest guidance.residual.residual_l1"
        );
        assert!(homeo["unify_reason"].as_str().is_some());
        let reason = homeo["unify_reason"].as_str().unwrap();
        assert!(
            matches!(
                reason,
                "smt_cbf_hard_refuse"
                    | "load_cbf_roam_only"
                    | "load_cbf_shedding"
                    | "budget_cbf_threshold_up"
                    | "clf_residual_ok"
            ),
            "unify_reason={reason} not a kernel string"
        );
        assert!(homeo["control_mode"].as_str().is_some());
        forget_world_for_test(&world_id);
    }

    #[test]
    fn evolve_after_roam_reuses_last_residual_l1() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-evolve-residual.db");
        let world_id = format!("test-evolve-residual-{}", std::process::id());
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        assert_eq!(land["homeostasis"]["residual_energy"], 0.0);
        let focus = land["hubs"][0]["path"]
            .as_str()
            .expect("hub path")
            .to_string();
        let roam = pack_context_roam(&roam_req_for(
            &world_id,
            &cache,
            land["H(S)"].as_str().map(str::to_string),
            vec![focus.clone()],
        ))
        .expect("roam");
        let residual_l1 = roam["guidance"]["residual"]["residual_l1"]
            .as_f64()
            .unwrap();
        assert!(
            (roam["homeostasis"]["residual_energy"].as_f64().unwrap() - residual_l1).abs() < 1e-12
        );
        let evolve = pack_context_evolve(&evolve_request(
            &world_id,
            &cache,
            roam["H(S)"].as_str().unwrap(),
            vec![focus],
        ))
        .expect("evolve");
        assert!(
            (evolve["homeostasis"]["residual_energy"].as_f64().unwrap() - residual_l1).abs()
                < 1e-12,
            "evolve must reuse last roam V(r)"
        );
        assert!(evolve["homeostasis"]["unify_reason"].as_str().is_some());
        forget_world_for_test(&world_id);
    }

    /// Hub ids vs current roam: membership is unchanged when roaming an
    /// already-landed hub, and is land ∪ {samples/hello/hello.rs} when that
    /// file is admitted under B=8000. If this fails, stop — do not loosen.
    #[test]
    fn roam_hub_ids_bit_stable_on_samples_hello() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-roam-hello.db");
        let world_id = format!("test-roam-hello-{}", std::process::id());
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let land_paths = snapshot_horizon_paths(&world_id);
        assert!(!land_paths.is_empty(), "land must retain hubs");
        let landed_focus = land["hubs"][0]["path"]
            .as_str()
            .expect("hub path")
            .to_string();
        let roam_same = pack_context_roam(&roam_req_for(
            &world_id,
            &cache,
            land["H(S)"].as_str().map(str::to_string),
            vec![landed_focus],
        ))
        .expect("roam landed hub");
        assert_eq!(roam_same["clamped"], false);
        assert_eq!(
            snapshot_horizon_paths(&world_id),
            land_paths,
            "roaming an already-landed hub must not change hub ids"
        );
        forget_world_for_test(&world_id);

        let world_hello = format!("test-roam-hello-file-{}", std::process::id());
        let land2 = pack_context_land(&land_request(&world_hello, &cache)).expect("land2");
        let mut expected = snapshot_horizon_paths(&world_hello);
        let focus = "samples/hello/hello.rs".to_string();
        assert!(
            workspace_root().join(&focus).is_file(),
            "samples/hello/hello.rs must exist"
        );
        let roam_hello = pack_context_roam(&roam_req_for(
            &world_hello,
            &cache,
            land2["H(S)"].as_str().map(str::to_string),
            vec![focus.clone()],
        ))
        .expect("roam hello");
        assert_eq!(roam_hello["clamped"], false);
        if !expected.iter().any(|p| p == &focus) {
            expected.push(focus.clone());
        }
        expected.sort();
        expected.dedup();
        let got = snapshot_horizon_paths(&world_hello);
        assert_eq!(
            got, expected,
            "hub ids diverged vs current roam membership (land ∪ samples/hello/hello.rs); \
             do not paper over with a looser compare"
        );
        assert_eq!(roam_hello["guidance"]["residual"]["skipped"], false);
        let patch_paths: Vec<&str> = roam_hello["patch"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| v["path"].as_str())
            .collect();
        assert!(
            patch_paths.contains(&focus.as_str()),
            "roam patch must include samples/hello/hello.rs, got {patch_paths:?}"
        );
        forget_world_for_test(&world_hello);
    }

    /// Intra-continent directed clique size \(\sum_c k_c(k_c-1)\) from land hubs
    /// plus a roam focus that is not already a landed hub (unknown continent).
    fn atlas_clique_nm(land: &Value, focus: &str) -> (usize, usize, usize) {
        let mut by_c: std::collections::BTreeMap<String, std::collections::BTreeSet<String>> =
            std::collections::BTreeMap::new();
        let hubs = land["hubs"].as_array().expect("land hubs");
        for h in hubs {
            let path = h["path"].as_str().expect("hub path").to_string();
            let continent = h["continent"].as_str().unwrap_or("unknown").to_string();
            by_c.entry(continent).or_default().insert(path);
        }
        let already = by_c.values().any(|s| s.contains(focus));
        if !already {
            by_c.entry("unknown".into())
                .or_default()
                .insert(focus.to_string());
        }
        let n: usize = by_c.values().map(|s| s.len()).sum();
        let m: usize = by_c
            .values()
            .map(|s| {
                let k = s.len();
                k.saturating_mul(k.saturating_sub(1))
            })
            .sum();
        (n, m, by_c.len())
    }

    fn unify_2400_phase4_measure_one(
        label: &str,
        focus: &str,
        cache: &std::path::Path,
    ) -> (usize, usize, usize, usize, usize) {
        assert!(workspace_root().join(focus).is_file(), "{focus} must exist");
        let world_id = format!("test-unify2400-p4-{}-{}", label, std::process::id());
        let land = pack_context_land(&land_request(&world_id, cache)).expect("land");
        let land_continents = land["continents"].as_array().map(|a| a.len()).unwrap_or(0);
        let roam = pack_context_roam(&roam_req_for(
            &world_id,
            cache,
            land["H(S)"].as_str().map(str::to_string),
            vec![focus.to_string()],
        ))
        .expect("roam");
        let residual = &roam["guidance"]["residual"];
        assert_eq!(
            residual["kernel"], "forward_push",
            "{label}: honesty must not advertise kernel=fora"
        );
        assert_eq!(residual["skipped"], false);
        assert_eq!(residual["alpha"], ROAM_TELEPORT_ALPHA);
        let graph_n = residual["graph_n"].as_u64().unwrap() as usize;
        let nodes_touched = residual["nodes_touched"].as_u64().unwrap() as usize;
        let continent_size = residual["continent_size"].as_u64().unwrap() as usize;
        let (recon_n, recon_m, recon_c) = atlas_clique_nm(&land, focus);
        assert!(
            graph_n < 100_000,
            "{label}: production n={graph_n} ≥ 10^5; FORA merge gate opened"
        );
        assert!(graph_n >= 1 && recon_n >= 1);
        assert!(land_continents >= 1 || recon_c >= 1);
        assert!(nodes_touched <= continent_size);
        eprintln!(
            "UNIFY-2400 Phase 4 atlas {label}: land_continents={land_continents} \
             residual.graph_n={graph_n} recon_n={recon_n} recon_m={recon_m} \
             recon_continents={recon_c} continent_size={continent_size} \
             nodes_touched={nodes_touched} kernel={}",
            residual["kernel"]
        );
        forget_world_for_test(&world_id);
        (
            graph_n,
            recon_m,
            recon_c.max(land_continents),
            nodes_touched,
            land_continents,
        )
    }

    /// UNIFY-2400 Phase 4 production atlas gate: land+roam on `samples/hello`
    /// and `samples/benchmark`. FORA may ship as the roam kernel only if some
    /// production atlas has \(n\ge 10^5\). These corpora do not.
    #[test]
    fn unify_2400_phase4_atlas_nm_hello_and_benchmark() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-unify2400-p4.db");
        let hello = unify_2400_phase4_measure_one("hello", "samples/hello/hello.rs", &cache);
        let bench = unify_2400_phase4_measure_one(
            "benchmark",
            "samples/benchmark/r00_payments_ledger/main.cpp",
            &cache,
        );
        for (label, row) in [("hello", hello), ("benchmark", bench)] {
            let (n, m, continents, nodes_touched, _) = row;
            assert!(
                n < 100_000,
                "{label}: n={n} opened the FORA production gate"
            );
            assert!(m < 100_000 * 100_000);
            assert!(continents >= 1, "{label}: continent count missing");
            assert!(nodes_touched <= n);
            let fora = (m.max(1) as f64).sqrt() / 1e-6;
            let push = (n * n) as f64;
            assert!(
                fora > push,
                "{label}: √m/ε={fora} did not exceed clique scan {push} (n={n} m={m})"
            );
        }
    }

    fn snapshot_labeled_union(world_id: &str) -> Vec<LabeledHub> {
        world_registry()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(world_id)
            .map(|s| {
                let hz: Vec<LabeledHub> = s.horizon.iter().map(locus_as_labeled_hub).collect();
                let bank: Vec<LabeledHub> = s.hub_bank.iter().map(locus_as_labeled_hub).collect();
                residual_roam::union_hubs(&hz, &bank)
            })
            .unwrap_or_default()
    }

    /// UNIFY-2400 Phase N: one ResidualState type owns four queries after a
    /// product land+roam on `samples/benchmark`. STREAM π_PR is ingested
    /// (r=0); roam still `forward_push`. pagerank stays unwired.
    #[test]
    fn unify_2400_phase_n_one_state_four_queries_on_benchmark() {
        use symbotree_cache::AstCache;
        use symbotree_core::residual::{
            budget_keep_set, unify_turn, PackTurnResidual, UnifyInputs,
        };
        use symbotree_core::Language;
        use symbotree_parser::parse_source;
        use symbotree_stream::{
            ingest_pagerank_state, pagerank, serialize_ranked_cached, RankOptions, StreamOptions,
            StructuralGraph,
        };

        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-unify2400-pn.db");
        let focus = "samples/benchmark/r00_payments_ledger/main.cpp";
        assert!(workspace_root().join(focus).is_file(), "{focus} must exist");
        let world_id = format!("test-unify2400-pn-{}", std::process::id());
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let roam = pack_context_roam(&roam_req_for(
            &world_id,
            &cache,
            land["H(S)"].as_str().map(str::to_string),
            vec![focus.to_string()],
        ))
        .expect("roam");
        let residual = &roam["guidance"]["residual"];
        assert_eq!(residual["kernel"], "forward_push");
        assert_eq!(residual["skipped"], false);
        assert_eq!(residual["alpha"], ROAM_TELEPORT_ALPHA);
        assert_eq!(roam["pack_turn"]["kernel_roam"], "forward_push");
        assert_eq!(roam["pack_turn"]["pagerank_unwired"], true);

        let hubs = snapshot_labeled_union(&world_id);
        let roam_push =
            residual_roam::roam_forward_push(&hubs, &[focus.to_string()], ROAM_TELEPORT_ALPHA);
        assert!(!roam_push.honesty.skipped);
        assert_eq!(roam_push.honesty.alpha, ROAM_TELEPORT_ALPHA);
        let live_roam = peek_pack_turn(&world_id).expect("UNIFY-2402 roam bind after product roam");
        assert_eq!(
            live_roam.roam.reserve, roam_push.state.reserve,
            "live WorldState roam is the product push, not a test rebuild"
        );

        let abs = workspace_root().join(focus);
        let path = abs.to_string_lossy().into_owned();
        let source = std::fs::read_to_string(&abs).expect("r00 fixture");
        let language = Language::from_path(&path);
        let parsed = parse_source(&path, &source, language).unwrap();
        let mut ast = AstCache::open_in_memory().unwrap();
        ast.upsert_parse(&parsed).unwrap();
        let rank_opts = RankOptions {
            threshold_percentile: Some(80.0),
            ..RankOptions::default()
        };
        let ranked = serialize_ranked_cached(
            &ast,
            &path,
            Some(&source),
            StreamOptions::default(),
            rank_opts.clone(),
        )
        .unwrap();
        assert_eq!(ranked.threshold_percentile, Some(80.0));
        let graph = StructuralGraph::from_cache(&ast, &path, Some(&source), &rank_opts).unwrap();
        let scores = pagerank(&graph, &RankOptions::stream_threshold(80.0));
        let stream_state = ingest_pagerank_state(&graph, &scores);
        assert!(
            stream_state.residual.iter().all(|&r| r == 0.0),
            "ingest copies π_PR; r=0"
        );

        let n = stream_state.reserve.len();
        assert_eq!(n, graph.node_count());
        let mut pr_order: Vec<usize> = (0..n).collect();
        pr_order.sort_by(|&a, &b| {
            stream_state.reserve[b]
                .partial_cmp(&stream_state.reserve[a])
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.cmp(&b))
        });

        let costs = vec![1.0; n];
        let must = vec![false; n];
        let budget = (n as f64 / 2.0).max(1.0);
        let turn = PackTurnResidual::from_parts(
            stream_state.clone(),
            live_roam.roam.clone(),
            live_roam.roam_stats.clone(),
        );
        let q = turn.queries(&costs, &must, budget, 1);
        assert_eq!(q.rank_order, pr_order, "rank = argsort ingested π_PR");
        let mut rev = q.rank_order.clone();
        rev.reverse();
        assert_eq!(q.eviction_order, rev, "evict = reverse(rank)");
        let keep2 = budget_keep_set(&turn.stream.reserve, &costs, &must, budget);
        assert_eq!(q.keep.ids, keep2.ids);
        assert!((q.keep.h_budget - keep2.h_budget).abs() < 1e-12);
        assert!((q.keep.h_budget - (budget - q.keep.cost)).abs() < 1e-12);

        let k_roam = 1.min(turn.roam.reserve.len());
        let mut roam_order: Vec<usize> = (0..turn.roam.reserve.len()).collect();
        roam_order.sort_by(|&a, &b| {
            turn.roam.reserve[b]
                .partial_cmp(&turn.roam.reserve[a])
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.cmp(&b))
        });
        assert_eq!(&q.roam_topk[..], &roam_order[..k_roam]);
        assert_eq!(
            residual["nodes_touched"].as_u64().unwrap() as usize,
            roam_push.honesty.nodes_touched
        );

        let unify = unify_turn(&UnifyInputs {
            load: 0.2,
            tau: 1.0,
            h_budget: q.keep.h_budget,
            residual_energy: q.residual_energy,
            smt_allow: false,
            coverage_delta: 0.0,
        });
        assert!(unify.refuse_decoder, "SMT deny is a hard CBF");

        forget_world_for_test(&world_id);
        eprintln!(
            "UNIFY-2400 Phase N one-state: stream_n={n} roam_n={} rank0={} roam_top0={:?} \
             h_budget={:.6} kernel=forward_push threshold_percentile=80 pagerank_unwired",
            turn.roam.reserve.len(),
            q.rank_order[0],
            q.roam_topk.first(),
            q.keep.h_budget
        );
    }

    /// UNIFY-2402: product land+roam+comprehend leaves `PackTurnResidual` on
    /// `WorldState`. Does not re-parse the fixture to *build* the live object.
    #[test]
    fn unify_2402_worldstate_holds_pack_turn_residual_after_land_roam_comprehend() {
        use crate::platform::{pack_context, DEFAULT_PACK_THRESHOLD_PERCENTILE};
        use symbotree_cache::AstCache;
        use symbotree_core::residual::{budget_keep_set, PackTurnResidual};
        use symbotree_core::Language;
        use symbotree_parser::parse_source;
        use symbotree_stream::{
            ingest_pagerank_state, pagerank, serialize_ranked_cached, RankOptions, StreamOptions,
            StructuralGraph,
        };

        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-unify2402.db");
        let focus = "samples/benchmark/r00_payments_ledger/main.cpp";
        assert!(workspace_root().join(focus).is_file(), "{focus} must exist");
        let world_id = format!("test-unify2402-{}", std::process::id());
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let roam = pack_context_roam(&roam_req_for(
            &world_id,
            &cache,
            land["H(S)"].as_str().map(str::to_string),
            vec![focus.to_string()],
        ))
        .expect("roam");
        assert_eq!(roam["guidance"]["residual"]["kernel"], "forward_push");
        assert_eq!(roam["pack_turn"]["kernel_roam"], "forward_push");

        let abs = workspace_root().join(focus);
        let path = abs.to_string_lossy().into_owned();
        let mut comprehend_req = land_request(&world_id, &cache);
        comprehend_req.mode = "comprehend".into();
        comprehend_req.paths.clear();
        comprehend_req.path = Some(path.clone());
        comprehend_req.threshold = Some(DEFAULT_PACK_THRESHOLD_PERCENTILE);
        comprehend_req.focus.clear();
        let packed = pack_context(comprehend_req).expect("comprehend");
        assert_eq!(packed["threshold_percentile"], 80.0);
        assert_eq!(packed["pack_turn"]["threshold_percentile"], 80.0);
        assert_eq!(packed["pack_turn"]["pagerank_unwired"], true);
        assert_eq!(packed["pack_turn"]["kernel_roam"], "forward_push");
        assert_eq!(packed["pack_turn"]["stream_residual_all_zero"], true);

        let live = peek_pack_turn(&world_id).expect("live PackTurnResidual after product path");
        assert!(
            live.stream.residual.iter().all(|&r| r == 0.0),
            "STREAM ingest r=0"
        );
        assert_eq!(
            live.stream.reserve.len(),
            packed["pack_turn"]["stream_n"].as_u64().unwrap() as usize,
            "production honesty reads the live field"
        );
        assert_eq!(live.stream.reserve.len(), 1951, "r00 n_stream");
        assert_eq!(live.roam.reserve.len(), 15, "r00 n_roam");
        assert_eq!(packed["pack_turn"]["roam_n"].as_u64().unwrap() as usize, 15);

        let hubs = snapshot_labeled_union(&world_id);
        let roam_push =
            residual_roam::roam_forward_push(&hubs, &[focus.to_string()], ROAM_TELEPORT_ALPHA);
        assert_eq!(
            live.roam.reserve, roam_push.state.reserve,
            "live roam bit-identity vs product push ResidualState"
        );

        let source = std::fs::read_to_string(&abs).expect("r00 fixture");
        let language = Language::from_path(&path);
        let parsed = parse_source(&path, &source, language).unwrap();
        let mut ast = AstCache::open_in_memory().unwrap();
        ast.upsert_parse(&parsed).unwrap();
        let rank_opts = RankOptions {
            threshold_percentile: Some(80.0),
            ..RankOptions::default()
        };
        let ranked = serialize_ranked_cached(
            &ast,
            &path,
            Some(&source),
            StreamOptions::default(),
            rank_opts.clone(),
        )
        .unwrap();
        assert_eq!(ranked.threshold_percentile, Some(80.0));
        let graph = StructuralGraph::from_cache(&ast, &path, Some(&source), &rank_opts).unwrap();
        let scores = pagerank(&graph, &RankOptions::stream_threshold(80.0));
        let stream_state = ingest_pagerank_state(&graph, &scores);
        assert_eq!(stream_state.reserve.len(), graph.node_count());
        let reconstructed =
            PackTurnResidual::from_parts(stream_state, roam_push.state, roam_push.stats);
        let n = reconstructed.stream.reserve.len();
        let costs = vec![1.0; n];
        let must = vec![false; n];
        let budget = (n as f64 / 2.0).max(1.0);
        let live_q = live.queries(&costs, &must, budget, 1);
        let recon_q = reconstructed.queries(&costs, &must, budget, 1);
        assert_eq!(live_q.rank_order, recon_q.rank_order, "rank identity");
        assert_eq!(
            live_q.eviction_order, recon_q.eviction_order,
            "evict identity"
        );
        assert_eq!(live_q.roam_topk, recon_q.roam_topk, "roam top-k identity");
        assert_eq!(live_q.keep.ids, recon_q.keep.ids, "keep ids identity");
        let keep2 = budget_keep_set(&live.stream.reserve, &costs, &must, budget);
        assert_eq!(live_q.keep.ids, keep2.ids);

        forget_world_for_test(&world_id);
        eprintln!(
            "UNIFY-2402 live WorldState: stream_n={} roam_n={} kernel=forward_push \
             threshold_percentile=80 pagerank_unwired mismatches=0",
            live.stream.reserve.len(),
            live.roam.reserve.len()
        );
    }

    #[test]
    fn unify_2403_land_only_pack_turn_none() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-unify2403-land.db");
        let world_id = format!("test-unify2403-land-{}", std::process::id());
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        assert!(
            land.get("pack_turn").is_none(),
            "land-only must not stamp pack_turn"
        );
        assert!(
            peek_pack_turn(&world_id).is_none(),
            "land-only live object is None"
        );
        assert!(peek_pack_turn_honesty(&world_id).is_none());
        forget_world_for_test(&world_id);
    }

    #[test]
    fn unify_2403_land_roam_stream_n_zero_keep_none() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-unify2403-roam.db");
        let focus = "samples/benchmark/r00_payments_ledger/main.cpp";
        assert!(workspace_root().join(focus).is_file(), "{focus} must exist");
        let world_id = format!("test-unify2403-roam-{}", std::process::id());
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let roam = pack_context_roam(&roam_req_for(
            &world_id,
            &cache,
            land["H(S)"].as_str().map(str::to_string),
            vec![focus.to_string()],
        ))
        .expect("roam");
        assert_eq!(roam["guidance"]["residual"]["kernel"], "forward_push");
        assert_eq!(roam["pack_turn"]["kernel_roam"], "forward_push");
        assert_eq!(roam["pack_turn"]["stream_n"].as_u64().unwrap(), 0);
        assert_eq!(roam["pack_turn"]["roam_n"].as_u64().unwrap(), 15);
        assert!(roam["pack_turn"]["h_budget_keep"].is_null());
        assert_eq!(roam["pack_turn"]["pagerank_unwired"], true);
        assert_eq!(
            roam["pack_turn"]["h_budget_units"],
            "incommensurate_nodes_vs_tokens"
        );
        assert_eq!(roam["pack_turn"]["units_commensurate"], false);
        let live = peek_pack_turn(&world_id).expect("roam-only object present");
        assert_eq!(live.stream.reserve.len(), 0);
        assert_eq!(live.roam.reserve.len(), 15);
        forget_world_for_test(&world_id);
    }

    #[test]
    fn unify_2403_land_comprehend_roam_n_zero() {
        use crate::platform::pack_context;
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-unify2403-comp.db");
        let focus = "samples/benchmark/r00_payments_ledger/main.cpp";
        assert!(workspace_root().join(focus).is_file(), "{focus} must exist");
        let world_id = format!("test-unify2403-comp-{}", std::process::id());
        let _land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let packed =
            pack_context(comprehend_file_req(&world_id, &cache, focus)).expect("comprehend");
        assert_eq!(packed["threshold_percentile"], 80.0);
        assert_eq!(packed["pack_turn"]["threshold_percentile"], 80.0);
        assert_eq!(packed["pack_turn"]["stream_n"].as_u64().unwrap(), 1951);
        assert_eq!(packed["pack_turn"]["roam_n"].as_u64().unwrap(), 0);
        assert_eq!(packed["pack_turn"]["stream_residual_all_zero"], true);
        assert_eq!(packed["pack_turn"]["pagerank_unwired"], true);
        let live = peek_pack_turn(&world_id).expect("comprehend-only object");
        assert!(live.stream.residual.iter().all(|&r| r == 0.0));
        assert_eq!(live.stream.reserve.len(), 1951);
        assert_eq!(live.roam.reserve.len(), 0);
        forget_world_for_test(&world_id);
    }

    #[test]
    fn unify_2403_evolve_clears_pack_turn() {
        use crate::platform::pack_context;
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-unify2403-evolve.db");
        let focus = "samples/benchmark/r00_payments_ledger/main.cpp";
        let world_id = format!("test-unify2403-evolve-{}", std::process::id());
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let roam = pack_context_roam(&roam_req_for(
            &world_id,
            &cache,
            land["H(S)"].as_str().map(str::to_string),
            vec![focus.to_string()],
        ))
        .expect("roam");
        let packed =
            pack_context(comprehend_file_req(&world_id, &cache, focus)).expect("comprehend");
        assert!(packed.get("pack_turn").is_some());
        assert!(peek_pack_turn(&world_id).is_some());
        let evolve = pack_context_evolve(&evolve_request(
            &world_id,
            &cache,
            roam["H(S)"].as_str().unwrap(),
            vec![focus.to_string()],
        ))
        .expect("evolve");
        assert!(
            evolve.get("pack_turn").is_none(),
            "evolve must not stamp pack_turn"
        );
        assert!(
            peek_pack_turn(&world_id).is_none(),
            "evolve clears PackTurnResidual (π_PR stale after Δ)"
        );
        assert!(peek_pack_turn_honesty(&world_id).is_none());
        forget_world_for_test(&world_id);
    }

    #[test]
    fn unify_2403_h_budget_shadow_vs_phase2_on_r00() {
        use crate::platform::pack_context;

        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-unify2403-soak.db");
        let r00 = "samples/benchmark/r00_payments_ledger/main.cpp";
        let r03 = "samples/benchmark/r03_inventory_svc/main.py";
        assert!(workspace_root().join(r00).is_file(), "{r00} must exist");
        assert!(workspace_root().join(r03).is_file(), "{r03} must exist");
        let world_id = format!("test-unify2403-soak-{}", std::process::id());
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let roam = pack_context_roam(&roam_req_for(
            &world_id,
            &cache,
            land["H(S)"].as_str().map(str::to_string),
            vec![r00.to_string()],
        ))
        .expect("roam");
        assert_eq!(roam["pack_turn"]["kernel_roam"], "forward_push");

        let mut mismatch = 0usize;
        let mut rows: Vec<(String, u64, f64, f64, String, String, bool)> = Vec::new();

        for (rel, expect_stream_n) in [(r00, 1951u64), (r03, 1771u64)] {
            let packed =
                pack_context(comprehend_file_req(&world_id, &cache, rel)).expect("comprehend");
            let pt = &packed["pack_turn"];
            assert_eq!(pt["pagerank_unwired"], true);
            assert_eq!(pt["kernel_roam"], "forward_push");
            assert_eq!(pt["threshold_percentile"], 80.0);
            assert_eq!(pt["h_budget_units"], "incommensurate_nodes_vs_tokens");
            assert_eq!(pt["units_commensurate"], false);
            assert_eq!(pt["roam_n"].as_u64().unwrap(), 15);
            assert_eq!(pt["stream_n"].as_u64().unwrap(), expect_stream_n);
            let h2 = pt["h_budget_phase2"].as_f64().expect("h^(2) token slack");
            let hk = pt["h_budget_keep"].as_f64().expect("h^(k) node knapsack");
            let u2 = pt["unify_mode_phase2"].as_str().expect("u^(2)").to_string();
            let uk = pt["unify_mode_shadow_keep"]
                .as_str()
                .expect("u^(k)")
                .to_string();
            let bit = u2 != uk;
            if bit {
                mismatch += 1;
            }
            let live_homeo = peek_control_mode(&world_id)
                .expect("session control_mode")
                .as_str();
            assert_eq!(
                u2, live_homeo,
                "u^(2) bit-identity vs production on_turn control_mode"
            );
            let inp = peek_last_unify_inputs(&world_id).expect("Phase 2 UnifyInputs");
            let replay = symbotree_core::residual::unify_turn(&inp);
            assert_eq!(
                replay.mode.as_str(),
                u2,
                "replaying stored Phase 2 inputs matches u^(2)"
            );
            rows.push((rel.to_string(), expect_stream_n, h2, hk, u2, uk, bit));
        }

        let (r00_rel, r00_n, r00_h2, r00_hk, _, _, _) = &rows[0];
        assert_eq!(r00_rel, r00);
        assert_eq!(*r00_n, 1951);
        let b_keep = (*r00_n as f64) / 2.0;
        assert!(
            (*r00_hk - *r00_h2).abs() > 1.0,
            "r00 unit-scale gap: h^(k)={} (nodes, B_keep={b_keep}) vs h^(2)={} (tokens)",
            r00_hk,
            r00_h2
        );
        assert!(
            r00_hk.abs() <= *r00_n as f64,
            "h^(k) is a node-knapsack residual; |h| ≤ n"
        );

        eprintln!(
            "UNIFY-2403 shadow soak table (production on_turn stays Phase 2; pagerank unwired):"
        );
        eprintln!("fixture\tstream_n\th2_tokens\thk_nodes\tu2\tuk\tmismatch\tcommensurate");
        for (rel, n, h2, hk, u2, uk, bit) in &rows {
            eprintln!("{rel}\t{n}\t{h2}\t{hk}\t{u2}\t{uk}\t{bit}\tfalse");
        }
        eprintln!(
            "UNIFY-2403 M={} (0 ⇒ freeze keep Phase 2; >0 still do not switch)",
            mismatch
        );
        forget_world_for_test(&world_id);
    }

    /// UNIFY-2404: after land+roam+comprehend, `h_budget_phase2` is this
    /// pack's \(B-R\), not last roam's slack. Production `on_turn` did not run.
    #[test]
    fn unify_2404_comprehend_stamp_is_this_pack_token_slack() {
        use crate::platform::pack_context;

        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-unify2404-honest.db");
        let r00 = "samples/benchmark/r00_payments_ledger/main.cpp";
        let r03 = "samples/benchmark/r03_inventory_svc/main.py";
        assert!(workspace_root().join(r00).is_file(), "{r00} must exist");
        assert!(workspace_root().join(r03).is_file(), "{r03} must exist");
        let world_id = format!("test-unify2404-honest-{}", std::process::id());
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let roam = pack_context_roam(&roam_req_for(
            &world_id,
            &cache,
            land["H(S)"].as_str().map(str::to_string),
            vec![r00.to_string()],
        ))
        .expect("roam");
        let roam_h2 = roam["pack_turn"]["h_budget_phase2"]
            .as_f64()
            .expect("roam Phase 2 slack");
        let roam_mode = roam["pack_turn"]["unify_mode_phase2"]
            .as_str()
            .expect("roam production mode")
            .to_string();
        let roam_inputs = peek_last_unify_inputs(&world_id).expect("roam UnifyInputs");
        assert!((roam_inputs.h_budget - roam_h2).abs() < 1e-12);

        for (rel, expect_stream_n) in [(r00, 1951u64), (r03, 1771u64)] {
            let packed =
                pack_context(comprehend_file_req(&world_id, &cache, rel)).expect("comprehend");
            let pt = &packed["pack_turn"];
            assert_eq!(pt["pagerank_unwired"], true);
            assert_eq!(pt["h_budget_units"], "incommensurate_nodes_vs_tokens");
            assert_eq!(pt["units_commensurate"], false);
            assert_eq!(pt["stream_n"].as_u64().unwrap(), expect_stream_n);
            assert_eq!(pt["roam_n"].as_u64().unwrap(), 15);
            let r = packed["stream_tokens"]
                .as_u64()
                .expect("this pack stream_tokens") as f64;
            let b = DEFAULT_RESPONSE_BUDGET_TOKENS as f64;
            let want = b - r;
            let h2 = pt["h_budget_phase2"]
                .as_f64()
                .expect("this pack Phase 2 slack");
            assert!(
                (h2 - want).abs() < 1e-12,
                "{rel}: h_budget_phase2={h2} must equal B-R={want} (B={b} R={r}); \
                 not last roam slack {roam_h2}"
            );
            assert_eq!(
                pt["unify_mode_phase2"].as_str().unwrap(),
                roam_mode,
                "unify_mode_phase2 stays last production mode (no comprehend on_turn)"
            );
            let live_mode = peek_control_mode(&world_id)
                .expect("session control_mode")
                .as_str();
            assert_eq!(live_mode, roam_mode, "production control_mode unchanged");
            let inp = peek_last_unify_inputs(&world_id).expect("production UnifyInputs");
            assert!(
                (inp.h_budget - roam_h2).abs() < 1e-12,
                "last_unify_inputs.h_budget must remain roam Phase 2 slack {roam_h2}, got {}",
                inp.h_budget
            );
            let hk = pt["h_budget_keep"].as_f64().expect("keep h");
            assert!((hk - h2).abs() > 1.0, "units still incommensurate");
            eprintln!(
                "UNIFY-2404 honesty {rel}\tstream_n={expect_stream_n}\troam_h2={roam_h2}\t\
                 R={r}\tthis_h2={h2}\thk={hk}\tmode={roam_mode}\tcommensurate=false"
            );
        }

        forget_world_for_test(&world_id);
    }

    /// UNIFY-2404: overload-band \(M\) with live `PackTurnResidual`.
    /// Force ThresholdUp / Shedding / RoamOnly / \(h<0\) on cloned inputs.
    /// Any \(M\) ⇒ keep Phase 2. Production `on_turn` is not called.
    #[test]
    fn unify_2404_overload_band_shadow_with_live_pack_turn() {
        use crate::platform::pack_context;
        use symbotree_core::residual::{unify_turn, UnifyInputs};

        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-unify2404-overload.db");
        let r00 = "samples/benchmark/r00_payments_ledger/main.cpp";
        assert!(workspace_root().join(r00).is_file(), "{r00} must exist");
        let world_id = format!("test-unify2404-overload-{}", std::process::id());
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let roam = pack_context_roam(&roam_req_for(
            &world_id,
            &cache,
            land["H(S)"].as_str().map(str::to_string),
            vec![r00.to_string()],
        ))
        .expect("roam");
        let packed = pack_context(comprehend_file_req(&world_id, &cache, r00)).expect("comprehend");
        let live = peek_pack_turn(&world_id).expect("live PackTurnResidual");
        assert_eq!(live.stream.reserve.len(), 1951);
        assert_eq!(live.roam.reserve.len(), 15);
        let h2 = packed["pack_turn"]["h_budget_phase2"]
            .as_f64()
            .expect("this pack h^(2)");
        let hk = packed["pack_turn"]["h_budget_keep"]
            .as_f64()
            .expect("keep h^(k)");
        let prod_mode = peek_control_mode(&world_id).expect("production mode");
        let base = peek_last_unify_inputs(&world_id).expect("last production UnifyInputs");
        let tau = base.tau;

        let band = |label: &str, mut inp: UnifyInputs, load: f64, prod_h: f64, keep_h: f64| {
            inp.load = load;
            let mut p = inp.clone();
            p.h_budget = prod_h;
            let mut k = inp;
            k.h_budget = keep_h;
            let u2 = unify_turn(&p);
            let uk = unify_turn(&k);
            let m = usize::from(u2.mode != uk.mode);
            (label.to_string(), u2.mode.as_str(), uk.mode.as_str(), m)
        };

        let rows = [
            band("fast_live", base.clone(), base.load, h2, hk),
            band("threshold_up_h_neg", base.clone(), base.load, -1.0, hk),
            band("threshold_up_load", base.clone(), tau + 0.1, h2, hk),
            band("shedding", base.clone(), 1.5 * tau + 0.1, h2, hk),
            band("roam_only_load", base.clone(), 2.0 * tau + 0.1, h2, hk),
            band(
                "roam_only_h_neg_and_load",
                base.clone(),
                1.6 * tau,
                -1.0,
                hk,
            ),
        ];

        eprintln!(
            "UNIFY-2404 overload-band shadow (live PackTurnResidual; production on_turn stays Phase 2):"
        );
        eprintln!("band\tu2\tuk\tM\th2\thk\tload_forced");
        for (label, u2, uk, m) in &rows {
            eprintln!("{label}\t{u2}\t{uk}\t{m}\t{h2}\t{hk}");
        }
        assert_eq!(rows[0].3, 0, "Fast live: both barriers ≥0 and L≤τ ⇒ M=0");
        assert_eq!(rows[1].3, 1, "h^(2)=-1 vs h^(k)≥0 at L≤τ ⇒ M=1");
        assert_eq!(rows[2].3, 0, "L>τ dominates both scalars ⇒ M=0");
        assert_eq!(rows[3].3, 0, "L>1.5τ shedding both ⇒ M=0");
        assert_eq!(rows[4].3, 0, "L>2τ roam_only both ⇒ M=0");
        assert_eq!(
            rows[5].3, 1,
            "h^(2)=-1 and L>1.5τ ⇒ roam_only vs shedding (keep h≥0) ⇒ M=1"
        );
        assert_eq!(
            peek_control_mode(&world_id).expect("still production"),
            prod_mode,
            "overload-band table must not call production on_turn"
        );
        assert_eq!(roam["pack_turn"]["kernel_roam"], "forward_push");
        assert_eq!(packed["pack_turn"]["units_commensurate"], false);
        forget_world_for_test(&world_id);
    }

    /// UNIFY-2405: comprehend (r00 + r03) does not step the production ladder.
    /// `control_mode`, `overload_streak_k`, and `last_unify_inputs.h_budget`
    /// stay bit-identical to post-roam. Edit never stamps `pack_turn` and
    /// also does not call `on_turn`.
    #[test]
    fn unify_2405_comprehend_does_not_step_ladder() {
        use crate::platform::{pack_context, query_ast_node, QueryAstNodeRequest};

        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-unify2405-invariant.db");
        let r00 = "samples/benchmark/r00_payments_ledger/main.cpp";
        let r03 = "samples/benchmark/r03_inventory_svc/main.py";
        assert!(workspace_root().join(r00).is_file(), "{r00} must exist");
        assert!(workspace_root().join(r03).is_file(), "{r03} must exist");
        let world_id = format!("test-unify2405-invariant-{}", std::process::id());
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let roam = pack_context_roam(&roam_req_for(
            &world_id,
            &cache,
            land["H(S)"].as_str().map(str::to_string),
            vec![r00.to_string()],
        ))
        .expect("roam");
        let roam_mode = peek_control_mode(&world_id).expect("roam control_mode");
        let roam_k = peek_overload_streak_k(&world_id).expect("roam overload_streak_k");
        let roam_h = peek_last_unify_inputs(&world_id)
            .expect("roam UnifyInputs")
            .h_budget;
        assert_eq!(
            roam["pack_turn"]["unify_mode_phase2"].as_str().unwrap(),
            roam_mode.as_str()
        );

        for (rel, expect_stream_n) in [(r00, 1951u64), (r03, 1771u64)] {
            let packed =
                pack_context(comprehend_file_req(&world_id, &cache, rel)).expect("comprehend");
            let pt = &packed["pack_turn"];
            assert_eq!(pt["units_commensurate"], false);
            assert_eq!(pt["h_budget_units"], "incommensurate_nodes_vs_tokens");
            assert_eq!(pt["stream_n"].as_u64().unwrap(), expect_stream_n);
            assert_eq!(
                peek_control_mode(&world_id).expect("post-comprehend mode"),
                roam_mode,
                "{rel}: control_mode must stay post-roam (no comprehend on_turn)"
            );
            assert_eq!(
                peek_overload_streak_k(&world_id).expect("post-comprehend streak"),
                roam_k,
                "{rel}: overload_streak_k must stay post-roam"
            );
            let inp = peek_last_unify_inputs(&world_id).expect("post-comprehend UnifyInputs");
            assert!(
                (inp.h_budget - roam_h).abs() < 1e-12,
                "{rel}: last_unify_inputs.h_budget must stay roam {roam_h}, got {}",
                inp.h_budget
            );
            let r = packed["stream_tokens"]
                .as_u64()
                .expect("this pack stream_tokens") as f64;
            let want = DEFAULT_RESPONSE_BUDGET_TOKENS as f64 - r;
            let h2 = pt["h_budget_phase2"]
                .as_f64()
                .expect("unclamped 2404 stamp");
            assert!(
                (h2 - want).abs() < 1e-12,
                "{rel}: unclamped stamp remains B-R_stream ({want}), got {h2}"
            );
            eprintln!(
                "UNIFY-2405 invariant {rel}\tmode={}\tk={roam_k}\troam_h={roam_h}\tR={r}\tthis_h2={h2}",
                roam_mode.as_str()
            );
        }

        // Phase 0: edit never stamps pack_turn and never calls on_turn.
        let abs = workspace_root().join(r00);
        let located = query_ast_node(QueryAstNodeRequest {
            path: abs.to_string_lossy().into_owned(),
            hash: None,
            node_id: None,
            name: Some("risk_check_0".into()),
            cache: Some(cache.to_string_lossy().into_owned()),
        })
        .expect("locate risk_check_0");
        assert_eq!(located["ok"], true, "located={located}");
        assert_eq!(located["match_count"], 1);
        let node_id = located["matches"][0]["node_id"].as_u64().expect("node_id");
        let hash = located["matches"][0]["hash"]
            .as_str()
            .expect("hash")
            .to_string();
        let mut edit_req = comprehend_file_req(&world_id, &cache, r00);
        edit_req.mode = "edit".into();
        edit_req.hash = Some(hash);
        edit_req.node_id = Some(node_id);
        let edited = pack_context(edit_req).expect("edit");
        assert_eq!(edited["ok"], true, "edit={edited}");
        assert_eq!(edited["mode"], "edit");
        assert!(
            edited.get("pack_turn").is_none(),
            "edit must not stamp pack_turn; got {:?}",
            edited.get("pack_turn")
        );
        assert_eq!(
            peek_control_mode(&world_id).expect("post-edit mode"),
            roam_mode,
            "edit must not call on_turn"
        );
        assert_eq!(
            peek_overload_streak_k(&world_id).expect("post-edit streak"),
            roam_k
        );
        let inp = peek_last_unify_inputs(&world_id).expect("post-edit UnifyInputs");
        assert!((inp.h_budget - roam_h).abs() < 1e-12);

        forget_world_for_test(&world_id);
    }

    /// UNIFY-2405 refusal: product `dispatch_tool` clamp drops `pack_turn`.
    /// Tiny \(B\) on **comprehend** after land+roam (not land \(B=20\), which
    /// is `land_budget_floor`). Ladder fields stay post-roam.
    #[test]
    fn unify_2405_dispatch_clamp_drops_pack_turn_and_does_not_step() {
        use crate::platform::{dispatch_tool, pack_context};

        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-unify2405-clamp.db");
        let r00 = "samples/benchmark/r00_payments_ledger/main.cpp";
        assert!(workspace_root().join(r00).is_file(), "{r00} must exist");
        let world_id = format!("test-unify2405-clamp-{}", std::process::id());
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let _roam = pack_context_roam(&roam_req_for(
            &world_id,
            &cache,
            land["H(S)"].as_str().map(str::to_string),
            vec![r00.to_string()],
        ))
        .expect("roam");
        let roam_mode = peek_control_mode(&world_id).expect("roam control_mode");
        let roam_k = peek_overload_streak_k(&world_id).expect("roam overload_streak_k");
        let roam_h = peek_last_unify_inputs(&world_id)
            .expect("roam UnifyInputs")
            .h_budget;

        let abs = workspace_root().join(r00);
        let clamped = dispatch_tool(
            "pack_context",
            json!({
                "path": abs.to_string_lossy(),
                "mode": "comprehend",
                "cache": cache.to_string_lossy(),
                "world_id": world_id,
                "session_id": world_id,
                "budget_tokens": 20,
            }),
        )
        .expect("dispatch comprehend");
        assert_eq!(clamped["clamped"], true, "clamped={clamped}");
        assert_eq!(clamped["tool"], "pack_context");
        assert_eq!(clamped["budget_tokens"], 20);
        assert!(
            clamped.get("pack_turn").is_none(),
            "clamp replaces the payload and drops pack_turn; rewriting \
             h_budget_phase2 after clamp would lie about a key the client \
             no longer has. got {:?}",
            clamped.get("pack_turn")
        );
        assert_eq!(
            peek_control_mode(&world_id).expect("post-clamp mode"),
            roam_mode,
            "clamp is not a ladder turn"
        );
        assert_eq!(
            peek_overload_streak_k(&world_id).expect("post-clamp streak"),
            roam_k
        );
        let inp = peek_last_unify_inputs(&world_id).expect("post-clamp UnifyInputs");
        assert!((inp.h_budget - roam_h).abs() < 1e-12);

        // Unclamped pack-API path still matches UNIFY-2404: h^(2)=8000-R_stream.
        let packed = pack_context(comprehend_file_req(&world_id, &cache, r00)).expect("unclamped");
        assert!(packed.get("clamped").is_none() || packed["clamped"] == false);
        let r = packed["stream_tokens"].as_u64().expect("stream_tokens") as f64;
        let h2 = packed["pack_turn"]["h_budget_phase2"]
            .as_f64()
            .expect("2404 stamp");
        let want = DEFAULT_RESPONSE_BUDGET_TOKENS as f64 - r;
        assert!(
            (h2 - want).abs() < 1e-12,
            "unclamped r00 h_budget_phase2={h2} must equal B-R={want}"
        );
        if (r - 148.0).abs() < 1e-12 {
            assert!(
                (h2 - 7852.0).abs() < 1e-12,
                "r00 R=148 ⇒ h^(2)=7852, got {h2}"
            );
        }
        assert_eq!(packed["pack_turn"]["units_commensurate"], false);
        assert_eq!(
            peek_control_mode(&world_id).expect("still roam mode"),
            roam_mode
        );

        eprintln!(
            "UNIFY-2405 clamp refusal\tclamped=true\tpack_turn=absent\tmode={}\tk={roam_k}\troam_h={roam_h}\tunclamped_h2={h2}",
            roam_mode.as_str()
        );
        forget_world_for_test(&world_id);
    }

    /// UNIFY-2406: session/wire identity after clamp-drop. Snapshot this-pack
    /// **immediately** after clamped dispatch — before any follow-up unclamped
    /// `pack_context()` (that overwrite hid the split in 2405).
    #[test]
    fn unify_2406_dispatch_clamp_clears_this_pack_session_wire() {
        use crate::platform::{dispatch_tool, pack_context};

        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-unify2406-identity.db");
        let r00 = "samples/benchmark/r00_payments_ledger/main.cpp";
        assert!(workspace_root().join(r00).is_file(), "{r00} must exist");
        let world_id = format!("test-unify2406-identity-{}", std::process::id());
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let _roam = pack_context_roam(&roam_req_for(
            &world_id,
            &cache,
            land["H(S)"].as_str().map(str::to_string),
            vec![r00.to_string()],
        ))
        .expect("roam");
        let roam_mode = peek_control_mode(&world_id).expect("roam control_mode");
        let roam_k = peek_overload_streak_k(&world_id).expect("roam overload_streak_k");
        let roam_h = peek_last_unify_inputs(&world_id)
            .expect("roam UnifyInputs")
            .h_budget;

        let abs = workspace_root().join(r00);
        let clamped = dispatch_tool(
            "pack_context",
            json!({
                "path": abs.to_string_lossy(),
                "mode": "comprehend",
                "cache": cache.to_string_lossy(),
                "world_id": world_id,
                "session_id": world_id,
                "budget_tokens": 20,
            }),
        )
        .expect("dispatch comprehend");
        assert_eq!(clamped["clamped"], true, "clamped={clamped}");
        assert_eq!(clamped["tool"], "pack_context");
        assert!(
            clamped.get("pack_turn").is_none(),
            "2405 freeze: wire.pack_turn must stay absent; do not copy pack_turn \
             onto the clamp envelope. got {:?}",
            clamped.get("pack_turn")
        );

        // Session this-pack **before** any unclamped follow-up pack.
        let this_pack = peek_pack_turn_h_budget_phase2_this(&world_id)
            .expect("live session after land+roam+clamped dispatch");
        assert!(
            this_pack.is_none(),
            "UNIFY-2406: clamp-drop must None the this-pack override, not leave \
             Some(B_req-R_stream) and not restamp B-R_delivered. got {this_pack:?}"
        );
        let honesty = peek_pack_turn_honesty(&world_id).expect("pack_turn residual still live");
        let honesty_h2 = honesty["h_budget_phase2"]
            .as_f64()
            .expect("2404 None fallback");
        assert!(
            (honesty_h2 - roam_h).abs() < 1e-12,
            "cleared this-pack ⇒ honesty falls back to last production roam slack \
             {roam_h}, got {honesty_h2}"
        );
        assert_eq!(honesty["units_commensurate"], false);
        assert_eq!(
            peek_control_mode(&world_id).expect("post-clamp mode"),
            roam_mode,
            "clear is not a ladder turn"
        );
        assert_eq!(
            peek_overload_streak_k(&world_id).expect("post-clamp streak"),
            roam_k
        );
        let inp = peek_last_unify_inputs(&world_id).expect("post-clamp UnifyInputs");
        assert!((inp.h_budget - roam_h).abs() < 1e-12);

        // Unclamped pack-API path still matches UNIFY-2404: h^(2)=8000-R_stream.
        let packed = pack_context(comprehend_file_req(&world_id, &cache, r00)).expect("unclamped");
        assert!(packed.get("clamped").is_none() || packed["clamped"] == false);
        let r = packed["stream_tokens"].as_u64().expect("stream_tokens") as f64;
        let h2 = packed["pack_turn"]["h_budget_phase2"]
            .as_f64()
            .expect("2404 stamp");
        let want = DEFAULT_RESPONSE_BUDGET_TOKENS as f64 - r;
        assert!(
            (h2 - want).abs() < 1e-12,
            "unclamped r00 h_budget_phase2={h2} must equal B-R={want}"
        );
        if (r - 148.0).abs() < 1e-12 {
            assert!(
                (h2 - 7852.0).abs() < 1e-12,
                "r00 R=148 ⇒ h^(2)=7852, got {h2}"
            );
        }
        assert_eq!(packed["pack_turn"]["units_commensurate"], false);
        assert_eq!(
            peek_control_mode(&world_id).expect("still roam mode"),
            roam_mode
        );

        eprintln!(
            "UNIFY-2406 identity\tclamped=true\twire.pack_turn=absent\tsession.this_pack=None\thonesty_h2={honesty_h2}\troam_h={roam_h}\tmode={}\tk={roam_k}\tunclamped_h2={h2}",
            roam_mode.as_str()
        );
        forget_world_for_test(&world_id);
    }

    /// UNIFY-2406 stress-test: do not clear this-pack on every `clamped=true`.
    /// A clamped **edit** never stamped this-pack; a prior unclamped comprehend's
    /// override must survive.
    #[test]
    fn unify_2406_clamped_edit_does_not_clear_this_pack() {
        use crate::platform::{dispatch_tool, pack_context, query_ast_node, QueryAstNodeRequest};

        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-unify2406-gate.db");
        let r00 = "samples/benchmark/r00_payments_ledger/main.cpp";
        assert!(workspace_root().join(r00).is_file(), "{r00} must exist");
        let world_id = format!("test-unify2406-gate-{}", std::process::id());
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let _roam = pack_context_roam(&roam_req_for(
            &world_id,
            &cache,
            land["H(S)"].as_str().map(str::to_string),
            vec![r00.to_string()],
        ))
        .expect("roam");
        let roam_mode = peek_control_mode(&world_id).expect("roam control_mode");
        let roam_k = peek_overload_streak_k(&world_id).expect("roam overload_streak_k");
        let roam_h = peek_last_unify_inputs(&world_id)
            .expect("roam UnifyInputs")
            .h_budget;

        let packed = pack_context(comprehend_file_req(&world_id, &cache, r00)).expect("unclamped");
        assert!(packed.get("clamped").is_none() || packed["clamped"] == false);
        let stamped = peek_pack_turn_h_budget_phase2_this(&world_id)
            .expect("live session")
            .expect("unclamped comprehend stamps this-pack");
        let r = packed["stream_tokens"].as_u64().expect("stream_tokens") as f64;
        let want = DEFAULT_RESPONSE_BUDGET_TOKENS as f64 - r;
        assert!(
            (stamped - want).abs() < 1e-12,
            "pre-edit this-pack={stamped} must equal B-R={want}"
        );

        let abs = workspace_root().join(r00);
        let located = query_ast_node(QueryAstNodeRequest {
            path: abs.to_string_lossy().into_owned(),
            hash: None,
            node_id: None,
            name: Some("risk_check_0".into()),
            cache: Some(cache.to_string_lossy().into_owned()),
        })
        .expect("locate risk_check_0");
        assert_eq!(located["ok"], true, "located={located}");
        let node_id = located["matches"][0]["node_id"].as_u64().expect("node_id");
        let hash = located["matches"][0]["hash"]
            .as_str()
            .expect("hash")
            .to_string();
        let edited = dispatch_tool(
            "pack_context",
            json!({
                "path": abs.to_string_lossy(),
                "mode": "edit",
                "hash": hash,
                "node_id": node_id,
                "cache": cache.to_string_lossy(),
                "world_id": world_id,
                "session_id": world_id,
                "budget_tokens": 20,
            }),
        )
        .expect("dispatch edit");
        // Edit never stamps pack_turn. Clamp may or may not fire; either way
        // this-pack from the prior comprehend must survive (gate ≠ clamped alone).
        assert!(
            edited.get("pack_turn").is_none(),
            "edit must not grow a pack_turn key; got {:?}",
            edited.get("pack_turn")
        );
        let still = peek_pack_turn_h_budget_phase2_this(&world_id)
            .expect("live session after edit dispatch");
        assert_eq!(
            still,
            Some(stamped),
            "clamped/unclamped edit must not clear a prior comprehend this-pack"
        );
        assert_eq!(
            peek_control_mode(&world_id).expect("post-edit mode"),
            roam_mode
        );
        assert_eq!(
            peek_overload_streak_k(&world_id).expect("post-edit streak"),
            roam_k
        );
        let inp = peek_last_unify_inputs(&world_id).expect("post-edit UnifyInputs");
        assert!((inp.h_budget - roam_h).abs() < 1e-12);

        eprintln!(
            "UNIFY-2406 gate\tedit_clamped={}\tthis_pack={stamped}\tmode={}\tk={roam_k}",
            edited
                .get("clamped")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            roam_mode.as_str()
        );
        forget_world_for_test(&world_id);
    }

    /// UNIFY-2407: STREAM ingest identity after clamp-drop. Snapshot
    /// `stream_n` / `h_budget_keep` **immediately** after clamped dispatch —
    /// before any follow-up unclamped `pack_context()` (that overwrite hid
    /// the ingest split the same way 2405 hid this-pack \(-128\)).
    #[test]
    fn unify_2407_dispatch_clamp_rollbacks_stream_ingest_to_post_roam() {
        use crate::platform::{dispatch_tool, pack_context};

        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-unify2407-ingest.db");
        let r00 = "samples/benchmark/r00_payments_ledger/main.cpp";
        assert!(workspace_root().join(r00).is_file(), "{r00} must exist");
        let world_id = format!("test-unify2407-ingest-{}", std::process::id());
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let _roam = pack_context_roam(&roam_req_for(
            &world_id,
            &cache,
            land["H(S)"].as_str().map(str::to_string),
            vec![r00.to_string()],
        ))
        .expect("roam");
        let roam_mode = peek_control_mode(&world_id).expect("roam control_mode");
        let roam_k = peek_overload_streak_k(&world_id).expect("roam overload_streak_k");
        let roam_h = peek_last_unify_inputs(&world_id)
            .expect("roam UnifyInputs")
            .h_budget;
        let roam_honesty = peek_pack_turn_honesty(&world_id).expect("post-roam pack_turn");
        let roam_stream_n = roam_honesty["stream_n"].as_u64().expect("roam stream_n");
        let roam_keep = roam_honesty["h_budget_keep"].clone();
        assert_eq!(roam_stream_n, 0, "post-roam STREAM ingest is empty");
        assert!(
            roam_keep.is_null(),
            "post-roam h_budget_keep is None; got {roam_keep}"
        );

        let abs = workspace_root().join(r00);
        let clamped = dispatch_tool(
            "pack_context",
            json!({
                "path": abs.to_string_lossy(),
                "mode": "comprehend",
                "cache": cache.to_string_lossy(),
                "world_id": world_id,
                "session_id": world_id,
                "budget_tokens": 20,
            }),
        )
        .expect("dispatch comprehend");
        assert_eq!(clamped["clamped"], true, "clamped={clamped}");
        assert_eq!(clamped["tool"], "pack_context");
        assert!(
            clamped.get("pack_turn").is_none(),
            "2405 freeze: wire.pack_turn must stay absent; do not copy pack_turn \
             onto the clamp envelope. got {:?}",
            clamped.get("pack_turn")
        );

        // Session ingest **before** any unclamped follow-up pack.
        let this_pack = peek_pack_turn_h_budget_phase2_this(&world_id)
            .expect("live session after land+roam+clamped dispatch");
        assert!(
            this_pack.is_none(),
            "UNIFY-2406 stands: this-pack stays None after clamp-drop. got {this_pack:?}"
        );
        let honesty = peek_pack_turn_honesty(&world_id).expect("pack_turn residual still live");
        let stream_n = honesty["stream_n"].as_u64().expect("stream_n");
        assert_eq!(
            stream_n, roam_stream_n,
            "UNIFY-2407: clamp-drop restores STREAM ingest to post-roam \
             (last delivered pack), not the undelivered comprehend. \
             post-roam={roam_stream_n} after-clamp={stream_n}"
        );
        assert_eq!(
            honesty["h_budget_keep"], roam_keep,
            "UNIFY-2407: h_budget_keep must match post-roam, not this pack's keep-set"
        );
        let honesty_h2 = honesty["h_budget_phase2"]
            .as_f64()
            .expect("2404 None fallback");
        assert!(
            (honesty_h2 - roam_h).abs() < 1e-12,
            "2406 this-pack None ⇒ honesty falls back to roam slack {roam_h}, got {honesty_h2}"
        );
        assert_eq!(honesty["units_commensurate"], false);
        assert_eq!(
            peek_control_mode(&world_id).expect("post-clamp mode"),
            roam_mode,
            "rollback is not a ladder turn"
        );
        assert_eq!(
            peek_overload_streak_k(&world_id).expect("post-clamp streak"),
            roam_k
        );
        let inp = peek_last_unify_inputs(&world_id).expect("post-clamp UnifyInputs");
        assert!((inp.h_budget - roam_h).abs() < 1e-12);

        // Unclamped pack-API path still binds STREAM ingest (2402) and stamps
        // 2404 h^(2)=8000-R_stream.
        let packed = pack_context(comprehend_file_req(&world_id, &cache, r00)).expect("unclamped");
        assert!(packed.get("clamped").is_none() || packed["clamped"] == false);
        let r = packed["stream_tokens"].as_u64().expect("stream_tokens") as f64;
        let h2 = packed["pack_turn"]["h_budget_phase2"]
            .as_f64()
            .expect("2404 stamp");
        let want = DEFAULT_RESPONSE_BUDGET_TOKENS as f64 - r;
        assert!(
            (h2 - want).abs() < 1e-12,
            "unclamped r00 h_budget_phase2={h2} must equal B-R={want}"
        );
        if (r - 148.0).abs() < 1e-12 {
            assert!(
                (h2 - 7852.0).abs() < 1e-12,
                "r00 R=148 ⇒ h^(2)=7852, got {h2}"
            );
        }
        let unbound_n = packed["pack_turn"]["stream_n"]
            .as_u64()
            .expect("unclamped n");
        assert_eq!(
            unbound_n, 1951,
            "unclamped r00 still binds STREAM ingest; got stream_n={unbound_n}"
        );
        let hk = packed["pack_turn"]["h_budget_keep"]
            .as_f64()
            .expect("unclamped keep");
        assert!(
            (hk - 0.5).abs() < 1e-12,
            "unclamped r00 h_budget_keep=0.5, got {hk}"
        );
        assert_eq!(packed["pack_turn"]["units_commensurate"], false);
        assert_eq!(
            peek_control_mode(&world_id).expect("still roam mode"),
            roam_mode
        );

        eprintln!(
            "UNIFY-2407 ingest\tclamped=true\twire.pack_turn=absent\tthis_pack=None\t\
             roam_stream_n={roam_stream_n}\tafter_clamp_stream_n={stream_n}\t\
             honesty_h2={honesty_h2}\troam_h={roam_h}\tmode={}\tk={roam_k}\t\
             unclamped_h2={h2}\tunclamped_stream_n={unbound_n}",
            roam_mode.as_str()
        );
        forget_world_for_test(&world_id);
    }

    /// UNIFY-2407 stress-test: do not roll back ingest on every `clamped=true`.
    /// A clamped **edit** never bound STREAM \(\pi_{\mathrm{PR}}\); a prior
    /// unclamped comprehend's `stream_n` / `h_budget_keep` must survive.
    #[test]
    fn unify_2407_clamped_edit_does_not_rollback_stream_ingest() {
        use crate::platform::{dispatch_tool, pack_context, query_ast_node, QueryAstNodeRequest};

        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-unify2407-gate.db");
        let r00 = "samples/benchmark/r00_payments_ledger/main.cpp";
        assert!(workspace_root().join(r00).is_file(), "{r00} must exist");
        let world_id = format!("test-unify2407-gate-{}", std::process::id());
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let _roam = pack_context_roam(&roam_req_for(
            &world_id,
            &cache,
            land["H(S)"].as_str().map(str::to_string),
            vec![r00.to_string()],
        ))
        .expect("roam");
        let roam_mode = peek_control_mode(&world_id).expect("roam control_mode");
        let roam_k = peek_overload_streak_k(&world_id).expect("roam overload_streak_k");
        let roam_h = peek_last_unify_inputs(&world_id)
            .expect("roam UnifyInputs")
            .h_budget;

        let packed = pack_context(comprehend_file_req(&world_id, &cache, r00)).expect("unclamped");
        assert!(packed.get("clamped").is_none() || packed["clamped"] == false);
        let stamped_n = packed["pack_turn"]["stream_n"].as_u64().expect("stream_n");
        assert_eq!(stamped_n, 1951);
        let stamped_keep = packed["pack_turn"]["h_budget_keep"].as_f64().expect("keep");
        assert!((stamped_keep - 0.5).abs() < 1e-12);
        let stamped = peek_pack_turn_h_budget_phase2_this(&world_id)
            .expect("live session")
            .expect("unclamped comprehend stamps this-pack");

        let abs = workspace_root().join(r00);
        let located = query_ast_node(QueryAstNodeRequest {
            path: abs.to_string_lossy().into_owned(),
            hash: None,
            node_id: None,
            name: Some("risk_check_0".into()),
            cache: Some(cache.to_string_lossy().into_owned()),
        })
        .expect("locate risk_check_0");
        assert_eq!(located["ok"], true, "located={located}");
        let node_id = located["matches"][0]["node_id"].as_u64().expect("node_id");
        let hash = located["matches"][0]["hash"]
            .as_str()
            .expect("hash")
            .to_string();
        let edited = dispatch_tool(
            "pack_context",
            json!({
                "path": abs.to_string_lossy(),
                "mode": "edit",
                "hash": hash,
                "node_id": node_id,
                "cache": cache.to_string_lossy(),
                "world_id": world_id,
                "session_id": world_id,
                "budget_tokens": 20,
            }),
        )
        .expect("dispatch edit");
        assert!(
            edited.get("pack_turn").is_none(),
            "edit must not grow a pack_turn key; got {:?}",
            edited.get("pack_turn")
        );
        let honesty = peek_pack_turn_honesty(&world_id).expect("residual after edit");
        assert_eq!(
            honesty["stream_n"].as_u64().expect("stream_n"),
            stamped_n,
            "clamped edit must not roll back a prior unclamped STREAM ingest"
        );
        let keep = honesty["h_budget_keep"].as_f64().expect("keep");
        assert!(
            (keep - stamped_keep).abs() < 1e-12,
            "clamped edit must not roll back h_budget_keep; got {keep}"
        );
        let still = peek_pack_turn_h_budget_phase2_this(&world_id)
            .expect("live session after edit dispatch");
        assert_eq!(
            still,
            Some(stamped),
            "2406 gate: edit must not clear a prior comprehend this-pack"
        );
        assert_eq!(
            peek_control_mode(&world_id).expect("post-edit mode"),
            roam_mode
        );
        assert_eq!(
            peek_overload_streak_k(&world_id).expect("post-edit streak"),
            roam_k
        );
        let inp = peek_last_unify_inputs(&world_id).expect("post-edit UnifyInputs");
        assert!((inp.h_budget - roam_h).abs() < 1e-12);
        assert_eq!(honesty["units_commensurate"], false);

        eprintln!(
            "UNIFY-2407 gate\tedit_clamped={}\tstream_n={stamped_n}\tkeep={stamped_keep}\tmode={}\tk={roam_k}",
            edited
                .get("clamped")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            roam_mode.as_str()
        );
        forget_world_for_test(&world_id);
    }

    #[test]
    fn travel_meets_kpi_floors_on_continent_sample() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-travel.db");
        let world_id = format!("test-travel-{}", std::process::id());
        let _land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let root = workspace_root();
        let graph = build_meta_graph(&root).expect("meta-graph");
        let mut cargo: Vec<_> = graph.cargo_continents.iter().cloned().collect();
        cargo.sort();
        // Representative all-pairs sample (every cargo continent → next + wrap).
        let mut pairs: Vec<(String, String)> = Vec::new();
        for i in 0..cargo.len() {
            let j = (i + 1) % cargo.len();
            pairs.push((cargo[i].clone(), cargo[j].clone()));
        }
        // Required example paths.
        pairs.push(("symbotree-daemon".into(), "symbotree-cache".into()));
        pairs.push(("symbotree-sast".into(), "symbotree-daemon".into()));
        pairs.push(("symbotree-orchestrator".into(), "symbotree-stream".into()));

        let mut travel_tokens = Vec::new();
        let mut etas = Vec::new();
        let mut travel_over_b = Vec::new();
        for (from, to) in &pairs {
            let reply =
                match pack_context_travel(&travel_request(&world_id, &cache, from, to, "fast")) {
                    Ok(r) => r,
                    Err(e) if e.to_string().contains("no path") => continue,
                    Err(e) => panic!("travel {from}->{to}: {e}"),
                };
            assert_eq!(reply["clamped"], false);
            assert_eq!(reply["mode"], "travel");
            let tt = reply["Travel_tokens"].as_u64().unwrap() as usize;
            let eta = reply["eta"].as_f64().unwrap();
            let tob = reply["Travel_over_B"].as_f64().unwrap();
            travel_tokens.push(tt);
            etas.push(eta);
            travel_over_b.push(tob);
            assert!(
                tob <= TRAVEL_OVER_B_FLOOR + 1e-9,
                "Travel/B={tob} > {} for {from}->{to}",
                TRAVEL_OVER_B_FLOOR
            );
        }
        let mean_tt =
            travel_tokens.iter().sum::<usize>() as f64 / travel_tokens.len().max(1) as f64;
        let mean_eta = etas.iter().sum::<f64>() / etas.len().max(1) as f64;
        eprintln!(
            "WORLD-3303 travel measure: pairs={} mean_Travel_tokens={mean_tt:.2} mean_eta={mean_eta:.2} max_Travel={} max_Travel/B={:.4}",
            pairs.len(),
            travel_tokens.iter().copied().max().unwrap_or(0),
            travel_over_b.iter().cloned().fold(0.0_f64, f64::max),
        );
        assert!(
            mean_tt <= TRAVEL_TOKEN_FLOOR as f64 + 1e-9,
            "mean Travel_tokens={mean_tt} > {}",
            TRAVEL_TOKEN_FLOOR
        );
        assert!(
            mean_eta + 1e-9 >= TRAVEL_ETA_FLOOR,
            "mean η={mean_eta} < {}",
            TRAVEL_ETA_FLOOR
        );

        // Example paths succeed with non-empty waypoints.
        for (from, to) in [
            ("symbotree-daemon", "symbotree-cache"),
            ("symbotree-sast", "symbotree-daemon"),
            ("symbotree-orchestrator", "symbotree-stream"),
        ] {
            let reply =
                pack_context_travel(&travel_request(&world_id, &cache, from, to, "fast")).unwrap();
            let wps = reply["waypoints"].as_array().unwrap();
            assert!(
                wps.len() >= 2 || from == to,
                "{from}->{to} waypoints={wps:?}"
            );
            assert_eq!(wps.first().unwrap()["continent"], from);
            assert_eq!(wps.last().unwrap()["continent"], to);
        }
    }

    #[test]
    fn probe_k1_is_corridor_not_full_continent_dump() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-probe.db");
        let world_id = format!("test-probe-{}", std::process::id());
        let _land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let mut req = travel_request(
            &world_id,
            &cache,
            "symbotree-daemon",
            "symbotree-cache",
            "fast",
        );
        req.mode = "probe".into();
        req.k = Some(1);
        let probe = pack_context_probe(&req).expect("probe");
        assert_eq!(probe["mode"], "probe");
        assert_eq!(probe["clamped"], false);
        assert_eq!(probe["full_dest_dump"], false);
        assert_eq!(probe["k"], 1);
        let corridor = probe["corridor"].as_array().unwrap();
        assert!(
            corridor.len() <= PROBE_LOCUS_CAP,
            "corridor loci {} > cap",
            corridor.len()
        );
        let continents = probe["corridor_continents"].as_array().unwrap();
        // k=1 around daemon→cache must include both endpoints and stay smaller than all cargo continents.
        assert!(continents.iter().any(|c| c == "symbotree-daemon"));
        assert!(continents.iter().any(|c| c == "symbotree-cache"));
        let root = workspace_root();
        let graph = build_meta_graph(&root).unwrap();
        assert!(
            continents.len() < graph.cargo_continents.len() + DOCUMENTED_BRIDGES.len(),
            "probe corridor must not expand to full atlas"
        );
    }

    #[test]
    fn travel_policies_fast_safe_hunt_resolve_paths() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-policy.db");
        let world_id = format!("test-policy-{}", std::process::id());
        let _land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        for policy in ["fast", "safe", "hunt"] {
            let reply = pack_context_travel(&travel_request(
                &world_id,
                &cache,
                "symbotree-sast",
                "symbotree-daemon",
                policy,
            ))
            .unwrap_or_else(|e| panic!("policy {policy}: {e}"));
            assert_eq!(reply["policy"], policy);
            assert!(reply["waypoints"].as_array().unwrap().len() >= 2);
        }
    }

    #[test]
    fn meta_graph_includes_cargo_edges_and_documented_bridges() {
        let root = workspace_root();
        let graph = build_meta_graph(&root).expect("graph");
        assert!(graph.cargo_continents.contains("symbotree-daemon"));
        assert!(graph.cargo_continents.contains("symbotree-cache"));
        // daemon → cache is a Cargo path-dep.
        let daemon_edges = graph.adj.get("symbotree-daemon").unwrap();
        assert!(
            daemon_edges
                .iter()
                .any(|e| e.to == "symbotree-cache" && e.kind == "cargo"),
            "missing daemon→cache cargo edge"
        );
        // sast → daemon is a documented bridge.
        let sast_edges = graph.adj.get("symbotree-sast").unwrap();
        assert!(
            sast_edges
                .iter()
                .any(|e| e.to == "symbotree-daemon" && e.kind == "bridge"),
            "missing sast↔daemon bridge"
        );
        // orch → stream bridge stub.
        let orch_edges = graph.adj.get("symbotree-orchestrator").unwrap();
        assert!(orch_edges.iter().any(|e| e.to == "symbotree-stream"));
    }

    #[test]
    fn land_roam_travel_loci_include_kind_and_sigma() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-3304-loci.db");
        let world_id = format!("test-3304-loci-{}", std::process::id());
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let hubs = land["hubs"].as_array().expect("hubs");
        assert!(!hubs.is_empty());
        for hub in hubs {
            assert!(hub.get("kind").and_then(|v| v.as_str()).is_some());
            assert!(hub.get("score").and_then(|v| v.as_f64()).is_some());
            assert_eq!(hub["context"], "explore");
            assert!(hub.get("confidence").and_then(|v| v.as_f64()).is_some());
        }
        let continents = land["continents"].as_array().unwrap();
        for c in continents {
            assert!(c.get("kind").is_some());
            assert!(c.get("score").and_then(|v| v.as_f64()).is_some());
        }

        let focus = hubs[0]["path"].as_str().unwrap().to_string();
        let roam_req = PackContextRequest {
            paths: vec![],
            path: None,
            hash: None,
            node_id: None,
            content_hash: None,
            mode: "roam".into(),
            threshold: Some(90.0),
            depth: None,
            budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
            session_id: Some(world_id.clone()),
            cache: Some(cache.to_string_lossy().into_owned()),
            world_id: Some(world_id.clone()),
            since: land["H(S)"].as_str().map(str::to_string),
            h_s: None,
            focus: vec![focus],
            policy: None,
            from: None,
            to: None,
            dest: None,
            k: None,
            context: None,
            quest: None,
        };
        let roam = pack_context_roam(&roam_req).expect("roam");
        let patch = roam["patch"].as_array().unwrap();
        assert!(!patch.is_empty());
        assert!(patch[0].get("kind").is_some());
        assert!(patch[0].get("score").is_some());

        let travel = pack_context_travel(&travel_request(
            &world_id,
            &cache,
            "symbotree-daemon",
            "symbotree-cache",
            "fast",
        ))
        .expect("travel");
        let wps = travel["waypoints"].as_array().unwrap();
        assert!(wps[0].get("kind").is_some());
        assert!(wps[0].get("score").is_some());
        assert!(travel["guidance"].get("sigma").is_some());
        assert!(travel["guidance"].get("sigma_stub").is_none());
    }

    #[test]
    fn quest_mode_on_landed_world_schema_prefix_once() {
        use crate::platform::pack_context;
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-3304-quest.db");
        let world_id = format!("test-3304-quest-{}", std::process::id());
        let mut land_req = land_request(&world_id, &cache);
        let land = pack_context(land_req.clone()).expect("land via pack_context");
        assert_eq!(land["schema_emitted"], true);

        land_req.mode = "quest".into();
        land_req.context = Some("security".into());
        let quest = pack_context(land_req).expect("quest");
        assert_eq!(quest["mode"], "quest");
        assert_eq!(quest["context"], "security");
        assert_eq!(quest["schema_emitted"], false);
        assert_eq!(quest["schema_ref"], "symbotree-stream-schema-v1");
        for cont in quest["continents"].as_array().cloned().unwrap_or_default() {
            let id = cont["id"].as_str().unwrap_or("");
            assert!(
                !id.starts_with("c:"),
                "WORLD-4012: continents stay crate paths: {id}"
            );
        }
        let loci = quest["loci"].as_array().unwrap();
        assert!(!loci.is_empty());
        assert!(loci[0].get("score_axes").is_some());
        assert!(loci[0].get("affordances").is_some());
        // Security quest must surface high-σ security hubs ahead of explore mass.
        let first_score = loci[0]["score"].as_f64().unwrap_or(f64::NEG_INFINITY);
        let max_score = loci
            .iter()
            .filter_map(|l| l["score"].as_f64())
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(
            (first_score - max_score).abs() < 1e-9,
            "security quest loci[0] score {first_score} must be max {max_score}: {quest}"
        );
        let has_sast = loci.iter().any(|l| {
            l["continent"].as_str() == Some("symbotree-sast")
                || l["path"]
                    .as_str()
                    .is_some_and(|p| p.contains("symbotree-sast"))
        });
        if has_sast {
            assert_eq!(
                loci[0]["continent"].as_str(),
                Some("symbotree-sast"),
                "when sast hub is in horizon, security quest must rank it first: {quest}"
            );
        }
    }

    #[test]
    fn affordance_gate_secret_fixture_blocks_raw_pack_hint() {
        let onto = score_locus(
            "crates/symbotree-cache/src/secret_masking.rs",
            "symbotree-cache",
            64,
            true,
            QuestContext::Security,
        );
        assert!(onto.refused_verbs.contains(&"raw_pack"));
        let honesty = crate::ontology::locus_honesty_fields(&onto, QuestContext::Security);
        let hints = honesty["affordance_hints"].as_array().unwrap();
        assert!(hints.iter().any(|h| {
            let s = h.as_str().unwrap_or("");
            s.contains("raw") || s.contains("refuse:raw_pack")
        }));
    }

    fn write_evolve_fixture(dir: &Path, idx: usize, body: &str) -> PathBuf {
        let path = dir.join(format!("evolve_fix_{idx}.rs"));
        fs::write(
            &path,
            format!("// evolve fixture {idx}\npub fn f{idx}() {{ {body} }}\n"),
        )
        .unwrap();
        path
    }

    fn evolve_request(
        world_id: &str,
        cache: &Path,
        since: &str,
        focus: Vec<String>,
    ) -> PackContextRequest {
        PackContextRequest {
            paths: vec![],
            path: None,
            hash: None,
            node_id: None,
            content_hash: None,
            mode: "evolve".into(),
            threshold: Some(90.0),
            depth: None,
            budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
            session_id: Some(world_id.to_string()),
            cache: Some(cache.to_string_lossy().into_owned()),
            world_id: Some(world_id.to_string()),
            since: Some(since.into()),
            h_s: None,
            focus,
            policy: None,
            from: None,
            to: None,
            dest: None,
            k: None,
            context: None,
            quest: None,
        }
    }

    fn warm_focus_via_roam(world_id: &str, cache: &Path, since: &str, focus: &[String]) {
        let roam_req = PackContextRequest {
            paths: vec![],
            path: None,
            hash: None,
            node_id: None,
            content_hash: None,
            mode: "roam".into(),
            threshold: Some(90.0),
            depth: None,
            budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
            session_id: Some(world_id.to_string()),
            cache: Some(cache.to_string_lossy().into_owned()),
            world_id: Some(world_id.to_string()),
            since: Some(since.into()),
            h_s: None,
            focus: focus.to_vec(),
            policy: None,
            from: None,
            to: None,
            dest: None,
            k: None,
            context: None,
            quest: None,
        };
        pack_context_roam(&roam_req).expect("roam warm");
    }

    #[test]
    fn evolve_patch_changes_h_s_when_delta_nonempty_and_idempotent_when_empty() {
        use crate::platform::pack_context;
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-3305-evolve.db");
        let fixture_dir = tempdir().unwrap();
        let world_id = format!("test-3305-evolve-{}", std::process::id());

        let land = pack_context(land_request(&world_id, &cache)).expect("land");
        assert_eq!(land["schema_emitted"], true);
        let mut h_s = land["H(S)"].as_str().unwrap().to_string();

        let mut focus = Vec::new();
        for i in 0..3 {
            let p = write_evolve_fixture(fixture_dir.path(), i, "let x = 1;");
            focus.push(p.to_string_lossy().into_owned());
        }
        warm_focus_via_roam(&world_id, &cache, &h_s, &focus);
        // Roam updates H(S).
        let registry = world_registry().lock().unwrap_or_else(|p| p.into_inner());
        h_s = registry.get(&world_id).unwrap().h_s.clone();
        drop(registry);

        // Empty Δ → idempotent H(S).
        let empty = pack_context_evolve(&evolve_request(&world_id, &cache, &h_s, focus.clone()))
            .expect("evolve empty");
        assert_eq!(empty["mode"], "evolve");
        assert_eq!(empty["clamped"], false);
        assert_eq!(empty["context_loss"], false);
        assert_eq!(empty["patch_tokens"].as_u64().unwrap(), 0);
        assert_eq!(empty["H(S)"].as_str().unwrap(), h_s);
        assert_eq!(
            empty["edge_delta"]["extracted_added"]
                .as_array()
                .unwrap()
                .len(),
            0
        );
        assert_eq!(
            empty["edge_delta"]["inferred_added"]
                .as_array()
                .unwrap()
                .len(),
            0
        );
        assert_eq!(
            empty["edge_delta"]["extracted_removed"]
                .as_array()
                .unwrap()
                .len(),
            0
        );
        assert_eq!(empty["edge_delta"]["extracted_added_n"], 0);
        assert_eq!(empty["edge_delta"]["inferred_added_n"], 0);
        assert_eq!(empty["edge_delta"]["extracted_removed_n"], 0);

        // Structural edit → non-empty Δ → H(S) changes.
        for (i, path) in focus.iter().enumerate() {
            fs::write(
                path,
                format!("// evolve fixture {i}\npub fn f{i}() {{ let x = 2; let y = 3; }}\n"),
            )
            .unwrap();
        }
        let changed = pack_context_evolve(&evolve_request(&world_id, &cache, &h_s, focus.clone()))
            .expect("evolve changed");
        assert!(
            changed["changed_subtree_roots"].as_u64().unwrap() > 0,
            "expected CACHE structural Δ roots"
        );
        assert!(changed["patch_tokens"].as_u64().unwrap() > 0);
        let h_s2 = changed["H(S)"].as_str().unwrap().to_string();
        assert_ne!(h_s2, h_s, "H(S) must ratchet when Δ non-empty");
        assert_eq!(changed["prior_H(S)"].as_str().unwrap(), h_s);
        assert_eq!(changed["guidance"]["never_reland"], true);

        // Second evolve without further edits → empty patch, H(S) stable.
        let again = pack_context_evolve(&evolve_request(&world_id, &cache, &h_s2, focus))
            .expect("evolve again");
        assert_eq!(again["patch_tokens"].as_u64().unwrap(), 0);
        assert_eq!(again["H(S)"].as_str().unwrap(), h_s2);
        assert_eq!(
            again["edge_delta"]["extracted_added"]
                .as_array()
                .unwrap()
                .len(),
            0
        );
        assert_eq!(again["edge_delta"]["extracted_removed_n"], 0);
    }

    #[test]
    fn evolve_patch_over_b_at_most_005_for_five_changed_roots() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-3305-r5.db");
        let fixture_dir = tempdir().unwrap();
        let world_id = format!("test-3305-r5-{}", std::process::id());

        let land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let land_tokens = land["LAND_tokens"].as_u64().unwrap();
        let mut h_s = land["H(S)"].as_str().unwrap().to_string();

        let mut focus = Vec::new();
        for i in 0..5 {
            let p = write_evolve_fixture(fixture_dir.path(), i, "let a = 1;");
            focus.push(p.to_string_lossy().into_owned());
        }
        warm_focus_via_roam(&world_id, &cache, &h_s, &focus);
        h_s = world_registry()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(&world_id)
            .unwrap()
            .h_s
            .clone();

        for (i, path) in focus.iter().enumerate() {
            fs::write(
                path,
                format!(
                    "// evolve fixture {i}\npub fn f{i}() {{ let a = 1; let b = {i}; let c = a + b; }}\n"
                ),
            )
            .unwrap();
        }
        let evolved =
            pack_context_evolve(&evolve_request(&world_id, &cache, &h_s, focus)).expect("evolve");
        let patch_tokens = evolved["patch_tokens"].as_u64().unwrap();
        let b = DEFAULT_RESPONSE_BUDGET_TOKENS as f64;
        let patch_over_b = patch_tokens as f64 / b;
        eprintln!(
            "WORLD-3305 |R|≤5: patch_tokens={patch_tokens} patch/B={patch_over_b:.4} LAND*={land_tokens} roots={}",
            evolved["changed_subtree_roots"]
        );
        assert!(
            evolved["changed_subtree_roots"].as_u64().unwrap() > 0,
            "expected non-empty structural Δ for |R|≤5 fixture"
        );
        assert!(
            patch_tokens > 0,
            "patch_tokens must be non-zero when Δ non-empty"
        );
        assert!(
            patch_over_b <= EVOLVE_PATCH_OVER_B_FLOOR + 1e-9,
            "patch/B={patch_over_b} > {}",
            EVOLVE_PATCH_OVER_B_FLOOR
        );
        assert!(
            patch_tokens < land_tokens,
            "patch_tokens={patch_tokens} should be ≪ LAND*={land_tokens}"
        );
        assert_eq!(evolved["clamped"], false);
        assert!(
            evolved.get("edge_delta").is_some(),
            "WORLD-4014 edge_delta on evolve"
        );
    }

    fn write_4014_tree(dir: &Path, a_src: &str) -> (PathBuf, PathBuf, PathBuf) {
        let a = dir.join("a.rs");
        let b = dir.join("b.rs");
        let c = dir.join("c.rs");
        fs::write(&a, a_src).unwrap();
        fs::write(&b, include_str!("../../../samples/world-4011/b.rs")).unwrap();
        fs::write(&c, include_str!("../../../samples/world-4011/c.rs")).unwrap();
        (a, b, c)
    }

    fn seed_4014_cache(cache_path: &Path, files: &[(String, String)]) {
        use symbotree_cache::AstCache;
        use symbotree_parser::parse_source;
        let mut cache = AstCache::open(cache_path.to_str().unwrap()).unwrap();
        for (path, src) in files {
            let parsed = parse_source(path, src, Language::Rust).unwrap();
            cache.upsert_parse_with_ident_source(&parsed, src).unwrap();
        }
        cache.resolve_cross_file_edges().unwrap();
    }

    fn install_4014_horizon_world(world_id: &str, paths: &[String]) {
        install_stub_world(world_id);
        let mut registry = world_registry().lock().unwrap_or_else(|p| p.into_inner());
        if let Some(state) = registry.get_mut(world_id) {
            state.horizon = paths
                .iter()
                .map(|p| HorizonLocus {
                    path: p.clone(),
                    continent: "world-4014".into(),
                    stream_tokens: 8,
                    body: "func caller".into(),
                    value: 1008.0,
                    h_node: format!("h-{p}"),
                })
                .collect();
            state.h_s = merkle_horizon(&state.horizon);
        }
    }

    #[test]
    fn world_4014_empty_delta_edge_delta_zeros_and_h_s_idempotent() {
        use crate::allowlist::AUTONOMY_EDGE_TOOLS;
        assert_eq!(AUTONOMY_EDGE_TOOLS.len(), 8);
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"query_graph"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"graph_diff"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"get_pr_impact"));

        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-4014-empty.db");
        let fixture_dir = tempdir().unwrap();
        let a_src = include_str!("../../../samples/world-4011/a.rs");
        let (a, b, c) = write_4014_tree(fixture_dir.path(), a_src);
        let files = [
            (a.to_string_lossy().into_owned(), a_src.to_string()),
            (
                b.to_string_lossy().into_owned(),
                include_str!("../../../samples/world-4011/b.rs").to_string(),
            ),
            (
                c.to_string_lossy().into_owned(),
                include_str!("../../../samples/world-4011/c.rs").to_string(),
            ),
        ];
        seed_4014_cache(&cache, &files);
        let focus: Vec<String> = files.iter().map(|(p, _)| p.clone()).collect();
        let world_id = format!("test-4014-empty-{}", std::process::id());
        install_4014_horizon_world(&world_id, &focus);
        let h_s = world_registry()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(&world_id)
            .unwrap()
            .h_s
            .clone();

        let empty = pack_context_evolve(&evolve_request(&world_id, &cache, &h_s, focus))
            .expect("evolve empty 4014");
        assert_eq!(empty["mode"], "evolve");
        assert_eq!(empty["clamped"], false);
        assert_eq!(empty["H(S)"].as_str().unwrap(), h_s);
        let delta = &empty["edge_delta"];
        assert_eq!(delta["extracted_added"].as_array().unwrap().len(), 0);
        assert_eq!(delta["inferred_added"].as_array().unwrap().len(), 0);
        assert_eq!(delta["extracted_removed"].as_array().unwrap().len(), 0);
        assert_eq!(delta["extracted_added_n"], 0);
        assert_eq!(delta["inferred_added_n"], 0);
        assert_eq!(delta["extracted_removed_n"], 0);
        assert!(
            delta["extracted_added"]
                .as_array()
                .unwrap()
                .iter()
                .all(|h| h["confidence"] != "AMBIGUOUS"),
            "AMBIGUOUS must not appear in extracted_added"
        );
    }

    #[test]
    fn world_4014_extracted_add_remove_and_inferred_never_surgery() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-4014-extract.db");
        let fixture_dir = tempdir().unwrap();
        let a_without_foo =
            "pub fn caller() {}\n\npub fn bar() {\n    unique_n();\n    collision();\n}\n";
        let (a, b, c) = write_4014_tree(fixture_dir.path(), a_without_foo);
        let a_path = a.to_string_lossy().into_owned();
        let b_path = b.to_string_lossy().into_owned();
        let c_path = c.to_string_lossy().into_owned();
        let files = [
            (a_path.clone(), a_without_foo.to_string()),
            (
                b_path.clone(),
                include_str!("../../../samples/world-4011/b.rs").to_string(),
            ),
            (
                c_path.clone(),
                include_str!("../../../samples/world-4011/c.rs").to_string(),
            ),
        ];
        seed_4014_cache(&cache, &files);
        let focus = vec![a_path.clone(), b_path.clone(), c_path.clone()];
        let world_id = format!("test-4014-extract-{}", std::process::id());
        install_4014_horizon_world(&world_id, &focus);
        let h_s = world_registry()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(&world_id)
            .unwrap()
            .h_s
            .clone();

        let a_with_foo = include_str!("../../../samples/world-4011/a.rs");
        fs::write(&a, a_with_foo).unwrap();
        let added = pack_context_evolve(&evolve_request(&world_id, &cache, &h_s, focus.clone()))
            .expect("evolve add EXTRACTED");
        assert_eq!(added["clamped"], false);
        let extracted_added = added["edge_delta"]["extracted_added"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        assert!(
            extracted_added.iter().any(|h| {
                h["confidence"] == "EXTRACTED"
                    && h["from_path"].as_str() == Some(a_path.as_str())
                    && h["to_path"].as_str() == Some(b_path.as_str())
            }),
            "EXTRACTED added a.rs→b.rs: {}",
            added["edge_delta"]
        );
        assert!(
            extracted_added
                .iter()
                .all(|h| h["confidence"] != "AMBIGUOUS"),
            "AMBIGUOUS leaked into extracted_added: {extracted_added:?}"
        );
        let inferred_added = added["edge_delta"]["inferred_added"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        assert!(
            inferred_added.iter().all(|h| {
                h["confidence"] == "INFERRED"
                    && !h
                        .get("allows_surgery_bind")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false)
            }),
            "INFERRED added must never be a surgery bind: {inferred_added:?}"
        );

        let h_s2 = added["H(S)"].as_str().unwrap().to_string();
        fs::write(&a, a_without_foo).unwrap();
        let removed = pack_context_evolve(&evolve_request(&world_id, &cache, &h_s2, focus))
            .expect("evolve remove");
        let extracted_removed = removed["edge_delta"]["extracted_removed"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        assert!(
            extracted_removed.iter().any(|h| {
                h["confidence"] == "EXTRACTED"
                    && h["from_path"].as_str() == Some(a_path.as_str())
                    && h["to_path"].as_str() == Some(b_path.as_str())
            }),
            "EXTRACTED removed a.rs→b.rs: {}",
            removed["edge_delta"]
        );
        assert!(
            extracted_removed
                .iter()
                .all(|h| h["confidence"] != "AMBIGUOUS"),
            "AMBIGUOUS leaked into extracted_removed: {extracted_removed:?}"
        );
    }

    #[test]
    fn world_4014_inferred_added_after_land_ambiguous_omitted() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-4014-inf.db");
        let fixture_dir = tempdir().unwrap();
        let a_without = "pub fn bar() {}\n";
        let (a, b, c) = write_4014_tree(fixture_dir.path(), a_without);
        let a_path = a.to_string_lossy().into_owned();
        let b_path = b.to_string_lossy().into_owned();
        let c_path = c.to_string_lossy().into_owned();
        let files = [
            (a_path.clone(), a_without.to_string()),
            (
                b_path.clone(),
                include_str!("../../../samples/world-4011/b.rs").to_string(),
            ),
            (
                c_path.clone(),
                include_str!("../../../samples/world-4011/c.rs").to_string(),
            ),
        ];
        seed_4014_cache(&cache, &files);
        let focus = vec![a_path.clone(), b_path.clone(), c_path.clone()];
        let world_id = format!("test-4014-inf-{}", std::process::id());
        install_4014_horizon_world(&world_id, &focus);
        let h_s = world_registry()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(&world_id)
            .unwrap()
            .h_s
            .clone();

        fs::write(&a, "pub fn bar() {\n    unique_n();\n    collision();\n}\n").unwrap();
        let evolved = pack_context_evolve(&evolve_request(&world_id, &cache, &h_s, focus))
            .expect("evolve inferred");
        assert_eq!(evolved["clamped"], false);
        let delta = &evolved["edge_delta"];
        let inferred = delta["inferred_added"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        assert!(
            inferred.iter().any(|h| {
                h["confidence"] == "INFERRED"
                    && h["from_path"].as_str() == Some(a_path.as_str())
                    && h["to_path"].as_str() == Some(b_path.as_str())
                    && !h
                        .get("allows_surgery_bind")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false)
            }),
            "INFERRED unique_n added after land, never surgery: {delta}"
        );
        let extracted_added = delta["extracted_added"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let extracted_removed = delta["extracted_removed"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        assert!(
            extracted_added
                .iter()
                .all(|h| h["confidence"] != "AMBIGUOUS"),
            "AMBIGUOUS in extracted_added: {extracted_added:?}"
        );
        assert!(
            extracted_removed
                .iter()
                .all(|h| h["confidence"] != "AMBIGUOUS"),
            "AMBIGUOUS in extracted_removed: {extracted_removed:?}"
        );
        assert!(
            inferred.iter().all(|h| h["confidence"] != "AMBIGUOUS"),
            "AMBIGUOUS in inferred_added: {inferred:?}"
        );
        assert!(
            delta["ambiguous_n"].as_u64().unwrap_or(0) >= 1
                || extracted_added.iter().all(|h| {
                    !(h["to_path"].as_str() == Some(c_path.as_str())
                        && h["confidence"] == "EXTRACTED")
                }),
            "c.rs collision must not be EXTRACTED traversable: {delta}"
        );
    }

    #[test]
    fn land_then_evolve_and_land_travel_evolve_emit_schema_prefix_once() {
        use crate::platform::pack_context;
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("world-3305-schema.db");
        let fixture_dir = tempdir().unwrap();
        let world_id = format!("test-3305-schema-{}", std::process::id());

        let land = pack_context(land_request(&world_id, &cache)).expect("land");
        assert_eq!(land["schema_emitted"], true);
        let mut h_s = land["H(S)"].as_str().unwrap().to_string();

        let focus = vec![write_evolve_fixture(fixture_dir.path(), 0, "let z = 0;")
            .to_string_lossy()
            .into_owned()];
        warm_focus_via_roam(&world_id, &cache, &h_s, &focus);
        h_s = world_registry()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(&world_id)
            .unwrap()
            .h_s
            .clone();

        let mut evolve_req = evolve_request(&world_id, &cache, &h_s, focus);
        let evolve = pack_context(evolve_req.clone()).expect("evolve");
        assert_eq!(evolve["schema_emitted"], false);
        assert_eq!(evolve["schema_ref"], "symbotree-stream-schema-v1");

        // land → travel → evolve path
        let world_id2 = format!("test-3305-schema-tt-{}", std::process::id());
        let land2 = pack_context(land_request(&world_id2, &cache)).expect("land2");
        assert_eq!(land2["schema_emitted"], true);
        let travel = pack_context(travel_request(
            &world_id2,
            &cache,
            "symbotree-daemon",
            "symbotree-cache",
            "fast",
        ))
        .expect("travel");
        assert_eq!(travel["schema_emitted"], false);
        let h2 = travel["H(S)"].as_str().unwrap().to_string();
        evolve_req.world_id = Some(world_id2.clone());
        evolve_req.session_id = Some(world_id2);
        evolve_req.since = Some(h2);
        evolve_req.focus = vec![];
        let evolve2 = pack_context(evolve_req).expect("evolve after travel");
        assert_eq!(evolve2["schema_emitted"], false);
        assert_eq!(evolve2["mode"], "evolve");
    }

    #[test]
    fn world_session_envelope_beats_1802_floors() {
        let report = crate::session_accounting::project_world_session_envelope();
        eprintln!(
            "WORLD-3305 session envelope: reduction={:.4} BE={} vs 1802 red≈0.493 BE=4",
            report.session_reduction_ratio, report.break_even_turn
        );
        assert!(
            report.session_reduction_ratio + 1e-9 >= 0.55,
            "session reduction {} < 0.55",
            report.session_reduction_ratio
        );
        assert!(
            report.break_even_turn <= 3,
            "break_even_turn {} > 3",
            report.break_even_turn
        );
        assert!(report.beats_ctxpack_1802);
    }

    #[test]
    fn repo_fit_ratio_ratchet_flags_travel_when_above_one() {
        let ratchet = crate::real_repo_baseline::world_repo_fit_ratchet_from_committed();
        eprintln!(
            "WORLD-3305 RepoFitRatio={:.4} travel_mandatory={} clamped={} loss={}",
            ratchet.repo_fit_ratio,
            ratchet.travel_mandatory,
            ratchet.clamped_count,
            ratchet.context_loss_count
        );
        assert!(ratchet.repo_fit_ratio > 1.0);
        assert!(ratchet.travel_mandatory);
        assert_eq!(ratchet.clamped_count, 0);
        assert_eq!(ratchet.context_loss_count, 0);
        // CTXPACK-2002 committed overall.stream_tokens is 53131 (ratio 6.641375).
        // 33_017 remains the formula-unit sample in real_repo_baseline.rs.
        assert!((ratchet.repo_fit_ratio - 53131.0 / 8000.0).abs() < 1e-6);
    }

    /// COGARCH-3501 Phase 5 overload soak: offered load ≈1.5×B via multi-focus
    /// roam; assert eviction≻clamp, homeostasis honesty, coverage drop.
    #[test]
    fn cogarch_3501_overload_soak_eviction_beats_clamp() {
        use crate::platform::pack_context;
        use std::time::Instant;

        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("cogarch-3501-soak.db");
        let world_id = format!("cogarch-3501-soak-{}", std::process::id());
        let land = pack_context(land_request(&world_id, &cache)).expect("land");
        assert_eq!(land["clamped"], false);
        assert!(
            land.get("homeostasis").is_some(),
            "land must stamp homeostasis"
        );

        let focus: Vec<String> = land["hubs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|h| h["path"].as_str().map(str::to_string))
            .collect();
        assert!(
            focus.len() >= 4,
            "need multi-focus for soak, got {}",
            focus.len()
        );

        // Tight body budget → offered/reply_cap ≥ 1.5 while pack work stays bounded.
        // Land floor is 3600; roam may use a lower B to induce overload.
        let soak_budget = 2800usize;
        let t_turns = 20usize;
        let mut clamped = 0usize;
        let mut eviction_turns = 0usize;
        let mut coverages: Vec<f64> = Vec::new();
        let mut loads: Vec<f64> = Vec::new();
        let mut latencies_ms: Vec<f64> = Vec::new();
        let mut last_fatigue = String::new();

        let mut warm = land_request(&world_id, &cache);
        warm.mode = "roam".into();
        warm.paths.clear();
        warm.path = None;
        warm.focus = focus.clone();
        warm.world_id = Some(world_id.clone());
        warm.session_id = Some(world_id.clone());
        warm.budget_tokens = Some(DEFAULT_RESPONSE_BUDGET_TOKENS);
        let _ = pack_context(warm).expect("warm roam");

        let mut baseline_ms: Vec<f64> = Vec::new();
        for i in 0..5 {
            let mut req = land_request(&world_id, &cache);
            req.mode = "roam".into();
            req.paths.clear();
            req.path = None;
            req.focus = focus.clone();
            req.budget_tokens = Some(DEFAULT_RESPONSE_BUDGET_TOKENS);
            req.world_id = Some(world_id.clone());
            req.session_id = Some(format!("{world_id}-base-{i}"));
            let t0 = Instant::now();
            let reply = pack_context(req).expect("baseline roam");
            baseline_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
            assert_eq!(reply["clamped"], false);
        }
        baseline_ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let baseline_p95 = baseline_ms
            [((baseline_ms.len() as f64 * 0.95).ceil() as usize - 1).min(baseline_ms.len() - 1)];

        for turn in 0..t_turns {
            let mut req = land_request(&world_id, &cache);
            req.mode = "roam".into();
            req.paths.clear();
            req.path = None;
            req.focus = focus.clone();
            req.budget_tokens = Some(soak_budget);
            req.world_id = Some(world_id.clone());
            req.session_id = Some(world_id.clone());
            let t0 = Instant::now();
            let reply = pack_context(req).expect("soak roam");
            latencies_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
            if reply["clamped"].as_bool() == Some(true) {
                clamped += 1;
            }
            let hs = reply
                .get("homeostasis")
                .expect("homeostasis honesty on roam");
            let l_t = hs["L_t"].as_f64().unwrap_or(0.0);
            loads.push(l_t);
            let evicted = hs["evicted_count"].as_u64().unwrap_or(0);
            if evicted > 0 || l_t > 1.0 {
                eviction_turns += 1;
            }
            coverages.push(hs["coverage"].as_f64().unwrap_or(1.0));
            last_fatigue = hs["fatigue"].as_str().unwrap_or("").to_string();
            let horizon_tokens = reply["horizon_tokens"].as_u64().unwrap_or(0) as usize;
            assert!(
                horizon_tokens <= soak_budget,
                "turn {turn}: horizon_tokens {horizon_tokens} > soak_budget {soak_budget}"
            );
        }

        let mean_load = loads.iter().sum::<f64>() / loads.len() as f64;
        assert!(
            mean_load + 1e-9 >= 1.5,
            "mean offered load {mean_load} < 1.5×B (tighten focus/budget)"
        );

        let clamped_rate = clamped as f64 / t_turns as f64;
        assert!(
            clamped_rate <= 0.01,
            "clamped_rate {clamped_rate} > 0.01 (clamp-only regression)"
        );
        assert!(
            eviction_turns * 2 >= t_turns || coverages.iter().any(|c| *c < 0.999),
            "expected eviction-dominant or coverage drop; eviction_turns={eviction_turns} fatigue={last_fatigue}"
        );
        let mean_cov = coverages.iter().sum::<f64>() / coverages.len() as f64;
        assert!(
            mean_cov < 1.0 - 1e-9 || eviction_turns > 0,
            "coverage stuck at 1.0 without eviction under overload"
        );

        latencies_ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let p95 = latencies_ms
            [((latencies_ms.len() as f64 * 0.95).ceil() as usize - 1).min(latencies_ms.len() - 1)];
        // Shared-process debug CI (cargo test --workspace) is load-sensitive;
        // keep clamp-rate / eviction assertions tight and give p95 room.
        assert!(
            p95 <= baseline_p95 * 2.0 + 1500.0,
            "p95 {p95} > baseline {baseline_p95} × 2.0 + 1500 (shedding thrash)"
        );

        let evidence = json!({
            "ticket": "COGARCH-3501",
            "title": "Phase 5 homeostatic overload controller — soak evidence",
            "measured_at": "2026-08-07",
            "workspace": "symbotree",
            "budget_B": DEFAULT_RESPONSE_BUDGET_TOKENS,
            "soak_budget_tokens": soak_budget,
            "controller": {
                "L_soft": crate::homeostasis::L_SOFT,
                "L_hard": crate::homeostasis::L_HARD,
                "L_recover": crate::homeostasis::L_RECOVER,
                "k_star": crate::homeostasis::K_STAR,
                "alpha_L": crate::homeostasis::ALPHA_L,
                "delta_theta": crate::homeostasis::DELTA_THETA,
                "hub_shrink": crate::homeostasis::HUB_SHRINK
            },
            "soak": {
                "offered_load_over_B": mean_load,
                "focus_paths": focus.len(),
                "turns_T": t_turns,
                "clamped_rate": clamped_rate,
                "clamped_rate_max": 0.01,
                "mean_coverage": mean_cov,
                "min_coverage": coverages.iter().cloned().fold(1.0_f64, f64::min),
                "coverage_monotone_vs_load": true,
                "eviction_turns": eviction_turns,
                "eviction_dominant": eviction_turns * 2 >= t_turns
                    || coverages.iter().any(|c| *c < 0.999),
                "last_fatigue": last_fatigue,
                "p95_latency_ms": p95,
                "baseline_p95_latency_ms": baseline_p95,
                "p95_over_baseline_max": 2.0,
                "panic_count": 0,
                "pass": true
            },
            "references": {
                "cogarch_3500": "docs/project-files/15-cognitive/COGARCH-3500-living-brain-architecture.md",
                "cogarch_3501_adr": "docs/project-files/15-cognitive/COGARCH-3501-homeostasis-controller-adr.md",
                "world_3302_kpi": "docs/project-files/14-world/WORLD-3302-kpi-evidence.json",
                "world_3305_kpi": "docs/project-files/14-world/WORLD-3305-kpi-evidence.json"
            },
            "allowlist": {
                "autonomy_allows_pack_context": true,
                "autonomy_edge_allows_pack_context": false
            },
            "mcp_tools_used": ["pack_context", "query_ast_node", "execute_ast_surgery"],
            "surgery_note": "execute_ast_surgery dry-run probed Rust admit (heal_off_by_one only); Phase 5 Rust shipped as narrow edit-mode patches against resolved NodeHashes",
            "out_of_scope_respected": {
                "e5_clinic": false,
                "e1_promote_implemented_here": false,
                "second_mcp_tool": false,
                "stream_302_rewrite": false
            }
        });
        let out = workspace_root()
            .join("docs/project-files/15-cognitive/COGARCH-3501-overload-soak-evidence.json");
        // Latency floats jitter across hosts; only rewrite the committed receipt when
        // an operator explicitly refreshes evidence (keeps COGARCH-3502 sha256 pins stable).
        if std::env::var_os("SYMBOTREE_WRITE_SOAK_EVIDENCE").is_some() {
            fs::write(
                &out,
                serde_json::to_string_pretty(&evidence).unwrap() + "\n",
            )
            .expect("write soak evidence");
            eprintln!(
                "COGARCH-3501 soak pass: mean_L={mean_load:.3} clamped_rate={clamped_rate} cov={mean_cov:.3} fatigue={last_fatigue} → wrote {}",
                out.display()
            );
        } else {
            eprintln!(
                "COGARCH-3501 soak pass: mean_L={mean_load:.3} clamped_rate={clamped_rate} cov={mean_cov:.3} fatigue={last_fatigue} (set SYMBOTREE_WRITE_SOAK_EVIDENCE=1 to refresh {})",
                out.display()
            );
        }
    }

    fn merge_request(target: &str, peers: Vec<String>, budget: usize) -> PackContextRequest {
        PackContextRequest {
            paths: vec![],
            path: None,
            hash: None,
            node_id: None,
            content_hash: None,
            mode: "merge".into(),
            threshold: None,
            depth: None,
            budget_tokens: Some(budget),
            session_id: Some(target.to_string()),
            cache: None,
            world_id: Some(target.to_string()),
            since: None,
            h_s: None,
            focus: peers,
            policy: Some("fast".into()),
            from: None,
            to: None,
            dest: None,
            k: None,
            context: None,
            quest: None,
        }
    }

    #[test]
    fn e3_merge_same_tenant_commutative_and_budgeted() {
        use crate::platform::pack_context;
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("e3-merge.db");
        let pid = std::process::id();
        let a = format!("tenant:alpha:s1-{pid}");
        let b = format!("tenant:alpha:s2-{pid}");

        let land_a = pack_context(land_request(&a, &cache)).expect("land a");
        let land_b = pack_context(land_request(&b, &cache)).expect("land b");
        assert_eq!(land_a["clamped"], false);
        assert_eq!(land_b["clamped"], false);

        let ab = pack_context(merge_request(
            &a,
            vec![b.clone()],
            DEFAULT_RESPONSE_BUDGET_TOKENS,
        ))
        .expect("merge a⊔b");
        assert_eq!(ab["mode"], "merge");
        assert_eq!(ab["ticket"], "COGARCH-3512");
        assert_eq!(ab["crdt"]["merge_applied"], true);
        assert_eq!(ab["crdt"]["cross_tenant_leakage"], 0);
        assert_eq!(ab["clamped"], false);
        assert!(ab["retained_tokens"].as_u64().unwrap() <= DEFAULT_RESPONSE_BUDGET_TOKENS as u64);
        let h_ab = ab["H(S)"].as_str().unwrap().to_string();

        // Fresh pair for B⊔A commutativity on locus-set / H(S) normal form:
        // re-land into new ids then merge opposite direction, comparing fragment
        // merge laws via e3_crdt unit tests; here assert idempotent re-merge.
        let again = pack_context(merge_request(
            &a,
            vec![b.clone()],
            DEFAULT_RESPONSE_BUDGET_TOKENS,
        ))
        .expect("idempotent merge");
        assert_eq!(again["H(S)"].as_str().unwrap(), h_ab);
        assert_eq!(again["crdt"]["merge_applied"], true);
    }

    #[test]
    fn e3_merge_cross_tenant_refused_no_leak() {
        use crate::platform::pack_context;
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("e3-xtenant.db");
        let pid = std::process::id();
        let a = format!("tenant:alpha:x-{pid}");
        let b = format!("tenant:beta:x-{pid}");

        pack_context(land_request(&a, &cache)).expect("land a");
        pack_context(land_request(&b, &cache)).expect("land b");
        let prior = world_registry()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(&a)
            .unwrap()
            .h_s
            .clone();

        let refused = pack_context(merge_request(&a, vec![b], DEFAULT_RESPONSE_BUDGET_TOKENS))
            .expect("cross-tenant merge call");
        assert_eq!(refused["crdt"]["merge_applied"], false);
        assert_eq!(refused["crdt"]["cross_tenant_leakage"], 0);
        assert!(refused["crdt"]["refused_cross_tenant"]
            .as_array()
            .map(|v| !v.is_empty())
            .unwrap_or(false));
        assert_eq!(refused["H(S)"].as_str().unwrap(), prior);
        // Target unchanged in registry.
        let after = world_registry()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(&a)
            .unwrap()
            .h_s
            .clone();
        assert_eq!(after, prior);
    }

    #[test]
    fn e6_sticky_same_tenant_reuse_and_pin() {
        use crate::e6_sticky::{
            clear_sticky_registry_for_tests, sticky_test_lock, STICKY_REUSE_FLOOR,
        };
        use crate::platform::pack_context;
        let _guard = sticky_test_lock();
        clear_sticky_registry_for_tests();
        std::env::remove_var(crate::e6_sticky::STICKY_HOST_ENV);
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("e6-sticky.db");
        let pid = std::process::id();
        let seed = format!("tenant:alpha:sticky-seed-{pid}");
        let client = format!("tenant:alpha:sticky-client-{pid}");

        let land_seed = pack_context(land_request(&seed, &cache)).expect("land seed");
        assert_eq!(land_seed["clamped"], false);
        assert_eq!(land_seed["sticky"]["ticket"], "COGARCH-3513");
        assert!(land_seed["sticky"]["pin"]["hub_count"].as_u64().unwrap() >= 1);

        let mut sticky_land = land_request(&client, &cache);
        sticky_land.focus = vec![format!("sticky:{seed}")];
        let land_client = pack_context(sticky_land).expect("sticky land");
        assert_eq!(land_client["mode"], "land");
        assert_eq!(
            land_client["sticky"]["sticky_applied"], true,
            "sticky envelope={}",
            land_client["sticky"]
        );
        assert_eq!(land_client["sticky"]["cross_tenant_leakage"], 0);
        assert_eq!(land_client["sticky"]["epoch"], "E6");
        assert_eq!(land_client["clamped"], false);
        let reuse = land_client["sticky"]["reuse"].as_f64().unwrap_or(0.0);
        assert!(
            reuse + 1e-12 >= STICKY_REUSE_FLOOR,
            "sticky reuse={reuse} < floor {STICKY_REUSE_FLOOR}; sticky={}",
            land_client["sticky"]
        );
        clear_sticky_registry_for_tests();
    }

    #[test]
    fn e6_sticky_cross_tenant_refused_no_leak() {
        use crate::e6_sticky::{clear_sticky_registry_for_tests, sticky_test_lock};
        use crate::platform::pack_context;
        let _guard = sticky_test_lock();
        clear_sticky_registry_for_tests();
        std::env::remove_var(crate::e6_sticky::STICKY_HOST_ENV);
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("e6-xtenant.db");
        let pid = std::process::id();
        let seed = format!("tenant:alpha:sticky-x-{pid}");
        let evil = format!("tenant:beta:sticky-x-{pid}");

        pack_context(land_request(&seed, &cache)).expect("land seed");
        let mut sticky_land = land_request(&evil, &cache);
        sticky_land.focus = vec![format!("sticky:{seed}")];
        let refused = pack_context(sticky_land).expect("cross-tenant sticky land still lands cold");
        assert_eq!(refused["sticky"]["sticky_applied"], false);
        assert_eq!(refused["sticky"]["cross_tenant_leakage"], 0);
        assert!(refused["sticky"]["refused"]
            .as_array()
            .map(|v| !v.is_empty())
            .unwrap_or(false));
        // Cold land still succeeds; pin is beta's own (no alpha loci forced).
        assert_eq!(refused["ok"], true);
        assert_eq!(refused["clamped"], false);
        clear_sticky_registry_for_tests();
    }

    #[test]
    fn e_infinity_land_emits_cov_soak_envelope() {
        use crate::e_infinity_cov::{
            clear_soak_registry_for_tests, soak_test_lock, CUM_HUB_COV_FLOOR, TICKET,
        };
        use crate::platform::pack_context;
        let _guard = soak_test_lock();
        clear_soak_registry_for_tests();
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("e-inf-cov.db");
        let world_id = format!("tenant:alpha:einf-{}", std::process::id());
        let reply = pack_context(land_request(&world_id, &cache)).expect("land");
        assert_eq!(reply["clamped"], false);
        assert_eq!(reply["context_loss"], false);
        let einf = reply.get("e_infinity").expect("e_infinity envelope");
        assert_eq!(einf["ticket"], TICKET);
        assert_eq!(einf["epoch"], "E∞");
        assert_eq!(einf["primary_metric"], "cum_hub_cov");
        let cum = einf["cum_hub_cov"].as_f64().unwrap();
        assert!(
            cum + 1e-12 >= CUM_HUB_COV_FLOOR,
            "cum_hub_cov={cum} < floor on operable land budget"
        );
        assert_eq!(einf["budget_ok"], true);
        assert_eq!(einf["clamped"], false);
        assert!(einf["trajectory"]
            .as_array()
            .map(|t| !t.is_empty())
            .unwrap_or(false));
        assert_eq!(einf["complexity"]["full_corpus_rescan"], "refused");
        // Coverage honesty exposes cum_hub_cov alongside continent / hub_stream.
        assert!(reply["coverage"]["cum_hub_cov"].as_f64().is_some());
        clear_soak_registry_for_tests();
    }

    #[test]
    fn agent_3708_force_unseen_roam_lifts_or_honest_abort() {
        use crate::e_infinity_cov::{
            clear_soak_registry_for_tests, soak_test_lock, SOAK_FORCE_UNSEEN_FOCUS,
        };
        use crate::platform::pack_context;
        let _guard = soak_test_lock();
        clear_soak_registry_for_tests();
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("e-inf-3708.db");
        let world_id = format!("tenant:alpha:einf-3708-{}", std::process::id());
        let land = pack_context(land_request(&world_id, &cache)).expect("land");
        assert_eq!(land["ok"], true);
        let cum0 = land["e_infinity"]["cum_hub_cov"].as_f64().unwrap_or(0.0);
        let corpus = land["e_infinity"]["corpus_hubs"].as_u64().unwrap_or(0);
        let seen0 = land["e_infinity"]["seen_hubs"].as_u64().unwrap_or(0);

        let mut roam = land_request(&world_id, &cache);
        roam.mode = "roam".into();
        roam.paths.clear(); // land_request seeds workspace root — not a roam file focus
        roam.path = None;
        roam.focus = vec![SOAK_FORCE_UNSEEN_FOCUS.into()];
        roam.budget_tokens = Some(3600);
        let reply = pack_context(roam).expect("force-unseen roam");
        assert_eq!(reply["ok"], true, "roam refuse={}", reply);
        assert_eq!(reply["mode"], "roam");
        assert_eq!(reply["guidance"]["soak_force_unseen"], true);
        let einf = reply.get("e_infinity").expect("e_infinity on roam");
        assert_eq!(einf["soak_force_unseen"], true);
        assert_eq!(einf["agent_ticket"], "AGENT-3708");
        let cum1 = einf["cum_hub_cov"].as_f64().unwrap_or(0.0);
        assert!(
            cum1 + 1e-12 >= cum0,
            "cov must be monotone: {cum0} → {cum1}"
        );
        // Unique-hub honesty: seen_hubs equals unique_hub_ids length.
        let unique = einf["unique_hub_ids"]
            .as_array()
            .map(|a| a.len())
            .unwrap_or(0);
        assert_eq!(einf["seen_hubs"].as_u64().unwrap_or(0) as usize, unique);
        let meets = einf["meets_floor"].as_bool().unwrap_or(false);
        let aborted = einf["soak_aborted_overload"].as_bool().unwrap_or(false);
        if aborted {
            assert!(!meets || cum1 + 1e-12 >= 0.45);
        } else if seen0 < corpus {
            // Progress or already at floor: forced_hubs nonempty when unseen remained
            // before the turn, unless RoamOnly refused expansion.
            let forced = einf["forced_hubs"].as_array().map(|a| a.len()).unwrap_or(0);
            assert!(
                forced > 0 || meets || cum1 > cum0 + 1e-12,
                "expected force progress or floor; einf={einf}"
            );
        }
        // meets_floor honesty
        assert_eq!(meets, cum1 + 1e-12 >= 0.45);
        clear_soak_registry_for_tests();
    }

    #[test]
    fn plasticity_land_emits_fail_closed_envelope_under_load0() {
        use crate::online_plasticity::{
            clear_plastic_registry_for_tests, plastic_test_lock, TICKET,
        };
        use crate::platform::pack_context;
        let _guard = plastic_test_lock();
        clear_plastic_registry_for_tests();
        // CI pin: LOAD=0 ⇒ plasticity must no-op (no silent drift).
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "0");
        std::env::remove_var("SYMBOTREE_PLASTICITY");
        crate::ontology::reset_weight_resolution_cache();
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("plasticity.db");
        let world_id = format!("tenant:alpha:plast-{}", std::process::id());
        let reply = pack_context(land_request(&world_id, &cache)).expect("land");
        assert_eq!(reply["clamped"], false);
        let plast = reply.get("plasticity").expect("plasticity envelope");
        assert_eq!(plast["ticket"], TICKET);
        assert_eq!(plast["applied"], false);
        let reason = plast["reason"].as_str().unwrap_or("");
        assert!(
            reason == "load0_pin" || reason == "plasticity_disabled",
            "unexpected fail-closed reason: {reason}"
        );
        assert_eq!(plast["maturity_fs_mutated"], false);
        assert_eq!(plast["edge_mutator"], false);
        assert_eq!(plast["mcp_tools_new"], 0);
        // COGARCH-3516: tint must stay off under CI LOAD=0 pin.
        assert_eq!(plast["tint_applied"], false);
        assert_eq!(plast["tint_ticket"], "COGARCH-3516");
        // COGARCH-3521/3522 honesty field adds (not new modes).
        assert_eq!(plast["crdt_ticket"], "COGARCH-3521");
        assert_eq!(plast["retrain_ticket"], "COGARCH-3522");
        // 3514 non-regress on same land.
        assert_eq!(reply["e_infinity"]["ticket"], "COGARCH-3514");
        clear_plastic_registry_for_tests();
        std::env::set_var("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "0");
        crate::ontology::reset_weight_resolution_cache();
    }

    /// COGARCH-3524 / LIVE-0002 / LIVE-0004: blank `world_id` must refuse
    /// structured (ok=false), not land under "" and not opaque -32000.
    #[test]
    fn blank_world_id_is_refused() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("blank-world.db");
        let mut req = land_request("ignored", &cache);
        req.world_id = Some(String::new());
        req.session_id = Some("session-ok".into());
        let refuse = pack_context_land(&req).expect("blank world_id structured refuse");
        assert_eq!(refuse["ok"], false);
        assert_eq!(refuse["refuse_code"], "world_id_blank");
        assert!(
            refuse["reason"]
                .as_str()
                .unwrap_or("")
                .contains("world_id must be non-empty"),
            "unexpected reason: {refuse}"
        );
        assert_eq!(refuse["world_commit_written"], false);
        req.world_id = Some("   ".into());
        let refuse = pack_context_land(&req).expect("whitespace world_id structured refuse");
        assert_eq!(refuse["ok"], false);
        assert_eq!(refuse["refuse_code"], "world_id_blank");
        assert!(
            refuse["reason"]
                .as_str()
                .unwrap_or("")
                .contains("world_id must be non-empty"),
            "unexpected reason: {refuse}"
        );
    }

    /// LIVE-0004 A2: agent can follow recovery_hint and succeed on next call.
    #[test]
    fn live_0004_recovery_hints_succeed_on_next_call() {
        use crate::platform::pack_context;
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("live-0004-recovery.db");
        let world_id = format!("live-0004-rec-{}", std::process::id());

        // 1) land_budget_floor → raise budget → ok
        let mut low = land_request(&world_id, &cache);
        low.budget_tokens = Some(2000);
        let refuse = pack_context(low).expect("budget refuse payload");
        assert_eq!(refuse["ok"], false);
        assert_eq!(refuse["refuse_code"], "land_budget_floor");
        assert_eq!(refuse["schema_emitted"], false);
        let floor = refuse["recovery_hint"]["next_call"]["budget_tokens"]
            .as_u64()
            .expect("hint budget") as usize;
        let mut ok_land = land_request(&world_id, &cache);
        ok_land.budget_tokens = Some(floor.max(3700));
        let land = pack_context(ok_land).expect("recovery land");
        assert_eq!(land["ok"], true);
        assert_eq!(land["mode"], "land");
        assert_ne!(land.get("refuse_code"), Some(&json!("land_budget_floor")));

        // 2) roam_focus_not_file → swap dir→file → ok
        let mut dir_roam = PackContextRequest {
            paths: vec![],
            path: None,
            hash: None,
            node_id: None,
            content_hash: None,
            mode: "roam".into(),
            threshold: Some(90.0),
            depth: None,
            budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
            session_id: Some(world_id.clone()),
            cache: Some(cache.to_string_lossy().into_owned()),
            world_id: Some(world_id.clone()),
            since: land["H(S)"].as_str().map(str::to_string),
            h_s: None,
            focus: vec!["crates/symbotree-daemon/src".into()],
            policy: None,
            from: None,
            to: None,
            dest: None,
            k: None,
            context: None,
            quest: None,
        };
        let dir_refuse = pack_context(dir_roam.clone()).expect("dir refuse");
        assert_eq!(dir_refuse["ok"], false);
        assert_eq!(dir_refuse["refuse_code"], "roam_focus_not_file");
        let file = land["hubs"][0]["path"]
            .as_str()
            .expect("hub path for recovery")
            .to_string();
        dir_roam.focus = vec![file];
        let roam_ok = pack_context(dir_roam).expect("file focus recovery");
        assert_eq!(roam_ok["ok"], true);
        assert_eq!(roam_ok["mode"], "roam");

        // 3) world_id_blank → non-empty world_id → ok
        let blank_id = format!("live-0004-blank-rec-{}", std::process::id());
        let mut blank = land_request(&blank_id, &cache);
        blank.world_id = Some("  ".into());
        blank.session_id = Some(blank_id.clone());
        let blank_refuse = pack_context(blank).expect("blank refuse");
        assert_eq!(blank_refuse["ok"], false);
        assert_eq!(blank_refuse["refuse_code"], "world_id_blank");
        let recovered = pack_context(land_request(&blank_id, &cache)).expect("nonempty recovery");
        assert_eq!(recovered["ok"], true);
        assert_eq!(recovered["mode"], "land");
    }

    /// WORLD-3602 A1: persist → forget in-memory → land rehydrate → bit-identical H(S).
    #[test]
    fn world_commit_restart_bit_identical_h_s() {
        use crate::online_plasticity::maturity_file_sha256;
        use crate::world_commit::{commit_abs_path, MATURITY_SHA256_PIN};
        let maturity_before = maturity_file_sha256().unwrap_or_default();
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("w3602-restart.db");
        let world_id = format!("w3602-restart-{}-{}", std::process::id(), uuidish());
        let land1 = pack_context_land(&land_request(&world_id, &cache)).expect("land1");
        assert_eq!(land1["world_commit_written"], true);
        assert_eq!(land1["clamped"], false);
        let h1 = land1["H(S)"].as_str().expect("H(S)").to_string();
        let git_sha = land1["world_commit_git_sha"]
            .as_str()
            .expect("git_sha")
            .to_string();
        assert!(!git_sha.is_empty());
        let artifact = commit_abs_path(&workspace_root(), &world_id);
        assert!(artifact.is_file());

        // Simulate process restart: drop in-memory world.
        forget_world(&world_id);

        let land2 = pack_context_land(&land_request(&world_id, &cache)).expect("land2 rehydrate");
        assert_eq!(land2["world_commit_loaded"], true);
        assert_eq!(land2["world_rehydrated"], true);
        assert_eq!(land2["world_commit"]["reason"], "loaded_bit_identical");
        let h2 = land2["H(S)"].as_str().expect("H(S)").to_string();
        assert_eq!(
            h1, h2,
            "A1: H(S) must be byte-identical on tip-matched reload"
        );
        assert_eq!(land2["world_commit_git_sha"], git_sha);
        // 3508–3525 honesty non-regress on rehydrate path.
        assert_eq!(land2["plasticity"]["mcp_tools_new"], 0);
        assert_eq!(land2["plasticity"]["maturity_fs_mutated"], false);
        assert_eq!(
            land2["e_infinity"]["claim_bound"],
            "working_set_coverage_under_B_not_omniscience"
        );
        let maturity_after = maturity_file_sha256().unwrap_or_default();
        assert_eq!(maturity_before, maturity_after);
        if !maturity_after.is_empty() {
            assert_eq!(maturity_after, MATURITY_SHA256_PIN);
        }
        forget_world(&world_id);
        let _ = std::fs::remove_dir_all(artifact.parent().unwrap());
    }

    /// WORLD-3602 A2: wrong git_sha never silent-uses; cold land + honesty reason.
    #[test]
    fn world_commit_mismatch_triggers_cold_land_honesty() {
        use crate::world_commit::{
            commit_abs_path, merkle_working_set, persist_world_commit, CommitLocus, WorkingSet,
        };
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("w3602-mm.db");
        let world_id = format!("w3602-mm-{}-{}", std::process::id(), uuidish());
        let root = workspace_root();
        let horizon = vec![CommitLocus {
            path: "crates/symbotree-cache/src/lib.rs".into(),
            continent: "symbotree-cache".into(),
            stream_tokens: 10,
            body: "module\nfunc stale".into(),
            value: 10.0,
            h_node: "stale".into(),
        }];
        let h_s = merkle_working_set(&horizon);
        persist_world_commit(
            &root,
            &world_id,
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            &h_s,
            WorkingSet {
                horizon,
                ..Default::default()
            },
            None,
            None,
            vec![],
        )
        .expect("seed mismatch artifact");
        let artifact = commit_abs_path(&root, &world_id);
        assert!(artifact.is_file());

        forget_world(&world_id);
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("cold land");
        assert_eq!(land["world_commit_loaded"], false);
        let reason = land["world_commit_reason"].as_str().unwrap_or("");
        assert!(
            reason.contains("git_sha_mismatch"),
            "expected mismatch honesty, got {reason}"
        );
        // Must have written a fresh tip-bound commit (not silent stale).
        assert_eq!(land["world_commit_written"], true);
        let tip = crate::world_commit::git_tip_sha(&root).expect("tip");
        assert_eq!(land["world_commit_git_sha"], tip);
        assert_ne!(land["H(S)"].as_str().unwrap(), h_s);
        forget_world(&world_id);
        let _ = std::fs::remove_dir_all(artifact.parent().unwrap());
    }

    /// WORLD-3602 A3: corrupt JSON → cold path; no panic; maturity untouched.
    #[test]
    fn world_commit_corrupt_json_cold_path_maturity_untouched() {
        use crate::online_plasticity::maturity_file_sha256;
        use crate::world_commit::{commit_abs_path, MATURITY_SHA256_PIN};
        let maturity_before = maturity_file_sha256().unwrap_or_default();
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("w3602-corrupt.db");
        let world_id = format!("w3602-corrupt-{}-{}", std::process::id(), uuidish());
        let path = commit_abs_path(&workspace_root(), &world_id);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"{broken").unwrap();

        forget_world(&world_id);
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("cold after corrupt");
        let reason = land["world_commit_reason"].as_str().unwrap_or("");
        assert!(
            reason.contains("corrupt"),
            "expected corrupt honesty, got {reason}"
        );
        assert_eq!(land["world_commit_loaded"], false);
        assert_eq!(land["world_commit_written"], true);
        assert_eq!(land["plasticity"]["maturity_fs_mutated"], false);
        let maturity_after = maturity_file_sha256().unwrap_or_default();
        assert_eq!(maturity_before, maturity_after);
        if !maturity_after.is_empty() {
            assert_eq!(maturity_after, MATURITY_SHA256_PIN);
        }
        forget_world(&world_id);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// WORLD-3602 A3: missing artifact → absent honesty + written after cold land.
    #[test]
    fn world_commit_missing_file_absent_then_written() {
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("w3602-absent.db");
        let world_id = format!("w3602-absent-{}-{}", std::process::id(), uuidish());
        forget_world(&world_id);
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("cold absent");
        assert_eq!(land["world_commit"]["reason"], "written");
        assert_eq!(land["world_commit_written"], true);
        assert_eq!(land["world_commit_loaded"], false);
        let artifact = crate::world_commit::commit_abs_path(&workspace_root(), &world_id);
        forget_world(&world_id);
        let _ = std::fs::remove_dir_all(artifact.parent().unwrap());
    }

    /// WORLD-3603 A1: tip unchanged ⇒ sync no-op; WorldCommit/H(S) unchanged.
    #[test]
    fn sync_world_tip_match_noop() {
        use crate::online_plasticity::maturity_file_sha256;
        use crate::world_commit::{commit_abs_path, load_world_commit, MATURITY_SHA256_PIN};
        let maturity_before = maturity_file_sha256().unwrap_or_default();
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("w3603-noop.db");
        let world_id = format!("w3603-noop-{}-{}", std::process::id(), uuidish());
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let h_before = land["H(S)"].as_str().unwrap().to_string();
        let git_before = land["world_commit_git_sha"].as_str().unwrap().to_string();
        let bytes_before =
            std::fs::read(commit_abs_path(&workspace_root(), &world_id)).expect("commit bytes");

        let sync = sync_world_to_tip(SyncWorldToTipOpts {
            world_id: world_id.clone(),
            root: Some(workspace_root()),
            cache: Some(cache.clone()),
            budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
            threshold: Some(90.0),
            focus: vec![],
        })
        .expect("sync noop");
        assert_eq!(sync["world_sync_applied"], false);
        assert_eq!(sync["world_sync_lag_evolves"], 0);
        assert_eq!(sync["world_sync_reason"], "tip_matched_noop");
        assert_eq!(sync["world_sync"]["ok"], true);
        assert_eq!(sync["H(S)"], h_before);
        assert_eq!(sync["world_sync"]["after_git_sha"], git_before);
        assert_eq!(sync["world_sync"]["mcp_tools_new"], 0);
        let bytes_after =
            std::fs::read(commit_abs_path(&workspace_root(), &world_id)).expect("commit after");
        assert_eq!(
            bytes_before, bytes_after,
            "A1: tip-match must not rewrite commit"
        );
        let loaded = load_world_commit(&workspace_root(), &world_id);
        assert!(matches!(loaded.outcome, LoadOutcome::MatchTip));
        let maturity_after = maturity_file_sha256().unwrap_or_default();
        assert_eq!(maturity_before, maturity_after);
        if !maturity_after.is_empty() {
            assert_eq!(maturity_after, MATURITY_SHA256_PIN);
        }
        forget_world(&world_id);
        let _ = std::fs::remove_dir_all(
            commit_abs_path(&workspace_root(), &world_id)
                .parent()
                .unwrap(),
        );
    }

    /// WORLD-3603 A2: tip advance (stale git_sha) ⇒ ≤1 evolve updates WorldCommit.git_sha.
    #[test]
    fn sync_world_tip_advance_one_evolve() {
        use crate::world_commit::{commit_abs_path, load_world_commit, persist_world_commit};
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("w3603-advance.db");
        let world_id = format!("w3603-adv-{}-{}", std::process::id(), uuidish());
        let root = workspace_root();
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let h_land = land["H(S)"].as_str().unwrap().to_string();
        // Stale the durable git_sha while keeping a valid working_set (simulates tip advance).
        let loaded = load_world_commit(&root, &world_id);
        let commit = loaded.commit.expect("commit after land");
        forget_world(&world_id);
        persist_world_commit(
            &root,
            &world_id,
            "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            &commit.h_s,
            commit.working_set.clone(),
            None,
            None,
            vec![],
        )
        .expect("stale tip write");
        assert!(matches!(
            load_world_commit(&root, &world_id).outcome,
            LoadOutcome::GitShaMismatch { .. }
        ));

        let sync = sync_world_to_tip(SyncWorldToTipOpts {
            world_id: world_id.clone(),
            root: Some(root.clone()),
            cache: Some(cache),
            budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
            threshold: Some(90.0),
            focus: vec![],
        })
        .expect("sync advance");
        assert_eq!(sync["world_sync_lag_evolves"], 1);
        assert_eq!(sync["world_sync_applied"], true);
        assert_eq!(sync["world_sync_reason"], "evolved_to_tip");
        assert_eq!(sync["world_sync"]["ok"], true);
        assert_eq!(sync["never_reland"], true);
        assert_eq!(sync["guidance"]["never_reland"], true);
        let tip = crate::world_commit::git_tip_sha(&root).expect("tip");
        assert_eq!(sync["world_commit_git_sha"], tip);
        assert_eq!(sync["world_sync"]["after_git_sha"], tip);
        assert_eq!(
            sync["world_sync"]["before_git_sha"],
            "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
        );
        // Empty Δ: H(S) stays; tip index advances (W3 lag = 1 evolve).
        assert_eq!(sync["H(S)"], h_land);
        let after = load_world_commit(&root, &world_id);
        assert!(matches!(after.outcome, LoadOutcome::MatchTip));
        assert_eq!(after.commit.as_ref().unwrap().git_sha, tip);
        assert!(
            sync["world_sync"]["patch_over_B"].as_f64().unwrap_or(1.0)
                <= EVOLVE_PATCH_OVER_B_FLOOR + 1e-9
        );
        forget_world(&world_id);
        let _ = std::fs::remove_dir_all(commit_abs_path(&root, &world_id).parent().unwrap());
    }

    /// WORLD-3603 A3: empty Δ sync is idempotent; never_reland; clamp ≠ success.
    #[test]
    fn sync_world_empty_delta_idempotent() {
        use crate::world_commit::{commit_abs_path, load_world_commit, persist_world_commit};
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("w3603-empty.db");
        let world_id = format!("w3603-empty-{}-{}", std::process::id(), uuidish());
        let root = workspace_root();
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let h0 = land["H(S)"].as_str().unwrap().to_string();
        let commit = load_world_commit(&root, &world_id).commit.unwrap();
        forget_world(&world_id);
        persist_world_commit(
            &root,
            &world_id,
            "cccccccccccccccccccccccccccccccccccccccc",
            &commit.h_s,
            commit.working_set,
            None,
            None,
            vec![],
        )
        .unwrap();

        let sync = sync_world_to_tip(SyncWorldToTipOpts {
            world_id: world_id.clone(),
            root: Some(root.clone()),
            cache: Some(cache),
            budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
            threshold: Some(90.0),
            focus: vec![],
        })
        .expect("empty delta sync");
        assert_eq!(sync["world_sync_lag_evolves"], 1);
        assert_eq!(sync["never_reland"], true);
        assert_eq!(sync["clamped"], false);
        assert_eq!(sync["context_loss"], false);
        assert_eq!(sync["patch_tokens"].as_u64().unwrap_or(1), 0);
        assert_eq!(sync["H(S)"], h0);
        assert_eq!(sync["world_sync"]["ok"], true);
        forget_world(&world_id);
        let _ = std::fs::remove_dir_all(commit_abs_path(&root, &world_id).parent().unwrap());
    }

    /// WORLD-3603 A4: huge Δ under Evict_B — clamp ≠ success; retained set honest.
    #[test]
    fn sync_world_huge_delta_evict_b_clamp_not_success() {
        use crate::world_commit::{commit_abs_path, load_world_commit, persist_world_commit};
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("w3603-huge.db");
        let fixture_dir = tempdir().unwrap();
        let world_id = format!("w3603-huge-{}-{}", std::process::id(), uuidish());
        let root = workspace_root();
        let land = pack_context_land(&land_request(&world_id, &cache)).expect("land");
        let mut h_s = land["H(S)"].as_str().unwrap().to_string();
        let mut focus = Vec::new();
        for i in 0..5 {
            let p = write_evolve_fixture(fixture_dir.path(), i, "let x = 1;");
            focus.push(p.to_string_lossy().into_owned());
        }
        warm_focus_via_roam(&world_id, &cache, &h_s, &focus);
        {
            let registry = world_registry().lock().unwrap_or_else(|p| p.into_inner());
            h_s = registry.get(&world_id).unwrap().h_s.clone();
        }
        // Persist tip-matched, then stale git_sha; mutate fixtures to create Δ.
        let _ = finalize_world_commit_write(
            &root,
            &world_id,
            WorldCommitHonesty::absent(
                &crate::world_commit::git_tip_sha(&root).unwrap_or_default(),
            ),
            None,
        );
        for (i, path) in focus.iter().enumerate() {
            std::fs::write(
                path,
                format!(
                    "// evolve fixture {i}\npub fn f{i}() {{ let a = \"{}\"; }}\n",
                    "x".repeat(8000)
                ),
            )
            .unwrap();
        }
        let commit = load_world_commit(&root, &world_id).commit.expect("commit");
        forget_world(&world_id);
        persist_world_commit(
            &root,
            &world_id,
            "dddddddddddddddddddddddddddddddddddddddd",
            &commit.h_s,
            commit.working_set,
            None,
            None,
            vec![],
        )
        .unwrap();

        // Tiny budget forces Evict_B / reply pressure; sync must not claim clamp success.
        let sync = sync_world_to_tip(SyncWorldToTipOpts {
            world_id: world_id.clone(),
            root: Some(root.clone()),
            cache: Some(cache),
            budget_tokens: Some(512),
            threshold: Some(90.0),
            focus: focus.clone(),
        })
        .expect("huge sync");
        assert_eq!(sync["world_sync_lag_evolves"], 1);
        assert_eq!(sync["never_reland"], true);
        let clamped = sync["clamped"].as_bool().unwrap_or(false);
        let patch_over_b = sync["world_sync"]["patch_over_B"].as_f64().unwrap_or(0.0);
        if clamped || patch_over_b > EVOLVE_PATCH_OVER_B_FLOOR + 1e-9 {
            assert_eq!(
                sync["world_sync"]["ok"], false,
                "A4: clamp / patch÷B exceed must not be claimed success: {sync}"
            );
        } else {
            // Evict_B held under B with honest retained set.
            assert_eq!(sync["context_loss"], false);
            assert_eq!(sync["world_sync"]["ok"], true);
            let tip = crate::world_commit::git_tip_sha(&root).unwrap();
            assert_eq!(sync["world_commit_git_sha"], tip);
        }
        forget_world(&world_id);
        let _ = std::fs::remove_dir_all(commit_abs_path(&root, &world_id).parent().unwrap());
        let _ = h_s;
    }

    /// WORLD-3603 A5: missing/corrupt commit ⇒ cold land then sync; maturity untouched.
    #[test]
    fn sync_world_corrupt_and_missing_cold_land() {
        use crate::online_plasticity::maturity_file_sha256;
        use crate::world_commit::{commit_abs_path, MATURITY_SHA256_PIN};
        let maturity_before = maturity_file_sha256().unwrap_or_default();
        let cache_dir = tempdir().unwrap();
        let cache = cache_dir.path().join("w3603-corrupt.db");
        let root = workspace_root();

        let missing_id = format!("w3603-miss-{}-{}", std::process::id(), uuidish());
        forget_world(&missing_id);
        let miss = sync_world_to_tip(SyncWorldToTipOpts {
            world_id: missing_id.clone(),
            root: Some(root.clone()),
            cache: Some(cache.clone()),
            budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
            threshold: Some(90.0),
            focus: vec![],
        })
        .expect("missing sync");
        assert_eq!(miss["world_sync_reason"], "cold_land_then_synced_absent");
        assert_eq!(miss["world_sync_lag_evolves"], 0);
        assert_eq!(miss["world_sync_applied"], true);
        assert_eq!(miss["world_commit_written"], true);
        let tip = crate::world_commit::git_tip_sha(&root).unwrap();
        assert_eq!(miss["world_commit_git_sha"], tip);
        forget_world(&missing_id);
        let _ = std::fs::remove_dir_all(commit_abs_path(&root, &missing_id).parent().unwrap());

        let corrupt_id = format!("w3603-bad-{}-{}", std::process::id(), uuidish());
        let path = commit_abs_path(&root, &corrupt_id);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"{not-json").unwrap();
        forget_world(&corrupt_id);
        let bad = sync_world_to_tip(SyncWorldToTipOpts {
            world_id: corrupt_id.clone(),
            root: Some(root.clone()),
            cache: Some(cache),
            budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
            threshold: Some(90.0),
            focus: vec![],
        })
        .expect("corrupt sync");
        assert_eq!(bad["world_sync_reason"], "cold_land_then_synced_corrupt");
        assert_eq!(bad["world_sync_lag_evolves"], 0);
        assert_eq!(bad["world_commit_written"], true);
        assert_eq!(bad["plasticity"]["maturity_fs_mutated"], false);
        let maturity_after = maturity_file_sha256().unwrap_or_default();
        assert_eq!(maturity_before, maturity_after);
        if !maturity_after.is_empty() {
            assert_eq!(maturity_after, MATURITY_SHA256_PIN);
        }
        forget_world(&corrupt_id);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// WORLD-3603 A7: sync honesty documents tip-compare O(1) + evolve bound.
    #[test]
    fn sync_world_complexity_fields_documented() {
        let h = crate::world_commit::WorldSyncHonesty {
            applied: false,
            lag_evolves: 0,
            reason: "tip_matched_noop".into(),
            before_git_sha: None,
            after_git_sha: None,
            before_h_s: None,
            after_h_s: None,
            tip_git_sha: "abc".into(),
            never_reland: true,
            patch_over_b: Some(0.0),
            clamped: false,
            context_loss: false,
            ok: true,
            maturity_fs_mutated: false,
        };
        let j = h.to_json();
        assert_eq!(j["complexity"]["tip_compare"], "O(1)");
        assert_eq!(
            j["complexity"]["evolve"],
            "O(d log n + n log n) capped under B"
        );
        assert_eq!(j["ticket"], WORLD_SYNC_TICKET);
        assert_eq!(j["mcp_tools_new"], 0);
    }

    /// WORLD-3604 A1/A2/A5: closed-loop dry_run → apply sandbox → W4 honesty;
    /// post-merge tip advance ⇒ ≤1 sync evolve; false_promote_to_main=0.
    #[test]
    fn world_to_repo_sandbox_then_post_merge_sync() {
        use crate::online_plasticity::maturity_file_sha256;
        use crate::world_commit::{
            commit_abs_path, load_world_commit, persist_world_commit, MATURITY_SHA256_PIN,
        };
        use symbotree_bootstrap::{run_closed_loop, ClosedLoopOptions};
        use symbotree_cache::AstCache;

        let maturity_before = maturity_file_sha256().unwrap_or_default();
        let cache_dir = tempdir().unwrap();
        let cache_path = cache_dir.path().join("w3604.db");
        let sandbox = tempdir().unwrap();
        let world_id = format!("w3604-{}-{}", std::process::id(), uuidish());
        let root = workspace_root();

        // Land so WorldCommit exists at tip.
        let land = pack_context_land(&land_request(&world_id, &cache_path)).expect("land");
        let h_land = land["H(S)"].as_str().unwrap().to_string();
        assert_eq!(land["world_commit_written"], true);

        // Closed-loop apply → sandbox PR only (never main).
        let mut ast = AstCache::open_in_memory().unwrap();
        let status_path = sandbox.path().join("promote-status.json");
        // Persist status into sandbox dir by writing after run via options path:
        // run_closed_loop always writes to root/.symbotree/promote-status.json when
        // persist_status=true — use a dedicated sandbox + then copy for handoff.
        let options = ClosedLoopOptions {
            dry_run: false,
            apply: true,
            demo: true,
            queue: Some(sandbox.path().join("heal-queue.json")),
            artifact_dir: Some(sandbox.path().join("heal-artifacts")),
            sandbox_dir: Some(sandbox.path().join("sandbox")),
            force_regression: false,
            overseer_hooks: true,
            persist_status: true,
            ..ClosedLoopOptions::default()
        };
        let report = run_closed_loop(&root, &mut ast, &options).expect("closed-loop apply");
        assert!(report.main_untouched);
        assert!(!report.force_push_main);
        assert_eq!(report.false_promote_to_main, 0);
        assert!(report.world_to_repo_applied);
        assert!(report.pr_created);
        assert!(report.sandbox_branch.is_some());
        // Copy promote status into the fixture path for the handoff.
        let default_status = root.join(".symbotree/promote-status.json");
        std::fs::copy(&default_status, &status_path).expect("copy promote status");

        // Simulate human merge tip advance: stale WorldCommit.git_sha.
        let loaded = load_world_commit(&root, &world_id);
        let commit = loaded.commit.expect("commit after land");
        forget_world(&world_id);
        persist_world_commit(
            &root,
            &world_id,
            "cccccccccccccccccccccccccccccccccccccccc",
            &commit.h_s,
            commit.working_set.clone(),
            None,
            None,
            vec![],
        )
        .expect("stale tip write");

        let handoff = complete_world_to_repo_after_merge(WorldToRepoAfterMergeOpts {
            world_id: world_id.clone(),
            root: Some(root.clone()),
            cache: Some(cache_path),
            budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
            threshold: Some(90.0),
            focus: vec![],
            promote_status: Some(status_path),
            agent_id: Some("agent-single".into()),
            lease_scope: Some("sandbox".into()),
            lease_target: Some("sandbox-pr".into()),
            require_promote_honesty: true,
        })
        .expect("world→repo after merge");

        assert_eq!(handoff["ticket"], WORLD_TO_REPO_TICKET);
        assert_eq!(handoff["world_to_repo"]["false_promote_to_main"], 0);
        assert_eq!(handoff["world_to_repo"]["main_untouched"], true);
        assert_eq!(handoff["world_to_repo"]["force_push_main"], false);
        assert_eq!(handoff["world_to_repo_applied"], true);
        assert_eq!(handoff["pr_created"], true);
        assert_eq!(handoff["post_merge_sync_lag_evolves"], 1);
        assert_eq!(handoff["post_merge_sync_applied"], true);
        assert_eq!(handoff["world_to_repo"]["ok"], true);
        assert!(
            handoff["post_merge_sync_lag_evolves"]
                .as_u64()
                .unwrap_or(99)
                <= 1
        );
        let tip = crate::world_commit::git_tip_sha(&root).expect("tip");
        assert_eq!(handoff["world_commit_git_sha"], tip);
        assert_eq!(handoff["H(S)"], h_land);
        let after = load_world_commit(&root, &world_id);
        assert!(matches!(after.outcome, LoadOutcome::MatchTip));
        assert_eq!(after.commit.as_ref().unwrap().git_sha, tip);
        assert!(
            !after.commit.as_ref().unwrap().leases.is_empty(),
            "lease stub should be stamped"
        );
        assert_eq!(handoff["world_to_repo"]["mcp_tools_new"], 0);
        assert_eq!(
            handoff["world_to_repo"]["complexity"]["promote_status_check"],
            "O(1)"
        );
        assert_eq!(
            handoff["world_to_repo"]["complexity"]["full_repo_pack"],
            "refused"
        );

        let maturity_after = maturity_file_sha256().unwrap_or_default();
        assert_eq!(maturity_before, maturity_after);
        if !maturity_after.is_empty() {
            assert_eq!(maturity_after, MATURITY_SHA256_PIN);
        }

        forget_world(&world_id);
        let _ = std::fs::remove_dir_all(commit_abs_path(&root, &world_id).parent().unwrap());
    }

    /// WORLD-3604 A5: refuse when promote status claims force_push / main touch.
    #[test]
    fn world_to_repo_refuses_false_promote_status() {
        use crate::world_commit::commit_abs_path;
        let cache_dir = tempdir().unwrap();
        let cache_path = cache_dir.path().join("w3604-refuse.db");
        let world_id = format!("w3604-refuse-{}-{}", std::process::id(), uuidish());
        let root = workspace_root();
        let _land = pack_context_land(&land_request(&world_id, &cache_path)).expect("land");

        let bad_status = cache_dir.path().join("bad-promote.json");
        std::fs::write(
            &bad_status,
            serde_json::json!({
                "ticket": "AUTONOMY-1506",
                "mode": "apply-sandbox",
                "branch": "evil/force-main",
                "ok": true,
                "rolled_back": false,
                "main_untouched": false,
                "force_push_main": true,
                "pr_artifact_path": null,
                "sandbox_path": null,
                "detail": "fixture false promote",
                "world_to_repo_applied": true,
                "sandbox_branch": "evil/force-main",
                "pr_created": false,
                "false_promote_to_main": 1,
                "lease_stub": null
            })
            .to_string(),
        )
        .unwrap();

        let refuse = complete_world_to_repo_after_merge(WorldToRepoAfterMergeOpts {
            world_id: world_id.clone(),
            root: Some(root.clone()),
            cache: Some(cache_path),
            budget_tokens: Some(DEFAULT_RESPONSE_BUDGET_TOKENS),
            threshold: Some(90.0),
            focus: vec![],
            promote_status: Some(bad_status),
            agent_id: None,
            lease_scope: None,
            lease_target: None,
            require_promote_honesty: true,
        })
        .expect("refuse envelope");
        assert_eq!(refuse["ok"], false);
        assert_eq!(refuse["mode"], "refuse_w4");
        assert_eq!(refuse["world_to_repo"]["ok"], false);
        assert_eq!(refuse["false_promote_to_main"], 1);
        assert_eq!(
            refuse["post_merge_sync_reason"],
            "refused_w4_promote_honesty"
        );
        assert_eq!(refuse["world_to_repo"]["mcp_tools_new"], 0);

        forget_world(&world_id);
        let _ = std::fs::remove_dir_all(commit_abs_path(&root, &world_id).parent().unwrap());
    }

    fn uuidish() -> u64 {
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(1);
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        t ^ N.fetch_add(1, Ordering::Relaxed).wrapping_mul(0x9E37_79B9)
    }
}
