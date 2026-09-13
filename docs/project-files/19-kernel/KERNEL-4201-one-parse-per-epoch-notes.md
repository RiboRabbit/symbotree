# KERNEL-4201 | one_parse_per_epoch

**Status:** pending  
**Epic:** KERNEL-4200  
**Catechism name:** `one_parse_per_epoch` (Set 5 §468–§469, §496, §498)  
**Priority:** 248  
**mcp_tools_new:** 0

---

## Aim

One parse (and one walk) per `(file, contract, epoch)`. All other tools in that epoch memo-hit the same tree / reply stream. CI fails if `parse_count > 1` for the same triple.

## Before / after

| Before | After |
|--------|-------|
| Same file/contract re-parses per tool (`parse_count > 1`) | `parse_count = 1` per `(file, contract, epoch)`; memo hits elsewhere; CI red on regression |

## Design notes

- Merge mechanisms under one law: memoized reply stream **and** reused tree (`reuse_tree_on_same_digest`) — one counter.  
- Epoch identity must bind to session + observation contract (threshold, schema version, context kind) so a threshold change is a new epoch (Set 1 §112).  
- Does **not** change STREAM ranking math.

## Acceptance

1. Unit: two `query_ast_node` / pack calls on unchanged file in one epoch → second is memo; `parse_count==1`.  
2. Touch-miss: bytes change → reparse allowed; counter increments once.  
3. Integration soak JSON: `one_parse_per_epoch: true` on happy path.  
4. Maturity pin unchanged; edge allowlist byte-stable.

## Paths (expected)

`crates/symbotree-daemon/src/platform.rs`, session/epoch memo module, CI soak under `docs/project-files/19-kernel/`

## Depends on

KERNEL-4200 charter (docs only)
