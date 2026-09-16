# CACHE-4402 / CACHE-4404 local CircleCI-parity report

**When:** 2026-09-16T07:40:55Z  
**Branch:** `cursor/cache-4402-near-match-honesty-56f3`  
**Implementation tip:** `3b18725`  
**Parity target:** `.circleci/config.yml` — bootstrap → py-unit → rust → sast  
**Cloud CI:** not dispatched (billing)

`SYMBOTREE_WORKSPACE_SESSION` was unset for tests (Cloud Agents inherit `gha-*`). Restored after soak for MCP.

## Verdict

**PASS** — CACHE-4402 near-match retrieval index and CACHE-4404 `session_pack_reuse=near` soak locally. Catalog `next_open(52/53)=null`, global `next_open=CACHE-4403`. CACHE-4403 / CACHE-4501 not implemented.

## Gates

| Gate | Result | Notes |
|------|--------|-------|
| bootstrap ×2 | PASS | second_bootstrap_seconds=0 (idempotent skip) |
| ruff | PASS | `python/symbotree_orchestrator` |
| pytest unit (`not integration`) | PASS | 719 passed, 18 deselected |
| cargo fmt --check | PASS | |
| cargo clippy -D warnings | PASS | `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0` |
| cargo test --workspace | PASS | daemon lib 561 passed; KERNEL-4201..4205 ok |
| KERNEL-4203 public-edge | PASS | 5 tests; clippy public-edge; `nm` mutator count 0 |
| differential SAST vs `origin/main` | PASS | finding_count=0 blocking=0 failed=0 on 6 changed sources |
| MCP `run_sast_scan` | PASS | failures=0 mcp_tools_new=0 on `parse_epoch.rs` + `platform.rs` |
| public allowlist vs main | PASS | `allowlist.rs` diff empty |

## Locked invariants held

- Cached blob remains STREAM; near-match is retrieval, not identity.
- Exact CTXPACK-4303 digest‖cutoff‖schema path unchanged.
- Surgery still requires H_node + node_id.
- `mcp_tools_new=0`; ErrorId cap 20; no AES-GCM; no public `autonomy-edge` widen.
