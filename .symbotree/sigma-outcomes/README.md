# `.symbotree/sigma-outcomes/` — E1 outcome stage root

**WORLD-3402 / WORLD-3403 / WORLD-3406 / WORLD-3400.** Session- and local-plane
writes for labeled σ outcomes live here (CLOUD-1609 allowlist: `.symbotree/**`).

## Layout

| Path | Role |
|------|------|
| `docs/project-files/14-world/fixtures/sigma-outcomes/outcome.schema.json` | Canonical schema (committed) |
| `docs/project-files/14-world/fixtures/sigma-outcomes/seed-charter.jsonl` | Charter seed (8 rows) |
| `docs/project-files/14-world/fixtures/sigma-outcomes/bootstrap-corpus.jsonl` | WORLD-3402 bootstrap growth |
| `docs/project-files/14-world/fixtures/sigma-outcomes/maturity-3406-corpus.jsonl` | WORLD-3406 non-fixture maturity (excluded from default 3402 ingest) |
| `.symbotree/sigma-outcomes/*.jsonl` | Runtime corpus / splits / human ingest (local; gitignored) |
| `docs/project-files/14-world/WORLD-3402-ingest-report.json` | Ingest report (committed) |
| `.symbotree/sigma-weights-v1.json` | WORLD-3403 weight artifact (gitignored; **not** loaded by default) |
| `.symbotree/sigma-weights-maturity-v1.json` | WORLD-3406 authorized maturity prior (**committed** as of COGARCH-3508; default-on load) |
| `docs/project-files/14-world/fixtures/sigma-weights-maturity-v1.json` | Canonical committed copy for plane checkout / embed |
| `docs/project-files/14-world/WORLD-3403-training-report.json` | Phase 29 offline training report (committed; authority echo) |
| `docs/project-files/14-world/WORLD-3406-*.json` | Phase 30 maturity + dry re-eval evidence |

## Ingest (WORLD-3402)

```bash
PYTHONPATH=python/symbotree_orchestrator \
  python3 scripts/sigma_outcome_ingest.py
```

Copies fixture JSONL into this directory (skips `maturity-*.jsonl`), maps
heal_queue / soak / clinic trails when present, validates every row, writes
`corpus.jsonl` + `split-train.jsonl` / `split-held.jsonl` (holdout by
`e1-held-*` world_id).

## Offline trainer (WORLD-3403)

```bash
PYTHONPATH=python/symbotree_orchestrator \
  python3 scripts/sigma_weight_train.py
```

Batch ridge/logistic per context \(C\) from `split-train.jsonl`, eval on
`split-held.jsonl` under the frozen fixed-policy snapshot from the ingest
report. Emits `.symbotree/sigma-weights-v1.json` + staged training report.
**Does not** load weights into the daemon (`weight_source` stays `fixed`).

## Corpus maturity + dry re-eval (WORLD-3406)

```bash
PYTHONPATH=python/symbotree_orchestrator \
  python3 scripts/sigma_corpus_maturity.py
```

Merges base ingest with `maturity-3406-corpus.jsonl` (heal_queue /
closed_loop_verify / soak_ci / human). If fixture share < 0.40 and count
floors hold, authorizes one dry retrain → `WORLD-3406-training-report.json` +
`.symbotree/sigma-weights-maturity-v1.json`, then re-runs the 3405 gate logic.
`WORLD-3403-training-report.json` remains the Phase 29 authority echo.
`SYMBOTREE_SIGMA_WEIGHTS_LOAD` stays default **OFF**. Does **not** open E5.

## MCP bootstrap (live plane)

When `.symbotree/heal-queue.json` is empty, prefer MCP `ingest_heal_queue`
(samples) then `run_closed_loop` dry_run → write
`.symbotree/closed-loop-verify-trail.json`. Ingest maps these into
`heal_queue` / `closed_loop_verify` / `soak_ci` rows. Session FS may block
`pack_context` comprehend on agent-only branch files until staged
(CLOUD-1608 local ok).

## Honesty

- Runtime `weight_source` is **calibrated:\<hash\>** when load is enabled (COGARCH-3505
  default-on) and a valid maturity/v1 artifact is found on search roots or via
  the COGARCH-3508 embedded prior; explicit `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`
  restores **fixed** (ADR D7).
- Label mass meeting ADR count floors ≠ Cal promote evidence (WORLD-3405).
- WORLD-3403 sets `promote_ready: false` on fixture-heavy corpus.
- WORLD-3406 may stamp `promote_ready: true` only when ADR D4 floors pass on
  non-fixture-heavy held evidence; E5 stays sandbox-human-merge (COGARCH-3506).
- Deploy honesty (COGARCH-3508): agent `.symbotree` alone is not plane proof —
  refresh/rebuild required for live hubs.
