# PLATOPT-3202 | Multi-signal ingest matrix (SAST / CI / soak / tests)

**Type:** Ticket  
**Epic:** PLATOPT-3200  
**Status:** Proposed  
**Depends on:** PLATOPT-3201

## Intent

Turn static and CI-class signals into durable heal-queue items via MCP only: `run_sast_scan` → `ingest_heal_queue` → `list_heal_queue`.

## MCP-strict steps

1. `run_sast_scan` on inventoried hot paths  
2. `ingest_heal_queue` with SAST / soak / test / CI artifacts  
3. `list_heal_queue` filtered by classification / component  
4. Affirm noise rejection for benign fixtures

## DoD

- [ ] Queue contains classified items with owning component  
- [ ] Evidence JSON shows ingest + list round-trip  
- [ ] No source mutation outside queue JSON  
