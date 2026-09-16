# CACHE-4501 | ghost_completion_meter

**Status:** implemented — serve nothing; `gate_pass=false`  
**Epic:** CACHE-4500  
**Catechism name:** `ghost_completion_meter`  
**Priority:** 270  
**mcp_tools_new:** 0  
**Depends on:** CTXPACK-4305 (catalog order: after Phase 54)

---

## Aim

Compute `H(code_digest ‖ prompt_digest ‖ model_id ‖ policy_id)` on real private-plane turns. Log would-be hit/miss. Never replay. Never write ciphertext.

## Mechanism

- Hang-off: `parse_epoch.rs` process-local `HashMap<(model_id, policy_id), GhostCohort>` (cap 256). **Not** the STREAM `session_pack` map. **Not** the CACHE-4402 near-reuse map.
- `code_digest` is KERNEL-4205 `digest_id` (surgery stamp after `stamp_digest_id`).
- `prompt_digest` is SHA-256 of the surgery request identity (`target_name` ‖ `replacement_kind` ‖ hash ‖ `node_id`).
- Production `model_id` / `policy_id` default to `private-plane`.
- `execute_ast_surgery` (compiled out of `public-edge`) stamps `ghost_completion` and never sets surgery `applied` from this path (`ghost_applied=0`).
- Completions are not stored. No ChaCha wrap. No AES-GCM. No `retrieve_completion` tool.

## Soak (isolated cohort)

| Field | Value |
|-------|-------|
| `source` | `mock` (default; AGENT-3735) |
| `n` | 26 |
| hits | 4 |
| `would_hit_rate` | 4/26 ≈ 0.1538 |
| `model_id` / `policy_id` | unique soak ids |
| `applied` from this path | 0 |

20 unique first-seens plus two keys observed three times each. Code component uses KERNEL-4205 `digest_id` values from a live private-plane pack/query pair. This cohort is **mock-labeled**. Opt-in live turns (`SYMBOTREE_LIVE_MODEL=1`) stamp `source: live` on a **new** evidence file and must not overwrite these n/hits.

## Named promote threshold

Promote CACHE-4502 only when **both** hold:

- `n >= 50`
- `would_hit_rate >= 0.25`

This soak is below both floors → **`gate_pass=false`**. Stop at the meter is success.

## Local CI (2026-09-16, session unset)

CircleCI-parity on this machine: bootstrap ×2, ruff, pytest unit 725/18 deselected, `cargo fmt --all --check`, clippy `-D warnings` (`SIGMA_WEIGHTS_LOAD=0`), `cargo test --workspace` (daemon lib 565), KERNEL-4203 public-edge (5 tests + `nm==0`), differential SAST vs `origin/main` (`finding_count=0 blocking=0`), MCP `run_sast_scan` `failures=0` `mcp_tools_new=0`. Public `autonomy-edge` allowlist diff vs main is empty. Cloud CI was not dispatched.

## Acceptance

1. Evidence JSON with `n`, `would_hit_rate`, `source: mock|live`, claim_bound “ghost serves nothing”. Default file stays `source: mock`.  
2. Named promote threshold **and** explicit `gate_pass=false` (stop).  
3. No new MCP tool. KERNEL-4201..4205 soaks green.  
4. Completions are not stored in the STREAM pack table.

## Next

CACHE-4502–4505 stay **parked** (not `next_open`). Unpark 4502 only if a later soak clears the named floor **and** the user asks. CACHE-4405 stays parked.
