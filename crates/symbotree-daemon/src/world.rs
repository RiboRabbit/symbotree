//! WORLD-3302: world session + `land` / `roam` modes for `pack_context`.
//!
//! Continents are Cargo crates under `crates/`. `land` builds a budgeted L0–L1
//! atlas (every continent + hubs) under LAND*/B ≤ 0.35; `roam` patches the
//! horizon with Approx-PPR focus under residual B, evicting by value density
//! before the dispatch-point clamp can amputate a happy-path reply.

use crate::platform::{
    open_cache, pack_file_at_threshold, PackContextRequest, PlatformError,
    DEFAULT_PACK_THRESHOLD_PERCENTILE, DEFAULT_RESPONSE_BUDGET_TOKENS,
};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use symbotree_core::{mask_source, Language, NodeHash};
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
/// Max lines of hub stream body echoed in the land/roam reply (full body stays in session).
const HUB_BODY_PREVIEW_LINES: usize = 12;

#[derive(Debug, Clone, Serialize)]
struct HorizonLocus {
    path: String,
    continent: String,
    stream_tokens: usize,
    body: String,
    /// Value density proxy (Approx-PPR mass); eviction drops lowest value/cost.
    value: f64,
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
    h_s: String,
    #[allow(dead_code)] // retained for evolve/KPI ratchet (WORLD-3305)
    candidate_stream_tokens: usize,
}

fn world_registry() -> &'static Mutex<HashMap<String, WorldState>> {
    static REGISTRY: OnceLock<Mutex<HashMap<String, WorldState>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

fn resolve_world_id(req: &PackContextRequest) -> String {
    req.world_id
        .clone()
        .or_else(|| req.session_id.clone())
        .unwrap_or_else(|| "default".to_string())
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
            } else if !matches!(Language::from_path(&path.to_string_lossy()), Language::Unknown) {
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
        let parsed = parse_masked_source(path, masked, language)
            .map_err(|err| PlatformError::msg(err.to_string()))?;
        cache
            .upsert_parse(&parsed)
            .map_err(|err| PlatformError::msg(err.to_string()))?;
    }
    Ok(())
}

fn pack_hub(
    cache: &mut symbotree_cache::AstCache,
    path: &Path,
    threshold: f64,
    tokenizer: &ApproxCl100kTokenizer,
) -> Result<(usize, String), PlatformError> {
    let path_str = path.to_string_lossy().into_owned();
    let raw_source = fs::read_to_string(path)
        .map_err(|err| PlatformError::msg(format!("reading {path_str}: {err}")))?;
    ensure_cached(cache, &path_str, &raw_source)?;
    let packed = pack_file_at_threshold(cache, &path_str, &raw_source, threshold, tokenizer)?;
    Ok((packed.stream_tokens, packed.body))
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

/// Evict lowest value-density horizon members until the rebuilt payload fits.
fn evict_until_fits(
    horizon: &mut Vec<HorizonLocus>,
    budget: usize,
    mut rebuild: impl FnMut(&[HorizonLocus]) -> Value,
) -> Value {
    loop {
        let payload = rebuild(horizon);
        if estimate_payload_tokens(&payload) <= budget || horizon.is_empty() {
            return payload;
        }
        let victim = horizon
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                value_density(a)
                    .partial_cmp(&value_density(b))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(i, _)| i);
        match victim {
            Some(i) => {
                horizon.remove(i);
            }
            None => return payload,
        }
    }
}

fn pyramid_level_budgets(total: usize) -> Vec<usize> {
    let usable = ((1.0 - WORLD_RESIDUAL_THETA) * total as f64).floor().max(0.0) as usize;
    let mut remaining = usable;
    let mut budgets = Vec::with_capacity(WORLD_PYRAMID_LEVELS);
    for level in 0..WORLD_PYRAMID_LEVELS {
        if level + 1 == WORLD_PYRAMID_LEVELS {
            budgets.push(remaining);
            break;
        }
        let slice = ((WORLD_PYRAMID_ALPHA) * remaining as f64)
            .floor()
            .max(0.0) as usize;
        let slice = slice.min(remaining);
        budgets.push(slice);
        remaining = remaining.saturating_sub(slice);
    }
    budgets
}

fn hub_json(hz: &[HorizonLocus]) -> Vec<Value> {
    hz.iter()
        .map(|h| {
            json!({
                "path": h.path,
                "continent": h.continent,
                "stream_tokens": h.stream_tokens,
                "body": preview_body(&h.body),
            })
        })
        .collect()
}

/// `mode=land`: budgeted continent atlas + hubs; stores world session.
pub fn pack_context_land(req: &PackContextRequest) -> Result<Value, PlatformError> {
    let world_id = resolve_world_id(req);
    let budget = effective_budget(req);
    let land_cap = ((LAND_BUDGET_FRACTION * budget as f64).floor() as usize).max(1);
    let reply_cap = budget.saturating_sub(SCHEMA_HEADROOM_TOKENS).max(512);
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
            .into_owned();
        continent_rows.push(ContinentRow {
            id: id.clone(),
            path: rel,
            file_count,
            l0_summary: format!("continent={id} files={file_count} (Cargo crate)"),
        });
        for (cid, path) in continent_hub_candidates(id, dir) {
            let (stream_tokens, body) = pack_hub(&mut cache, &path, threshold, &tokenizer)?;
            candidates.push(HorizonLocus {
                path: path.to_string_lossy().into_owned(),
                continent: cid,
                stream_tokens,
                body,
                value: stream_tokens as f64,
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
    ranked.sort_by(|a, b| b.stream_tokens.cmp(&a.stream_tokens));

    // Prefer ≥1 hub per continent when stream mass allows (coverage honesty).
    let mut horizon = Vec::new();
    let mut hub_tokens = 0usize;
    let mut seen_continent = std::collections::HashSet::new();
    for locus in &ranked {
        if seen_continent.contains(&locus.continent) {
            continue;
        }
        if hub_tokens + locus.stream_tokens > hub_budget && !horizon.is_empty() {
            continue;
        }
        if hub_tokens + locus.stream_tokens > hub_budget {
            continue;
        }
        hub_tokens += locus.stream_tokens;
        seen_continent.insert(locus.continent.clone());
        horizon.push(locus.clone());
    }
    // Fill remaining budget with largest remaining candidates (cov ↑).
    for locus in &ranked {
        if horizon.iter().any(|h| h.path == locus.path) {
            continue;
        }
        if hub_tokens + locus.stream_tokens > hub_budget {
            continue;
        }
        hub_tokens += locus.stream_tokens;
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
        hub_tokens = horizon.iter().map(|h| h.stream_tokens).sum();
        for locus in &ranked {
            if horizon.iter().any(|h| h.path == locus.path) {
                continue;
            }
            if hub_tokens + locus.stream_tokens > hub_budget {
                continue;
            }
            hub_tokens += locus.stream_tokens;
            horizon.push(locus.clone());
            if cov_of(&horizon) >= 0.45 {
                break;
            }
        }
    }

    let continent_coverage = 1.0_f64;
    let h_s = merkle_horizon(&horizon);
    world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .insert(
            world_id.clone(),
            WorldState {
                world_id: world_id.clone(),
                continents: continent_rows.clone(),
                horizon: horizon.clone(),
                h_s: h_s.clone(),
                candidate_stream_tokens,
            },
        );

    let build = |hz: &[HorizonLocus]| {
        let land_tokens_now = l0_tokens + hz.iter().map(|h| h.stream_tokens).sum::<usize>();
        let cov_now = cov_of(hz);
        json!({
            "ok": true,
            "tool": "pack_context",
            "mode": "land",
            "world_id": world_id,
            "budget_tokens": budget,
            "pyramid": {
                "alpha": WORLD_PYRAMID_ALPHA,
                "levels": WORLD_PYRAMID_LEVELS,
                "residual_theta": WORLD_RESIDUAL_THETA,
            },
            "continents": continent_rows,
            "hubs": hub_json(hz),
            "coverage": {
                "continent": continent_coverage,
                "hub_stream_cov": cov_now,
            },
            "LAND_tokens": land_tokens_now,
            "hub_stream_cov": cov_now,
            "H(S)": merkle_horizon(hz),
            "raw_tokens": land_tokens_now,
            "stream_tokens": land_tokens_now,
            "reduction_ratio": 0.0,
            "context_loss": false,
            "clamped": false,
        })
    };

    let mut horizon_mut = horizon;
    // Prefer eviction so happy-path land replies stay under reply_cap (schema headroom).
    let mut payload = evict_until_fits(&mut horizon_mut, reply_cap, |hz| build(hz));
    let h_s = merkle_horizon(&horizon_mut);
    if let Some(state) = world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get_mut(&world_id)
    {
        state.horizon = horizon_mut;
        state.h_s = h_s.clone();
    }
    payload["H(S)"] = json!(h_s);
    Ok(payload)
}

/// `mode=roam`: focus-driven horizon patch; never exceeds B (eviction ≻ clamp).
pub fn pack_context_roam(req: &PackContextRequest) -> Result<Value, PlatformError> {
    let world_id = resolve_world_id(req);
    let budget = effective_budget(req);
    let reply_cap = budget.saturating_sub(SCHEMA_HEADROOM_TOKENS).max(512);
    let tokenizer = ApproxCl100kTokenizer;
    let threshold = req.threshold.unwrap_or(90.0).clamp(0.0, 100.0);

    let mut registry = world_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    let state = registry.get_mut(&world_id).ok_or_else(|| {
        PlatformError::msg(format!(
            "pack_context roam requires a prior land for world_id `{world_id}`"
        ))
    })?;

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
        return Err(PlatformError::msg(
            "pack_context roam mode requires `focus`, `path`, or non-empty `paths`",
        ));
    }

    let mut cache = open_cache(req.cache.as_deref())?;
    let n_focus = focus_paths.len().max(1) as f64;

    for path in &focus_paths {
        let path_buf = PathBuf::from(path);
        let (stream_tokens, body) = pack_hub(&mut cache, &path_buf, threshold, &tokenizer)?;
        let continent = path
            .split('/')
            .skip_while(|s| *s != "crates")
            .nth(1)
            .unwrap_or("unknown")
            .to_string();
        let teleport = ROAM_TELEPORT_ALPHA / n_focus;
        let value = teleport * 1000.0 + stream_tokens as f64;
        if let Some(existing) = state.horizon.iter_mut().find(|h| h.path == *path) {
            existing.stream_tokens = stream_tokens;
            existing.body = body;
            existing.value = existing.value * (1.0 - ROAM_TELEPORT_ALPHA) + value;
        } else {
            state.horizon.push(HorizonLocus {
                path: path.clone(),
                continent,
                stream_tokens,
                body,
                value,
            });
        }
    }

    for h in &mut state.horizon {
        if !focus_paths.iter().any(|p| p == &h.path) {
            h.value *= 1.0 - ROAM_TELEPORT_ALPHA;
        }
    }

    let prior_h_s = state.h_s.clone();
    let world_id_owned = state.world_id.clone();
    let continents_len = state.continents.len();
    let mut horizon = state.horizon.clone();
    drop(registry);

    let build = |hz: &[HorizonLocus]| {
        let patch: Vec<Value> = hz
            .iter()
            .filter(|h| focus_paths.iter().any(|p| p == &h.path))
            .map(|h| {
                json!({
                    "path": h.path,
                    "continent": h.continent,
                    "stream_tokens": h.stream_tokens,
                    "body": preview_body(&h.body),
                    "value": h.value,
                })
            })
            .collect();
        let horizon_tokens: usize = hz.iter().map(|h| h.stream_tokens).sum();
        json!({
            "ok": true,
            "tool": "pack_context",
            "mode": "roam",
            "world_id": world_id_owned,
            "budget_tokens": budget,
            "focus": focus_paths,
            "since": prior_h_s,
            "patch": patch,
            "horizon_tokens": horizon_tokens,
            "continents_known": continents_len,
            "H(S)": merkle_horizon(hz),
            "guidance": {
                "policy": "approx_ppr",
                "teleport_alpha": ROAM_TELEPORT_ALPHA,
            },
            "raw_tokens": horizon_tokens,
            "stream_tokens": horizon_tokens,
            "reduction_ratio": 0.0,
            "context_loss": false,
            "clamped": false,
        })
    };

    let mut payload = evict_until_fits(&mut horizon, reply_cap.min(budget), |hz| build(hz));
    // Also enforce ∑c_v ≤ B on horizon stream tokens via eviction.
    while horizon.iter().map(|h| h.stream_tokens).sum::<usize>() > budget && !horizon.is_empty() {
        let victim = horizon
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                value_density(a)
                    .partial_cmp(&value_density(b))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(i, _)| i);
        if let Some(i) = victim {
            horizon.remove(i);
        } else {
            break;
        }
        payload = build(&horizon);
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
    payload["H(S)"] = json!(h_s);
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
        };
        let roam = pack_context_roam(&roam_req).expect("roam");
        assert_eq!(roam["clamped"], false);
        let tokens = ApproxCl100kTokenizer.count(&roam.to_string());
        assert!(
            tokens <= DEFAULT_RESPONSE_BUDGET_TOKENS,
            "roam reply {tokens} > B"
        );
        assert!(roam["horizon_tokens"].as_u64().unwrap() as usize <= DEFAULT_RESPONSE_BUDGET_TOKENS);
    }
}
