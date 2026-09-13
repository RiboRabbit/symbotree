# KERNEL-4203 | public_bin_no_mutator

**Status:** pending  
**Epic:** KERNEL-4200  
**Catechism name:** `public_bin_no_mutator` (Set 5 §486 plane track, §496, §498)  
**Priority:** 252 (ship last in release — plane track)  
**mcp_tools_new:** 0

---

## Aim

Public edge binary cannot apply mutations even under misconfiguration. Proof is physical: `nm` shows zero mutator symbols; `SYMBOTREE_ALLOW_TOOLS=all` (or equivalent) cannot enable apply on the public bin.

## Before / after

| Before | After |
|--------|-------|
| Public apply prevented by allowlist (misconfigurable) | `nm` zero mutator symbols; env override cannot apply |

## Design notes

- Compile-out / link-out mutators from the edge artifact; private plane keeps them.  
- Runtime denylist remains defense-in-depth, not the sole gate.  
- Never set `SYMBOTREE_ALLOW_TOOLS=all` on public endpoints (existing treaty).

## Acceptance

1. CI job: `nm -C` (or rust-equivalent symbol audit) on edge binary → mutator symbol count == 0.  
2. Integration: with allow-all env forced, public bin still refuses apply.  
3. Private plane binary still runs dry_run/apply under unlock rules.  
4. `AUTONOMY_EDGE` list byte-stable or only shrinks.

## Paths (expected)

edge build features / `allowlist.rs`, CI symbol audit, Cloud Run image wiring docs

## Depends on

KERNEL-4202 (pathless apply reduces what must be linked)
