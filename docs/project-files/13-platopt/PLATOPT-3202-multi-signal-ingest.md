# PLATOPT-3202 | Multi-signal ingest matrix (SAST / CI / soak / tests)

**Type:** Ticket  
**Epic:** PLATOPT-3200  
**Status:** Implemented  
**Depends on:** PLATOPT-3201

## Intent

Turn static and CI-class signals into durable heal-queue items via MCP only: `run_sast_scan` → `ingest_heal_queue` → `list_heal_queue`.

## MCP-strict steps

1. `run_sast_scan` on inventoried hot paths  
2. `ingest_heal_queue` with SAST / soak / test / CI artifacts  
3. `list_heal_queue` filtered by classification / component  
4. Affirm noise rejection for benign fixtures

## DoD

- [x] Queue contains classified items with owning component  
- [x] Evidence JSON shows ingest + list round-trip  
- [x] No source mutation outside queue JSON  

## Evidence

- `docs/project-files/13-platopt/PLATOPT-3202-ingest-evidence.json`
- Ticket-scoped queue: `.symbotree/platopt-3202-heal-queue.json` (queue JSON only; private-plane persist)
- SAST scan artifact: `.symbotree/platopt-3202-sast-scan.json`

## Outcome (2026-08-06)

- Signals: SAST + soak + CI flake + failing tests + telemetry + samples suite (known-bug fixture read into queue via `ingest_samples`; no first-party source write).
- 7 heal items, all `bug_fix`, components: daemon, parser, sast, engine, instrument, bootstrap.
- Benign re-ingest: `+0` items, `rejected_noise=4`; `benign_noise` not promoted.
- No surgery / closed-loop / probe attach / edge allowlist / STREAM-302 changes.
