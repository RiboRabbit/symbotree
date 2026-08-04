# MCPOPS-3001 | Local CI failure → heal queue ingest

**Type:** Implementation  
**Status:** Implemented  
**Epic:** MCPOPS-3000  
**Depends on:** CIOPS-2902 (event under checkout); AUTONOMY-1504 ingest surface  

---

## 1. Problem (measured)

`list_heal_queue` returned `total_in_queue: 0` while
`list_local_ci_runs` showed `lci-1785873720776` (and peers) with
`conclusion: failure`. Agents had logs via `get_local_ci_logs` but
`ingest_heal_queue` only accepted on-disk `ci_report` paths — no MCP bridge
from a local CI `run_id`.

## 2. Fix

1. On local CI **failure**, write durable
   `.symbotree-local-ci-failure.json` beside `act.log` (ci-report shape +
   run metadata).
2. Add `ingest_local_ci_failure` in bootstrap heal_queue (maps to `CiFlake`
   items; success/cancelled → noise).
3. Extend `ingest_heal_queue` MCP with:
   - `local_ci_run_id` — resolve registry run, ensure report, ingest
   - `local_ci_report` — optional path (same schema; offline / re-ingest)
4. Parse act log lines matching `Failure - <Job>` for multi-job flakes when
   present; otherwise one flake keyed by `run_id`.

## 3. Acceptance

- [x] Unit pins for `ingest_local_ci_failure` (fail enqueues, success noise)
- [x] MCP schema documents `local_ci_run_id` / `local_ci_report`
- [x] LangGraph `mcpops_validate` chunk for MCPOPS-3001
- [x] Catalog phase 19: 3001 implemented; next_open → MCPOPS-3002
- [ ] Live: `ingest_heal_queue({local_ci_run_id})` → `list_heal_queue` > 0
      (after cinf redeploy with a failed or fixture run)

## 4. Out of scope

Act env parity (3002); closed-loop apply (3003); bpftime (3004).
