# AUTONOMY-1506 — Closed-Loop Autonomy: Cursor Agent, Verify & Promote

End-to-end Cursor-driven loop against the live AUTONOMY-1501 soak deployment:
**analyze → queue → heal → verify → promote**, with CI gates and no silent
`main` mutations.

## Dependencies

| Ticket | Role |
|--------|------|
| AUTONOMY-1501 | Live soak deployment (`soak-deploy.yml` / `soak_runtime.sh`) |
| AUTONOMY-1502 | Authenticated remote MCP/API (`--listen`, autonomy allowlist) |
| AUTONOMY-1504 | Durable heal queue (`list_heal_queue` / `ingest_heal_queue`) |
| AUTONOMY-1505 | Shadow Graph surgical self-heal (artifacts only; no main write) |

## Cursor drive (via AUTONOMY-1502 MCP)

Against a soak host with `symbotreed --listen … --allow-tools autonomy`:

1. `query_ast_node` / `run_sast_scan` — analyze
2. `ingest_heal_queue` / `list_heal_queue` — enqueue + query
3. `run_closed_loop` — closed-loop promote (dry-run default)
4. `list_promote_status` — inspect last promote status

From Cursor (or any MCP client), call `tools/call` with
`name=run_closed_loop` and arguments such as:

```json
{"demo": true, "dry_run": true, "apply": false}
```

```json
{"demo": true, "apply": true, "dry_run": false}
```

Then `list_promote_status` to inspect the durable status JSON.

CLI equivalents:

```bash
# Plan only
symbotree --format json closed-loop --demo --dry-run true --require-dod

# Sandbox PR artifacts
symbotree --format json closed-loop --demo --apply --require-dod

# Regression → clean rollback
symbotree --format json closed-loop --demo --apply --force-regression --require-dod
```

## Promotion path

| Step | Behavior |
|------|----------|
| Branch | `autonomy/heal-<item>` under `.symbotree/closed-loop-sandbox/branches/` |
| PR metadata | `PR_METADATA.json` (title/body/base=`main`/ci_gates) |
| CI gates | `fmt`, `clippy`, `test`, `sast` (from `ci.yml` + `sast-scan.yml`) |
| Merge block | `CI_GATES.json` marks regression → merge blocked |
| Rollback | Sandbox branch directory removed; durable fixtures untouched |
| Force-push main | **Always forbidden** (`force_push_main=false`) |

Optional OVERSEER-style compliance hooks emit
`.symbotree/closed-loop-sandbox/overseer/compliance-hook.json` for
OVERSEER-1401/1402 consumers. They do **not** replace OVERSEER audit tickets.

## Dress rehearsal (short soak)

Documented short path (CI / agent loop):

```bash
# Structural + CLI dry-run + apply sandbox + regression rollback
bash scripts/validate_closed_loop_pipeline.sh

# Or via Actions (short soak smoke + closed-loop)
gh workflow run closed-loop-promote.yml
```

Full multi-hour soak remains `soak-deploy.yml` (`soak_minutes=300`). The
closed-loop dress rehearsal uses a short soak window (or skips live soak with
`--skip-soak`) and focuses on Cursor → heal PR → CI verify → rollback.

### Success criteria

- Dry-run writes `plan.json` only (no `branches/` materialization)
- Apply writes `PR_METADATA.json` + healed file copies in the sandbox
- Forced regression deletes the sandbox branch and reports `rolled_back=true`
- `samples/heal-queue/poisoned_bug.c` (and peer fixtures) stay byte-identical
- `force_push_main` is always `false`

## SELFOPT-1704 Cursor iteration (private plane)

One full Cursor Web drive of this loop lives under the SELFOPT-1700 private
plane (not public Cloud Run):

- Runbook: [`../07-selfopt/SELFOPT-1704-one-full-cursor-self-heal-iteration.md`](../07-selfopt/SELFOPT-1704-one-full-cursor-self-heal-iteration.md)
- Agent prompt pack: [`../07-selfopt/SELFOPT-1704-agent-prompt-pack.md`](../07-selfopt/SELFOPT-1704-agent-prompt-pack.md)
- Structural smoke: `python3 scripts/smoke_full_heal_iteration.py --dry-run`
- Scripted CLI rehearsal: `bash scripts/run_full_heal_iteration.sh --with-cli`

Path: `ingest_heal_queue` → `run_closed_loop` (dry-run then apply sandbox) →
`list_promote_status` with `main_untouched`. Sandbox artifacts remain under
`.symbotree/closed-loop-sandbox/`; durable fixtures stay byte-identical.

## SELFOPT-1705 Gate evidence & promote discipline

After the SELFOPT-1704 sandbox heal PR exists, capture CI/QA evidence and
enforce promote discipline (still never force-push `main`):

| Gate | Workflow |
|------|----------|
| `fmt` / `clippy` / `test` | `.github/workflows/ci.yml` |
| `sast` | `.github/workflows/sast-scan.yml` |

Sandbox artifacts already include `PR_METADATA.json`, `CI_GATES.json`, and
optional `overseer/compliance-hook.json`. Rollback = close the PR and/or
revert/remove the sandbox branch — never force-push `main`.

- Runbook: [`../07-selfopt/SELFOPT-1705-gate-evidence-promote.md`](../07-selfopt/SELFOPT-1705-gate-evidence-promote.md)
- Agent prompt pack: [`../07-selfopt/SELFOPT-1705-agent-prompt-pack.md`](../07-selfopt/SELFOPT-1705-agent-prompt-pack.md)
- Structural smoke: `python3 scripts/smoke_gate_evidence_promote.py --dry-run`
- Validate: `bash scripts/validate_gate_evidence_promote.sh`

Public Cloud Run remains `autonomy-edge`. SELFOPT-1706 (`v0.0.1-rc3`) is
out of scope for this ticket.

## Out of scope

- BOOTSTRAP-702 runtime PGO rework
- Unattended force-push to `main`
- Disabling Z3/BMC/decoder gates
- Reworking AUTONOMY-1504 queue ingest/auth or AUTONOMY-1505 Shadow Graph internals
- Public unauthenticated MCP exposure
