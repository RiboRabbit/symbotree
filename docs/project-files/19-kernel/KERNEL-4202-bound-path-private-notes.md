# KERNEL-4202 | bound_path_private

**Status:** pending  
**Epic:** KERNEL-4200  
**Catechism name:** `bound_path_private` (Set 5 §496, §498)  
**Priority:** 249  
**mcp_tools_new:** 0

---

## Aim

Apply-family tools never accept or construct filesystem path strings. `BoundPath` is constructible only in-kernel from the epoch path list. String conversion fails at compile time. MCP apply has **no** path field.

## Before / after

| Before | After |
|--------|-------|
| Apply-family tools accept or build path strings | `BoundPath` only from epoch list; string→path fails to compile; MCP apply has no path field |

## Design notes

- Type-system ticket (strongest kind): privacy modifier closes an escape class.  
- Clients address work by `node_id` / `digest_id` / locus — paths stay daemon-side.  
- Complements pathless-apply reds in Set 4.

## Acceptance

1. Rustc: external crate cannot build `BoundPath` from `String`.  
2. MCP schema for apply/surgery: no `path` argument (node_id/hash only).  
3. Soak: hostile path string in JSON → structured refuse (not silent coerce).  
4. Allowlist / edge unchanged.

## Paths (expected)

`crates/symbotree-daemon/src/` (newtype + MCP schema), surgery request types, schema tests

## Depends on

KERNEL-4201 (epoch list is the BoundPath factory input)
