# `.symbotree/sigma-outcomes/` — E1 outcome stage root

**WORLD-3402 / WORLD-3403 / WORLD-3400.** Session- and local-plane writes for
labeled σ outcomes live here (CLOUD-1609 allowlist: `.symbotree/**`).

## Layout

| Path | Role |
|------|------|
| `docs/project-files/14-world/fixtures/sigma-outcomes/outcome.schema.json` | Canonical schema (committed) |
| `docs/project-files/14-world/fixtures/sigma-outcomes/seed-charter.jsonl` | Charter seed (8 rows) |
| `docs/project-files/14-world/fixtures/sigma-outcomes/bootstrap-corpus.jsonl` | WORLD-3402 bootstrap growth |
| `.symbotree/sigma-outcomes/*.jsonl` | Runtime corpus / splits / human ingest (local; gitignored) |
| `docs/project-files/14-world/WORLD-3402-ingest-report.json` | Ingest report (committed) |
| `.symbotree/sigma-weights-v1.json` | WORLD-3403 weight artifact (gitignored; **not** loaded yet) |
| `docs/project-files/14-world/WORLD-3403-training-report.json` | Offline training report (committed) |

## Ingest (WORLD-3402)

```bash
PYTHONPATH=python/symbotree_orchestrator \
  python3 scripts/sigma_outcome_ingest.py
```

Copies fixture JSONL into this directory, maps heal_queue / soak / clinic
trails when present, validates every row, writes `corpus.jsonl` +
`split-train.jsonl` / `split-held.jsonl` (holdout by `e1-held-*` world_id).

## Offline trainer (WORLD-3403)

```bash
PYTHONPATH=python/symbotree_orchestrator \
  python3 scripts/sigma_weight_train.py
```

Batch ridge/logistic per context \(C\) from `split-train.jsonl`, eval on
`split-held.jsonl` under the frozen fixed-policy snapshot from the ingest
report. Emits `.symbotree/sigma-weights-v1.json` + staged training report.
**Does not** load weights into the daemon (`weight_source` stays `fixed`).

## MCP bootstrap (live plane)

When `.symbotree/heal-queue.json` is empty, prefer MCP `ingest_heal_queue`
(samples) then `run_closed_loop` dry_run → write
`.symbotree/closed-loop-verify-trail.json`. Ingest maps these into
`heal_queue` / `closed_loop_verify` / `soak_ci` rows. Session FS may block
`pack_context` comprehend on agent-only branch files until staged.

## Honesty

- Runtime `weight_source` remains **fixed** (no daemon `sigma-weights` load yet;
  that is WORLD-3404, default-off).
- Label mass meeting ADR count floors ≠ Cal promote evidence (WORLD-3405).
- WORLD-3403 sets `promote_ready: false` even if held Cal beats \(w_0\) on a
  fixture-heavy corpus.
- Leave WORLD-3404/3405 and E5 parked until explicit unpark.
