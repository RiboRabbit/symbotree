# WORLD-3304 | Ontology + Contextual Goodness σ

**Type:** Implementation ticket  
**Status:** Implemented  
**Epic:** WORLD-3300  
**Priority:** 138  
**Depends on:** WORLD-3303  

---

## 1. Intent

Give the world **out-of-the-box intuition**: every locus carries kind κ,
properties Φ, affordances α, and contextual score

\[
\sigma(v\mid C)=\tanh(\mathbf{w}(C)^\top\mathbf{s}(v))\in(-1,1).
\]

## 2. Behavior

- Deterministic classifiers from Tree-sitter language, path/crate priors, and
  CACHE-203 mask signals (no LLM; no online \(\mathbf{w}\) learning — E1).
- Quest contexts: `explore`, `security`, `heal`, `latency` with fixed
  \(\mathbf{w}(C)\).
- `mode=quest` on the **same** `pack_context` tool (requires landed `world_id`
  + `context`/`quest` C); schema prefix once across land→quest (R4).
- LAND tints continents by mean σ; ROAM/TRAVEL optional bias \(e^{\beta\sigma}\)
  with \(\beta=0.35\) (eviction ≻ clamp still holds).
- Travel `hunt` uses real \(\sigma(v\mid C)\) of destination continents (3303
  `sigma_stub` removed).
- Honesty: `score`, `score_axes`, `context`, `confidence`, plus affordance
  hints that refuse illegal verbs (e.g. secret-masked → no `raw_pack`).

## 3. DoD / measured

- [x] Every land/roam/travel locus row includes κ + σ(C) for active context
- [x] Affordances gate illegal verbs in reply hints (secret → no raw pack)
- [x] Unit tests: σ under explore vs security can flip sign (no LLM)
- [x] `mode=quest` on landed world; schema prefix once land→quest
- [x] 3302 land floors hold: LAND*/B ≤ 0.35, hub_stream_cov ≥ 0.45
- [x] 3303 travel floors hold: Travel* ≤ 120, η ≥ 10, Travel/B ≤ 0.05
- [x] `AUTONOMY_EDGE_TOOLS` byte-stable; `pack_context` denied on edge
- [x] Catalog → WORLD-3305

### Measured (Symbotree workspace, \(B=8000\), threshold=90)

| Metric | Value | Floor |
|--------|------:|------:|
| LAND_tokens / LAND*/B | **1966** / **0.2457** | ≤ 0.35 |
| hub_stream_cov | **1.0** | ≥ 0.45 |
| Mean Travel* tokens | **99.20** | ≤ 120 |
| Mean η | **580.57** | ≥ 10 |
| Max Travel/B | **0.0145** | ≤ 0.05 |
| σ explore vs security (secret fixture) | sign flip | unit |
| Schema land→quest | emitted once | R4 |
| Edge `pack_context` | denied; tools unchanged | C6 |

Evidence: `docs/project-files/14-world/WORLD-3304-kpi-evidence.json`.

## 4. Implementation notes

- `crates/symbotree-daemon/src/ontology.rs` — κ/Φ/α, fixed \(\mathbf{w}(C)\),
  \(\sigma=\tanh(w^\top s)\), affordance gates, honesty helpers
- `world.rs` — land/roam/travel/probe locus enrichment; `pack_context_quest`;
  hunt cost uses real σ; Travel* mass stays 3303-compact (ontology is reply
  overlay)
- `platform.rs` — `PackContextRequest.context`/`quest`; `mode=quest` match
- `mcp.rs` — enum + context/quest schema fields
- `allowlist.rs` — WORLD-3304 edge freeze test; `AUTONOMY_EDGE_TOOLS` untouched

## 5. MCP-strict evidence (this ticket)

Private-plane `pack_context` / `query_ast_node` used for substrate reads.
CLOUD-1607 FS split still open; branch files were reachable this session —
prefer co-located daemon if remote ENOENT appears.

| Tool | Use |
|------|-----|
| `pack_context` mode=`comprehend` | `world.rs`, `platform.rs`, `mcp.rs`, `allowlist.rs` |
| `pack_context` mode=`edit` | `pack_context`, `pack_context_travel` |
| `query_ast_node` | `HorizonLocus` / `pack_context` / `mcp_tools` / `edge_cost` |
| Forbidden mutators | unused |

## 6. Out of scope

Online \(\mathbf{w}\) calibration (E1); evolve/Merkle ratchet (3305); clinic
(3306); second MCP tool; edge `pack_context`.

## 7. Status

**WORLD-3304 done** → **next** WORLD-3305 (diff evolve + Merkle H(S) ratchet).
