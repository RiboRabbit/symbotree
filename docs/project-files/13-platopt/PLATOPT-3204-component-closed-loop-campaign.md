# PLATOPT-3204 | Component-wise closed-loop campaign

**Type:** Ticket  
**Epic:** PLATOPT-3200  
**Status:** Proposed  
**Depends on:** PLATOPT-3202; PLATOPT-3203 (soft — may skip probes if honesty-attested)

## Intent

Run MCP closed-loop across platform targets: dry-run then sandbox apply. Prefer `run_closed_loop` over raw surgery. Prove demo **and** platform (≥3 crates) modes.

## MCP-strict steps

1. `list_heal_queue`  
2. `run_closed_loop` `{dry_run:true, persist_status:true}`  
3. `list_promote_status` → assert `main_untouched`  
4. `run_closed_loop` `{apply:true, dry_run:false}` for sandbox artifacts  
5. `list_promote_status` again  
6. Optional gated `execute_ast_surgery` single-hash demo under `all`

## DoD

- [ ] Demo path green  
- [ ] Platform path ≥3 first-party crates  
- [ ] `force_push_main=false`, `main_untouched=true`  
- [ ] CI gates listed on promote plan  
