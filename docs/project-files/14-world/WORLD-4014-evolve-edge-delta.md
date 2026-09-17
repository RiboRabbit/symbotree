# WORLD-4014 | Evolve `edge_delta` (PR blast radius without GitHub)

**Type:** Implementation ticket  
**Status:** Implemented  
**Epic:** WORLD-3300 / research WORLD-4010  
**Depends on:** WORLD-3305, WORLD-4011  
**Agent prompt:** Gate 0 rebase onto `main` after WORLD-4011 / 4013 / ENGINE-405 / rust-gate CI

Not a new MCP tool. No new `pack_context` mode.

---

## 1. Intent

Graphify `graph_diff` / `get_pr_impact` rebinned onto existing `pack_context`
`mode=evolve`. Evolve already reports path add/retain/remove, `changed_subtree_roots`,
`patch` / `patch_tokens` / `patch_over_B`, `prior_H(S)`, `H(S)`. WORLD-4014 adds a
**second field** on that same reply:

```json
"edge_delta": {
  "extracted_added": [],
  "inferred_added": [],
  "extracted_removed": []
}
```

Fuel is the git/working-tree vs CACHE structural Δ evolve already computes. Do
not call GitHub. Do not add `list_prs` / `triage_prs`.

## 2. Behavior

1. Snapshot CACHE-201 ASG edges before the evolve upsert loop.
2. After watched-path parse/upsert (with ident source so the second pass can
   resolve names) call `resolve_cross_file_edges` and re-read `asg_edges`.
3. Diff by `(from_path, from_node_id, to_path, to_node_id, confidence)`.
4. Emit EXTRACTED added/removed as identity hops. INFERRED added only when
   `world_id` is set (evolve already requires land). AMBIGUOUS never appears in
   hop lists (counts-only `ambiguous_n`).
5. Bound serialized `edge_delta` by remaining Evict_B / `reply_cap` and
   `CROSS_FILE_EDGE_EMIT_CAP` (prefer EXTRACTED). Truncation keeps honesty
   `extracted_added_n` / `inferred_added_n` / `extracted_removed_n`.
6. Empty Δ stays H(S)-idempotent with zero `edge_delta` lists.
7. Surgery still requires `hash`+`node_id` of an EXTRACTED/local node.
   INFERRED hops are honesty-only — never `execute_ast_surgery` targets.

Hop endpoints: `(from_path, from_node_id, from_hash, to_path, to_node_id,
to_hash, edge_type, confidence)`.

## 3. Reuse (do not rebuild)

- `world.rs` — `pack_context_evolve`, `attach_cross_file_edge_honesty`,
  `enrich_locus_row_compact`, WORLD-3305 evolve tests
- `symbotree-cache` — `CachedAsgEdge`, `AstCache::asg_edges`,
  `resolve_cross_file_edges`, `diff_parse_with`
- `cross_file.rs` — `EdgeConfidence`, honesty counts
- `mcp.rs` — evolve schema text only (document `edge_delta`; no new tool)
- `samples/world-4011/{a,b,c}.rs` — A calls `B::foo` EXTRACTED; `unique_n`
  INFERRED; `collision` AMBIGUOUS

## 4. DoD

- [x] Landed evolve reply carries `edge_delta` with EXTRACTED add/remove
      (optional INFERRED added) bounded by Evict_B
- [x] Empty Δ is H(S)-idempotent with zero `edge_delta`
- [x] AMBIGUOUS omitted from `extracted_*` / `inferred_added` lists
- [x] INFERRED hops never `allows_surgery_bind`
- [x] WORLD-3305 empty/non-empty H(S) ratchet and patch/B KPI still pass
- [x] `mcp_tools_new=0`; `AUTONOMY_EDGE_TOOLS` byte-stable; maturity pin untouched
- [x] Evidence JSON + README row
- [x] Fluency catalog `|P|≤32` unchanged

## 5. Out of scope

Leiden/god-nodes (4012), PromptIR connect/trace (3740), compact hints (3741),
playbook fingerprints (3742), instincts (3743), MinHash (CACHE-4406), SCIP,
Graphify/ECC vendoring, new MCP tools, GitHub `list_prs` / `triage_prs`,
working-tree mtime watch (WORLD-4010 §3.6), L5 auto-merge.
