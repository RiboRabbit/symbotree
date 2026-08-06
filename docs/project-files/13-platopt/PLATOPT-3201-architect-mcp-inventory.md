# PLATOPT-3201 | Architect MCP inventory playbook (crate matrix)

**Type:** Ticket  
**Epic:** PLATOPT-3200  
**Status:** Implemented  
**Depends on:** PLATOPT-3200 epic brief; private plane with `pack_context` (`autonomy` or `all`)

## Intent

MCP-strict L0 inventory of the entire first-party platform (§2.4 of the epic): batched `pack_context` comprehend + targeted `query_ast_node`. Produce durable inventory evidence JSON. No surgery, no edge changes.

## MCP-strict steps

1. `pack_context` batch crate entrypoints / critical modules  
2. Re-pack any `context_loss: true` at threshold 60 then 40  
3. `query_ast_node` for risk / hotspot names  
4. Write `PLATOPT-3201-inventory-evidence.json` (redacted)

## DoD

- [x] All §2.4 components appear in evidence  
- [x] `context_loss=false` after ladder (or documented irreducible)  
- [x] No public allowlist / STREAM-302 changes  

## Evidence

- `docs/project-files/13-platopt/PLATOPT-3201-inventory-evidence.json`
- Plane: local workspace `symbotreed` with `--allow-tools autonomy` (Cursor
  `symbotree-private-plane` MCP discovery failed this session; private UDS
  autonomy used instead of public Cloud Run edge).
- 28 files packed across 13 components; mean `reduction_ratio` ≈ 0.973;
  `context_loss_remaining` empty; no clamped batches.
- Hotspots resolved: `RawSQLExecution`, `rpc_handler`, `ToolAllowlist`,
  `autonomy_edge`, `simulate_ttft_us`, `decode_locally`, `decode_with_rollback`,
  `commit_cache_surgical`.
