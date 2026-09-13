# KERNEL-4201 | one_parse_per_epoch

**Status:** implemented  
**Epic:** KERNEL-4200  
**Catechism name:** `one_parse_per_epoch` (Set 5 §468–§469, §496, §498)  
**Priority:** 248  
**mcp_tools_new:** 0

---

## Aim

One parse (and one walk) per `(file, contract, epoch)`. All other tools in that epoch memo-hit the same tree / reply stream. CI fails if `parse_count > 1` for the same triple **and the same masked digest**.

## Before / after

| Before | After |
|--------|-------|
| Same file/contract re-parses per tool (`parse_count > 1`) | `parse_count = 1` per `(file, contract, epoch, digest)`; memo hits elsewhere; CI red on regression |

## Council plan (MODE 1, settled)

Assumptions (not invented): charter + notes are authoritative; tip already warm-skips `upsert_parse` / Tree-sitter when masked `source_hash` matches (`CTXPACK-2102`, `OPT-query-warm-parse-skip`); no `parse_count` KPI existed; STREAM ranking math must not change; `mcp_tools_new=0`.

| Lens | Verdict |
|------|---------|
| Systems Architect | One ledger keyed by `(file, contract, epoch, digest)` is the invariant. Epoch = `session\|schema\|threshold` (threshold change is a new epoch, Set 1 §112). Contract = `pack:{mode}` or `query`. |
| Senior Dev | Reuse `open_cache` + masked digest skip. Do not add a second AST cache. Increment only at `parse_masked_source` call sites. |
| Algorithmic Master | Increment is O(1) amortized; map cap 256 with clear-on-overflow (same as warm-tree LRU). No STREAM / PageRank rewrite. |
| QA* | Falsifiable: two pack/query on unchanged bytes → `parse_count==1`. Touch-miss → new digest slot at 1. Same digest recorded twice → count 2 (CI red). |
| Security | No new MCP tool. No path-string surface. Epoch path list is in-process only (4202 factory input). |

Mechanism: process-local `ParseEpochLedger` in `parse_epoch.rs`. Pack comprehend/edit and `query_ast_node` stamp `parse_count` / `one_parse_per_epoch`. Edit previously re-parsed every call; it now warm-skips like comprehend.

Complexity: O(1) record/peek; O(k) epoch path set, k ≤ files observed.

Phase 0 → gate: ledger unit tests + pack/query integration. Full ticket: catalog + soak JSON + validator ship-order update.

Stress-test / where it breaks: isolated `TempDir` caches re-parse (correct: memo lives in the AstCache). Process restart drops the ledger (Ponytail ceiling). World-nav / surgery still parse on their own paths (upgrade after 4202). A simpler “just publish `parse_skipped`” would not give a CI-red `parse_count` per triple.

Hang-off: **4202** consumes `epoch_paths()` as the BoundPath factory. 4204 soaks replay against a stable epoch. 4205 `digest_id` can replace the in-process digest slot. 4203 ships last (plane track).

## Design notes

- Merge mechanisms under one law: memoized reply stream **and** reused tree (`reuse_tree_on_same_digest`) — one counter.  
- Epoch identity binds to session + observation contract (threshold, schema version, context kind).  
- Does **not** change STREAM ranking math.

## Acceptance

1. Unit: two `query_ast_node` / pack calls on unchanged file in one epoch → second is memo; `parse_count==1`.  
2. Touch-miss: bytes change → reparse allowed; new digest `parse_count==1`.  
3. Integration soak JSON: `one_parse_per_epoch: true` on happy path.  
4. Maturity pin unchanged; edge allowlist byte-stable.

## Paths

`crates/symbotree-daemon/src/parse_epoch.rs`, `crates/symbotree-daemon/src/platform.rs`, soak under `docs/project-files/19-kernel/`

## Depends on

KERNEL-4200 charter (docs only)

## Next (Ponytail)

KERNEL-4202 `bound_path_private`: `BoundPath` only from `epoch_paths()`; MCP apply drops the path field.
