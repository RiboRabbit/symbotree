# WORLD-4013 | Quest/travel symbol endpoints via `query_ast_node`

**Type:** Implementation ticket  
**Status:** Implemented  
**Epic:** WORLD-3300 / research WORLD-4010  
**Depends on:** WORLD-4011, WORLD-3303, AGENT-3718  
**Agent prompt:** stacked after Gate 0 rebase of WORLD-4011 onto `main`

Not a new MCP tool. No new `pack_context` mode.

---

## 1. Intent

Graphify `shortest_path(source,target,max_hops)` rebinned onto existing
`pack_context` `mode=travel`. Continent Dijkstra (WORLD-3303) stays for crate
ids. When `from`/`to` (or dest/focus) are **symbol names** or `path::name`,
resolve each with `query_ast_node` to `(path, node_id, H_node)`, then walk
WORLD-4011 EXTRACTED edges (INFERRED only when `world_id` is set) inside the
dest corridor. WORLD-3303 still forbids a full dest dump.

Quest: keyword / `query_ast_node` name hit as the seed; travel `policy`
maps `fast`≈BFS, `hunt`≈DFS. Stop at an inner `token_budget` (2000) before
the response clamp so `clamped=false` is the common case.

## 2. Behavior

| Observation | Hop? | Surgery |
|-------------|------|---------|
| 1 EXTRACTED hit | yes | yes, if hash+`node_id` of an endpoint |
| 1 unique INFERRED hit after land | yes | **never** |
| 0 matches / `not_found` | no — AGENT-3718 named_miss comprehend of the file | never |
| N>1 / AMBIGUOUS (`collision()`) | no — named_miss; KERNEL-4204 `not_found` | never |

## 3. Reuse (do not rebuild)

- `world.rs` — `pack_context_travel` / `pack_context_quest` / `resolve_travel_endpoints`
- `platform.rs` — `query_ast_node`, `PackContextRequest`
- `cross_file.rs` — `EdgeConfidence`, `asg_edges`, ident index
- `mission_compiler.rs` — named_miss continuation (PromptIR connect/trace is AGENT-3740)

## 4. DoD

- [x] Symbol `path::name` endpoints resolve via `query_ast_node`
- [x] Fixture: `a.rs::caller` → `b.rs::foo` EXTRACTED; `unique_n` INFERRED after land; `collision` named_miss; missed name comprehend
- [x] Inner token_budget; `clamped=false`; no full dest dump
- [x] `mcp_tools_new=0`; `AUTONOMY_EDGE_TOOLS` byte-stable; maturity pin untouched
- [x] WORLD-3303 continent travel KPI still holds
- [x] Evidence JSON + README row

## 5. Out of scope

Leiden/god-nodes (4012), evolve `edge_delta` (4014), PromptIR connect/trace (3740),
compact hints (3741), playbook fingerprints (3742), instincts (3743), MinHash
(CACHE-4406), SCIP, Graphify/ECC vendoring, new MCP tools, L5 auto-merge.
