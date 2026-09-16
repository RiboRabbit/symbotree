# CACHE-4403 local CircleCI-parity report

**When:** 2026-09-16T08:34:37Z  
**Branch:** `cursor/cache-4403-vault-wrap-session-pack-909f`  
**Implementation tip:** `7613fcc`  
**Parity target:** `.circleci/config.yml` — bootstrap → py-unit → rust → sast  
**Cloud CI:** not dispatched (billing)

`SYMBOTREE_WORKSPACE_SESSION` was unset for tests (Cloud Agents inherit `gha-*`).

## Verdict

**PASS** — CACHE-4403 closed as `not_applicable_in_memory`. Session packs stay process-local `Mutex<HashMap>` with no spill file; no ChaCha wrap of RAM; no AES-GCM; no AstCache SQLite cipher. Catalog `next_open(52/53/54)=null`, CACHE-4405 parked (not `next_open`), global `next_open=CACHE-4501` (not implemented). 4402/4404 soaks stay green.

## Gates

| Gate | Result | Notes |
|------|--------|-------|
| bootstrap ×2 | PASS | second_bootstrap_seconds=0 (idempotent skip) |
| ruff | PASS | `python/symbotree_orchestrator` |
| pytest unit (`not integration`) | PASS | 717 passed, 3 skipped (task-orchestrator bin not built), 18 deselected |
| cargo fmt --check | PASS | |
| cargo clippy -D warnings | PASS | `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0` |
| cargo test --workspace | PASS | daemon lib 562 passed; KERNEL-4201..4205 ok |
| KERNEL-4203 public-edge | PASS | 5 tests; clippy public-edge; `nm` mutator count 0 |
| differential SAST vs `origin/main` | PASS | finding_count=0 blocking=0 failed=0 on 6 changed sources |
| MCP `run_sast_scan` | PASS | failures=0 mcp_tools_new=0 |
| public allowlist vs main | PASS | `allowlist.rs` diff empty |

## Locked invariants held

- Cached blob remains STREAM; 4303 exact digest‖cutoff‖schema path unchanged.
- Near-match stays retrieval (`session_pack_reuse` hit/near/miss); surgery still requires H_node + node_id.
- `mcp_tools_new=0`; ErrorId cap 20; no AES-GCM; no public `autonomy-edge` widen.
- CACHE-4501 / CACHE-4502 / embeddings not implemented.
