# WORLD-3302 | World Session + `land` / `roam` Modes

**Type:** Implementation ticket  
**Status:** Implemented  
**Epic:** WORLD-3300  
**Priority:** 136  
**Depends on:** WORLD-3301  

---

## 1. Intent

Add a **world session** to `symbotreed` `pack_context`: first `land` builds a
budgeted atlas (continents + hubs); `roam` updates personalized attention and
refills the horizon under \(B\) without re-sending the schema prefix.

## 2. Behavior

| Mode | Input | Output |
|------|-------|--------|
| `land` | optional `budget_tokens`, `world_id` | Atlas L0–L1 + honesty (`coverage`, `LAND_tokens`, `hub_stream_cov`) + `H(S)` |
| `roam` | `focus[]` / paths, `world_id`, `since?` | Horizon patch ≤ residual \(B\); Approx-PPR guidance |

Pyramid default: \(\alpha=0.5623\), \(L=4\), residual θ=0.10 (tunable; measured below).

## 3. DoD / KPIs

- [x] `land` on Symbotree workspace: LAND_tokens/B ≤ 0.35, continent coverage = 1.0, hub_stream_cov ≥ 0.45
- [x] `roam` never exceeds \(B\); eviction when over; `clamped=false` on happy path
- [x] Schema prefix once per world/session (R4 / CTXPACK-1804 scope preserved)
- [x] Fixture + integration tests; allowlist: `autonomy` yes, `autonomy-edge` no
- [x] Catalog → WORLD-3303

### Measured (Symbotree workspace, \(B=8000\), threshold=90)

| Metric | Value | Floor |
|--------|------:|------:|
| Continents (Cargo crates) | 12 | coverage = 1.0 |
| Hubs selected | 13 | — |
| `LAND_tokens` | **1966** | — |
| **LAND\*/B** | **0.2457** | ≤ 0.35 |
| **hub_stream_cov** | **1.0000** | ≥ 0.45 |
| Continent coverage | **1.0** | = 1.0 |
| Land reply tokens (pre-schema) | 1586 | ≤ B; `clamped=false` |
| Pyramid | α=0.5623, L=4, θ=0.10 | guidance held |
| Schema prefix land→roam same `world_id` | emitted once | R4 |
| `AUTONOMY_EDGE_TOOLS` | unchanged; `pack_context` denied on edge | C6 |

Evidence artifact: `docs/project-files/14-world/WORLD-3302-kpi-evidence.json`.

## 4. Implementation notes

- `crates/symbotree-daemon/src/world.rs` — session registry (atlas \(\mathcal{A}\), horizon \(S\), \(H(S)\)), `land` / `roam`
- `platform::pack_context` match extended; `PackContextRequest` + MCP schema gain `world_id`, `since`, `H(S)`, `focus`
- Continents = `crates/*` with `Cargo.toml`; L1 hubs = crate `src/lib.rs` / `src/main.rs`
- Eviction by value density before reply exceeds residual \(B\) (schema headroom reserved)
- Reuses `serialize_ranked_cached` via `pack_file_at_threshold`

## 5. MCP-strict evidence (this ticket)

Private plane only (not autonomy-edge):

| Tool | Use |
|------|-----|
| `pack_context` mode=`comprehend` | `platform.rs`, `mcp.rs`, `allowlist.rs`, `session_accounting.rs`, stream rank/serialize |
| `pack_context` mode=`edit` | `pack_context`, `claim_schema_prefix`, `PackContextRequest`, `base_request` |
| `query_ast_node` | resolve `pack_context`, `PackContextRequest`, `claim_schema_prefix`, `mcp_tools`, `AUTONOMY_EDGE_TOOLS`, `apply_response_budget_clamp`, `serialize_ranked_cached` / `rank_symbol_stream` |

Forbidden mutators unused.

## 6. Out of scope

Travel A* (3303), ontology/σ (3304), diff merkle ratchet (3305), clinic (3306).

## 8. Operator guidance — schema prefix vs `world_id` (residual N5)

**Choice A (current WORLD semantics, preferred):** `world_id` aliases
`session_id` for both atlas/horizon/`H(S)` scoping **and** the once-per-session
STREAM-304 schema prefix claim (`claim_schema_prefix`).

Operators who land under a fresh `world_id` will re-bill the ~1.9k-token schema
prefix even if they already paid it under a different world in the same MCP
connection. To avoid re-bill: **reuse the same `world_id` / `session_id`** across
land → roam → travel → quest → evolve for one agent task.

Option B (optional `session_id` owning schema independently of `world_id`) is
deferred — not required while A remains honest and documented. No STREAM-304
schema text edits.