# CACHE-4402 | order_insensitive_near_match

**Status:** implemented  
**Epic:** CACHE-4400  
**Catechism name:** `order_insensitive_near_match`  
**Park id:** PARK-H-1  
**Priority:** 261  
**mcp_tools_new:** 0  
**Depends on:** CACHE-4401, CTXPACK-4305, COGARCH-3509, CTXPACK-4303

---

## Aim

When exact 4303 reuse misses because **sibling order** (or other ordered-but-IntentOp-equivalent shape) changed, look up a **retrieval** candidate from an order-insensitive op-set signature — the same family as COGARCH-3509 `aid` — and offer that STREAM as a **near** pack, never as identity.

## Before / after

| Before | After |
|--------|-------|
| Reorder of sibling decls → exact miss, full re-serialize | Exact miss preserved; optional near candidate from op-set index |

## Council plan (MODE 1, settled)

| Lens | Verdict |
|------|---------|
| Systems Architect | Second index, second type. Never write the signature into `nodes.hash`. |
| Senior Dev | Reuse 3509 “strip names, sort+dedup IntentOp set, SHA-256 prefix.” Hang off `parse_epoch` session ledger or a small sidecar map keyed by signature → `digest_id`. No new SQLite engine. |
| Algorithmic Master | Build O(n) expected; no pairwise graph iso; no MinHash bands as primary key. Collision = extra candidates, resolved by `node_id` if anyone edits. |
| QA* | Fixture: swap two sibling function defs; `H_node` root changes; exact reuse `miss`; near candidate present; surgery with the old file-root hash refuses or binds via query, never silently splices the neighbor. |
| Security | Index stores STREAM / digest ids, not source. Masking already ran. Public edge unchanged. |

## Acceptance

1. Exact 4303 path unchanged (same digest‖cutoff‖schema still `hit`).  
2. Reorder-only fixture yields `session_pack_reuse` ≠ `hit` (4404 will require `near`).  
3. No LSH crate; no second SHA algorithm if 3509 prefix length can be reused.  
4. `mcp_tools_new=0`; ErrorId cap 20; KERNEL-4201..4205 soaks green.  
5. Catalog `next_open(54)` advances to 4404.

## Paths (expected)

`crates/symbotree-daemon/src/parse_epoch.rs`, quotient signature helper as reused from COGARCH-3509 land path — **do not** fork a third signature.

## Local CI (2026-09-16, session unset)

CircleCI-parity on this machine: bootstrap ×2, ruff, pytest unit 719/18, `cargo fmt --all --check`, clippy `-D warnings` (`SIGMA_WEIGHTS_LOAD=0`), `cargo test --workspace`, KERNEL-4203 public-edge (5 tests + `nm==0`), differential SAST vs `origin/main` (`finding_count=0 blocking=0`), MCP `run_sast_scan` `failures=0` `mcp_tools_new=0`. Public `autonomy-edge` allowlist diff vs main is empty. Cloud CI was not dispatched.

## Next

CACHE-4404 `near_reuse_honesty` is implemented in the same PR. Next open is CACHE-4403 optional vault-wrap.
