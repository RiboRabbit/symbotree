# CACHE-4501 local CircleCI-parity report

**When:** 2026-09-16T09:37:23Z  
**Branch:** `cursor/cache-4501-ghost-completion-meter-273f`  
**Implementation tip:** `00ebfcf`  
**Parity target:** `.circleci/config.yml` — bootstrap → py-unit → rust → sast  
**Cloud CI:** not dispatched (billing)

`SYMBOTREE_WORKSPACE_SESSION` was unset for tests (Cloud Agents inherit `gha-*`). Restored afterward for MCP `run_sast_scan`.

## Verdict

**PASS** — CACHE-4501 ghost meter shipped; serve nothing (`ghost_applied=0`). Soak `n=26`, `would_hit_rate=4/26≈0.1538`, named floor `n>=50` and `would_hit_rate>=0.25` → **`gate_pass=false`**. Catalog `next_open(52/53/54/55)=null`, CACHE-4405 parked (not `next_open`), CACHE-4502–4505 parked (stop at the meter). 4402/4403/4404 soaks stay green.

## Gates

| Gate | Result | Notes |
|------|--------|-------|
| bootstrap ×2 | PASS | second_bootstrap_seconds=0 (idempotent skip) |
| ruff | PASS | `python/symbotree_orchestrator` |
| pytest unit (`not integration`) | PASS | 725 passed, 18 deselected |
| cargo fmt --check | PASS | |
| cargo clippy -D warnings | PASS | `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0` |
| cargo test --workspace | PASS | daemon lib 565 passed; KERNEL-4201..4205 ok |
| KERNEL-4203 public-edge | PASS | 5 tests; clippy public-edge; `nm` mutator count 0 |
| differential SAST vs `origin/main` | PASS | finding_count=0 blocking=0 failed=0 on 8 changed sources |
| MCP `run_sast_scan` | PASS | failures=0 mcp_tools_new=0 |
| public allowlist vs main | PASS | `allowlist.rs` diff empty |

## Locked invariants held

- Cached blob remains STREAM; 4303 exact digest‖cutoff‖schema path unchanged.
- Near-match stays retrieval (`session_pack_reuse` hit/near/miss); surgery still requires H_node + node_id.
- Ghost meter is a separate in-process key set; never writes ciphertext; never mixes with `session_pack`.
- `mcp_tools_new=0`; ErrorId cap 20; no AES-GCM; no public `autonomy-edge` widen; no `retrieve_completion` tool.
- CACHE-4502 / embeddings not implemented.
