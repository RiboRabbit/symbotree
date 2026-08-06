# WORLD-3303 | Hierarchical Travel + Corridor Probe

**Type:** Implementation ticket  
**Status:** Implemented  
**Epic:** WORLD-3300  
**Priority:** 137  
**Depends on:** WORLD-3302  

---

## 1. Intent

Bake **optimized pathfinding** into `pack_context` (`mode=travel` / `probe`):
agents must not Brownian-walk the atlas.

## 2. Behavior

| Mode | Input | Output |
|------|-------|--------|
| `travel` | `world_id` (landed), `from`/`to`/`dest` or `focus`, `policy` | Waypoints + dest hubs; `Travel_tokens`; η; `H(S)` |
| `probe` | same + `k` (default 1) | k-hop corridor loci only — never full dest continent dump |

- Meta-graph from crate/`Cargo.toml` path-deps among `crates/*`
- Documented bridges: `sast↔daemon`, `orchestrator↔daemon`, `orchestrator↔stream`
  (orchestrator is a virtual bridge stub — not a Cargo continent)
- Dijkstra / A\* (zero heuristic ≡ Dijkstra; σ hook stubbed for 3304) with policy:
  - `fast`: prefer token + hop cost
  - `safe`: upweight risk stub (bridges slightly riskier)
  - `hunt`: upweight benefit toward low-σ stub (σ=0.5 until 3304)
- Schema prefix once per world/session (R4); travel/probe do not re-bill after land

## 3. DoD / KPIs (real corpus)

- [x] Mean travel tokens ≤ 120 on all-pairs continent sample
- [x] Mean η = dest_continent_stream / travel_tokens ≥ 10
- [x] Example paths daemon→cache, sast→daemon, orch→stream succeed
- [x] Travel/B ≤ 0.05 on representative paths
- [x] Tests + evidence JSON; catalog → WORLD-3304
- [x] probe k=1 stays a corridor (`full_dest_dump=false`); `clamped=false`
- [x] `AUTONOMY_EDGE_TOOLS` byte-stable; `pack_context` still denied on edge

### Measured (Symbotree workspace, \(B=8000\), threshold=90, policy=fast)

| Metric | Value | Floor |
|--------|------:|------:|
| Continent pairs sampled | 15 (12 ring + 3 examples) | — |
| Mean **Travel\*** tokens | **99.20** | ≤ 120 |
| Max Travel\* | 116 | — |
| Mean **η** (dump/travel) | **568.57** | ≥ 10 |
| Max **Travel/B** | **0.0145** | ≤ 0.05 |
| daemon→cache / sast→daemon / orch→stream | ok (waypoints ≥ 2) | succeed |
| probe k=1 corridor | endpoints present; < full atlas | corridor |
| Schema prefix land→travel→probe | emitted once | R4 |
| `AUTONOMY_EDGE_TOOLS` | unchanged; `pack_context` denied on edge | C6 |

Evidence artifact: `docs/project-files/14-world/WORLD-3303-kpi-evidence.json`.

## 4. Implementation notes

- `crates/symbotree-daemon/src/world.rs` — meta-graph, Dijkstra, `pack_context_travel` /
  `pack_context_probe`; reuses land session (`WorldState`), hub packing, eviction helpers
- `platform::pack_context` match extended with `travel`|`probe`; `PackContextRequest`
  gains additive `policy` / `from` / `to` / `dest` / `k`
- MCP schema enum + policy fields; comprehend/edit/land/roam unchanged
- Travel\* = waypoints + dest hub rows + route meta (mirrors LAND_tokens discipline);
  dest hub bodies omitted (path + `stream_tokens` only)
- η honesty: `dest_continent_stream` ≈ max(hub×files, approx bytes/4 dump proxy)

## 5. MCP-strict evidence (this ticket)

Private plane only (not autonomy-edge). Note: private-plane source mount was
pre-3302 at session start (`world.rs` ENOENT); local 3302 substrate was read
verbatim for implementation; MCP tools still used for locate/evidence on
present remote paths.

| Tool | Use |
|------|-----|
| `pack_context` mode=`comprehend` | `platform.rs`, `mcp.rs`, `allowlist.rs`, `lib.rs` |
| `query_ast_node` | `PackContextRequest`, `pack_context`, `mcp_tools` |
| Forbidden mutators | unused |

## 6. Out of scope

Ontology/σ learning (3304); evolve/Merkle ratchet (3305); clinic (3306);
second MCP tool; edge `pack_context`.

## 7. Status

**WORLD-3303 done** → **next** WORLD-3304 (ontology + contextual sigma).
