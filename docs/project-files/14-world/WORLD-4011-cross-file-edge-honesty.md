# WORLD-4011 | Cross-file EXTRACTED / INFERRED / AMBIGUOUS edges

**Type:** Implementation ticket  
**Status:** Implemented (WORLD-4011). Cross-file EXTRACTED / INFERRED / AMBIGUOUS edges persist on CACHE-201 `edges.confidence`; roam/quest/travel emit `edge_honesty`.  
**Epic:** WORLD-3300 / research WORLD-4010  
**Depends on:** CACHE-201 `edges` table, PARSER-104 `CachedAsgEdge`, KERNEL-4201, WORLD-4010 research  
**Agent prompt:** [`WORLD-4010-agent-prompt-pack.md`](./WORLD-4010-agent-prompt-pack.md)

Not a new MCP tool. No new `pack_context` mode.

---

## 1. Intent

Graphify’s value is not HTML — it is **honest cross-file edges**. Symbotree already stores directed ASG edges with `from_path` / `to_path` (`CachedAsgEdge`; `replace_asg_edges` already allows endpoints in different files). Intra-file `call → function` edges exist in `StructuralGraph` (`include_call_edges`). What is missing is a **second pass** that resolves names into other files and stamps each edge:

| Confidence | Meaning | Traversable on quest/travel | Surgery bind |
|------------|---------|-----------------------------|--------------|
| `EXTRACTED` | Explicit in the source AST (import path, qualified call to a cached decl) | yes | yes, if hash+`node_id` of an endpoint |
| `INFERRED` | Name resolved uniquely in another file; no explicit import AST | yes after land (`world_id` present) | **never** |
| `AMBIGUOUS` | 0 or N>1 candidates | no | **never** |

Reply honesty (parallel to `context_loss`):

```json
"edge_honesty": {
  "extracted_n": 12,
  "inferred_n": 3,
  "ambiguous_n": 1
}
```

## 2. Behavior

1. After KERNEL-4201 parse/upsert of a file, run a second pass over unresolved call/import identifiers.
2. Lookup via the existing named-ident index (`query_ast_node` / OPT-query-ident). Persist hits as ASG rows with `edge_type` + **confidence**.
3. `pack_context` roam / quest / travel (landed `world_id`) may emit compact `op[calls]` / `op[imports]` markers. Default: EXTRACTED only. INFERRED only when `world_id` is set. AMBIGUOUS contributes to counts only.
4. `execute_ast_surgery` continues to require `hash` + `node_id`. A locator that came from an INFERRED/AMBIGUOUS edge is a structured refuse (`stale_hash` / new listed refuse code if needed — prefer an existing KERNEL-4204 id).

## 3. Reuse (do not rebuild)

- `crates/symbotree-cache/src/lib.rs` — `CachedAsgEdge`, `replace_asg_edges`, `asg_edges`
- `crates/symbotree-stream/src/rank.rs` — `StructuralGraph::from_ast` / `from_cache`, `include_call_edges`, `include_asg_edges`
- `crates/symbotree-daemon/src/world.rs` — `pack_context_roam`, `pack_context_travel`, `pack_context_quest`, `enrich_locus_row`
- Fixture style: existing cache ASG tests in `crates/symbotree-cache/tests/asg_boundary.rs`

## 4. DoD

- [x] Confidence column (or equivalent fail-closed field) on persisted non-`ast_child` edges
- [x] Two-file fixture: A calls `B::foo` with an explicit `use` → EXTRACTED; name-only unique hit → INFERRED; duplicate `foo` → AMBIGUOUS
- [x] Landed quest/travel/roam reply includes `edge_honesty`
- [x] Surgery on an INFERRED endpoint refuses
- [x] `mcp_tools_new=0`; `AUTONOMY_EDGE_TOOLS` byte-stable; maturity pin untouched
- [x] Evidence JSON + README row
- [x] Catalog → WORLD-4013 (symbol travel) only after this DoD is green

## 5. Out of scope

Leiden/god-nodes (4012), symbol-endpoint PromptIR (4013+3740), evolve `edge_delta` (4014), compact hints (3741), playbook fingerprints (3742), instincts (3743), MinHash (CACHE-4406), SCIP, Graphify/ECC vendoring, new MCP tools.

## 6. Status

**Implemented.** CACHE-201 `edges.confidence` (schema v9, fail-closed migrate). Second-pass resolver stamps EXTRACTED / INFERRED / AMBIGUOUS without a new MCP tool or pack_context mode. Landed roam/quest/travel replies carry `edge_honesty` + compact `op[calls]`/`op[imports]` (EXTRACTED default; INFERRED when `world_id` is set; AMBIGUOUS counts only). Surgery bind remains EXTRACTED/local `hash`+`node_id`.
