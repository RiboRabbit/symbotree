# PLATOPT-3204 | Component-wise closed-loop campaign

**Type:** Ticket  
**Epic:** PLATOPT-3200  
**Status:** Implemented  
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

- [x] Demo path green  
- [x] Platform path ≥3 first-party crates  
- [x] `force_push_main=false`, `main_untouched=true`  
- [x] CI gates listed on promote plan  

## Evidence

- `docs/project-files/13-platopt/PLATOPT-3204-campaign-evidence.json`
- `docs/project-files/13-platopt/PLATOPT-3204-heal-queue-snapshot.json`

### Campaign targets

| Crate | Component | Why |
|-------|-----------|-----|
| `symbotree-daemon` | daemon | 3201/3202 hot path |
| `symbotree-instrument` | instrument | 3202/3203 probe→queue |
| `symbotree-engine` | engine | 3201/3202 ring-buffer signal |
| `symbotree-decoder` | decoder | 3201/3202 surgical install consumer |

### Result (MCP-strict)

- **Demo:** `run_closed_loop` dry_run → apply-sandbox; `main_untouched=true`, `force_push_main=false`, CI gates `[fmt, clippy, test, sast]`.
- **Platform:** ticket-scoped `.symbotree/platopt-3204-heal-queue.json` (seeded from 3202 + addressable DoD fixtures; 3202/3203 unclobbered). Components daemon / engine / instrument / parser (≥3). dry_run → apply-sandbox with same asserts.
- **Optional surgery:** skipped — closed-loop satisfied DoD.
- **Public edge:** unchanged. No STREAM-302 reopen. No L5 merge.
