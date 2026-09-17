# WORLD-4012 | Community tint + builtin-noise-filtered god-degree

**Type:** Implementation ticket  
**Status:** Implemented  
**Epic:** WORLD-3300 / research WORLD-4010  
**Depends on:** UNIFY-2400 StructuralGraph, WORLD-4011 EXTRACTED edges, SYMBODOC-3807 Cheeger sweep *shape*  
**Agent prompt:** Gate 0 rebase onto `main` after WORLD-4014 (`#419`)

Not a new MCP tool. No new `pack_context` mode. Continents stay crate atlas
(lease/merge/tenant). Community is a **tint / quest tie-break**.

---

## 1. Intent

Graphify Leiden communities + `god_nodes` rebinned onto existing land/roam/quest
hub JSON. Do **not** vendor graspologic / leidenalg / Graphify. Do **not** add
`get_community` / `god_nodes`. Do **not** replace continents with Leiden.

Stamp on hub / locus rows via existing `enrich_locus_row` /
`enrich_locus_row_compact`:

```json
{
  "community_id": "<stable id>",
  "cohesion": 0.0,
  "god_degree": 0,
  "god_degree_in_community": 0
}
```

## 2. Behavior

1. After a landed world has CACHE-201 nodes + ASG, build a file-collapsed
   [`StructuralGraph`](../../crates/symbotree-stream/src/rank.rs) of WORLD-4011
   EXTRACTED edges (INFERRED only when `world_id` is set). AMBIGUOUS never
   partitions and never binds surgery.
2. Partition with the in-tree Cheeger / Lanczos sweep shape from
   `crates/symbotree-decoder/src/symbodoc/conflict.rs` (`O(k|E|)`, Jacobi
   `n≤64`, Fiedler seed **42**). This is **not** a call into docs
   `project_conflicts`; SYMBODOC-3807 Cheeger stays default OFF on the claim
   pack path.
3. Too-small graphs (`n<2` or no traversable edges): omit `community_id`
   (no theater). Weak cuts (`h≥0.5`) stay one community with honest cohesion
   `1-h`. Never invent Leiden continents.
4. `god_degree` / `god_degree_in_community` use ASG endpoint degree after a
   small in-tree STREAM-label deny-list (Graphify `_BUILTIN_NOISE_LABELS`
   *idea*: str/int/Mock/Path/Any/…). Highest-degree builtin/mock labels must
   not win. This is a hub-bank **prior**, not a STREAM keep-set and not
   UNIFY-2401 `pagerank` wiring.
5. Quest: continent `σ` remains primary. Community cohesion /
   `god_degree_in_community` break ties only when continent scores compare
   equal. Continent `id` / `path` stay crate paths.
6. Extra hub JSON is bounded by the same Evict_B / `reply_cap` as
   land/roam/quest. Tint is stamped **after** Evict_B and omitted if it
   would overflow. `pack_hub` serializes land STREAM with an empty ASG
   slice so persisted EXTRACTED hops cannot inflate the next land; land then
   **does** `resolve_cross_file_edges` for community tint. Quest/roam may
   resolve as well. Zero `god_degree` fields are omitted (no theater on
   empty graphs). `H(S)` is still merkle of horizon path/tokens/body —
   tint does not ratchet the digest. Second land: `schema_emitted=false`.

## 3. Reuse (do not rebuild)

- `crates/symbotree-stream/src/rank.rs` — `StructuralGraph`, `from_cache`,
  degree / adjacency (`pagerank` unwired)
- `crates/symbotree-daemon/src/world.rs` — `enrich_locus_row`,
  `enrich_locus_row_compact`, land/roam/quest, `hub_bank`, `score_locus`
- `crates/symbotree-daemon/src/community.rs` — Cheeger sweep shape + tint index
- `crates/symbotree-cache` — `CachedAsgEdge`, `ident_of_node`,
  `resolve_cross_file_edges`
- `crates/symbotree-daemon/src/mcp.rs` — schema text only
- `samples/world-4011/{a,b,c}.rs` — A→B EXTRACTED; C `collision` AMBIGUOUS

## 4. DoD

- [x] Landed land/roam/quest hub JSON may carry `community_id` + `cohesion`
      and noise-filtered god-degree, bounded by Evict_B
- [x] Continents unchanged as crate atlas; community is tie-break only
- [x] Surgery still requires hash+`node_id` of an EXTRACTED/local node
- [x] Empty / single-file: no community theater; `H(S)` unchanged
- [x] `mcp_tools_new=0`; `AUTONOMY_EDGE_TOOLS` byte-stable (no `god_nodes`)
- [x] Fluency catalog `|P|≤32` unchanged; maturity pin untouched
- [x] SYMBODOC-3807 claim path still Cheeger default OFF
- [x] Evidence JSON + README row

## 5. Out of scope

PromptIR connect/trace (AGENT-3740), compact hints (3741), playbook
fingerprints (3742), instincts (3743), MinHash (CACHE-4406), SCIP,
Graphify HTML/wiki, ECC, new MCP tools, `pagerank` keep-set, Cheeger-on
docs, WORLD-4013/4014 reopen, L5 auto-merge.
