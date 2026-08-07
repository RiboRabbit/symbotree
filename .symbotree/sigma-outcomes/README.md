# `.symbotree/sigma-outcomes/` — E1 outcome stage root

**WORLD-3402 / WORLD-3400.** Session- and local-plane writes for labeled
σ outcomes live here (CLOUD-1609 allowlist: `.symbotree/**`).

## Layout

| Path | Role |
|------|------|
| `docs/project-files/14-world/fixtures/sigma-outcomes/outcome.schema.json` | Canonical schema (committed) |
| `docs/project-files/14-world/fixtures/sigma-outcomes/seed-charter.jsonl` | Charter seed (8 rows) |
| `docs/project-files/14-world/fixtures/sigma-outcomes/bootstrap-corpus.jsonl` | WORLD-3402 bootstrap growth |
| `.symbotree/sigma-outcomes/*.jsonl` | Runtime corpus / splits / human ingest (local; gitignored) |
| `docs/project-files/14-world/WORLD-3402-ingest-report.json` | Ingest report (committed) |

## Ingest (WORLD-3402)

```bash
PYTHONPATH=python/symbotree_orchestrator \
  python3 scripts/sigma_outcome_ingest.py
```

Copies fixture JSONL into this directory, maps heal_queue / soak / clinic
trails when present, validates every row, writes `corpus.jsonl` +
`split-train.jsonl` / `split-held.jsonl` (holdout by `e1-held-*` world_id).

## MCP bootstrap (live plane)

When `.symbotree/heal-queue.json` is empty, prefer MCP `ingest_heal_queue`
(samples) then `run_closed_loop` dry_run → write
`.symbotree/closed-loop-verify-trail.json`. Ingest maps these into
`heal_queue` / `closed_loop_verify` / `soak_ci` rows. Session FS may block
`pack_context` comprehend on agent-only branch files until staged.

## Honesty

- Runtime `weight_source` remains **fixed** (no `sigma-weights` load yet).
- Label mass meeting ADR count floors ≠ Cal promote evidence (WORLD-3405).
- Do **not** unpark WORLD-3403 trainer until the ingest report is green.
- Leave WORLD-3404/3405 and E5 parked.
