# CircleCI product CI

**Status:** Active — replaces GitHub Actions for PR / push CI  
**Config:** [`.circleci/config.yml`](../../../.circleci/config.yml)

## Why

Private-repo GitHub Actions hit a spending / billing limit (`runner_id=0`,
jobs never start). Product CI therefore runs on **CircleCI**. GitHub workflow
files under `.github/workflows/` stay in-tree for structural gate checks and
emergency `workflow_dispatch`, but **automatic PR/push triggers are off**.

## Jobs

| Job | What it runs |
|---|---|
| `rust` | JDK + Node install, `cargo fmt --check`, `clippy -D warnings`, `cargo test --workspace` |
| `py-unit` | `clang`/`gcc` apt install, `ruff check`, unit `pytest` (`-m "not integration"`) in a venv |
| `bootstrap` | `scripts/bootstrap.sh` twice (idempotency) |
| `sast` | Release CLI build + differential SAST on changed sources |

### Concurrency

Jobs run **serially** (`bootstrap → py-unit → rust → sast`) so a near-empty
Free credit pool can complete cheaper jobs instead of blocking four concurrent
starts. Total credits for a green run are unchanged; peak concurrency is 1.
`sast` uses a **medium** Rust executor (not `large`) to cut burn further.
`rust` stays on `large` (medium OOMs on cold workspace clippy/test).

### Out of credits (`free-plan-no-credits-available`)

If every job fails instantly with **no steps**, CircleCI blocked the run before
checkout — this is **not** a product-test failure. Recovery:

1. [app.circleci.com](https://app.circleci.com) → **Organization Settings → Plan**
   for `RiboRabbit`: refill Free credits, raise any spending limit of 0, or upgrade.
2. Re-run the pipeline on the PR branch (or push a commit).
3. Confirm with the token: job `messages[].reason` should no longer be
   `free-plan-no-credits-available`.

Agents with `CIRCLECI_TOKEN` can diagnose:

```bash
curl -sS -H "Circle-Token: $CIRCLECI_TOKEN" \
  "https://circleci.com/api/v2/project/gh/RiboRabbit/symbotree/job/<N>" \
  | jq '.status, .messages'
```

Do **not** treat credit-blocked red checks as code regressions; run local parity
below until credits are restored.

## Connect the repo (one-time)

1. Sign in at [https://app.circleci.com](https://app.circleci.com) with the
   GitHub account that owns `RiboRabbit/symbotree`.
2. **Projects → Set Up Project** → select `symbotree` → use the existing
   `.circleci/config.yml` (fastest: “main” or this PR branch).
3. Grant CircleCI the GitHub Checks permission so PR status appears on the PR.
4. Optional: set a resource-class plan / credit limit under Organization Settings
   → Plan so rust/large jobs are covered.

After that, every push and PR on a branch with `.circleci/config.yml` triggers
the `ci` workflow.

## Reading private job logs (agents / local)

CircleCI job logs for this private project are not public. Cloud-agent /
developer environments that inject a `CIRCLECI_TOKEN` secret can query them
directly — no temporary webhook dumps.

```bash
# Who am I?
curl -sS -H "Circle-Token: $CIRCLECI_TOKEN" https://circleci.com/api/v2/me

# Latest pipelines on a branch
curl -sS -H "Circle-Token: $CIRCLECI_TOKEN" \
  'https://circleci.com/api/v2/project/gh/RiboRabbit/symbotree/pipeline?branch=main'

# Workflow → jobs for a pipeline id
curl -sS -H "Circle-Token: $CIRCLECI_TOKEN" \
  "https://circleci.com/api/v2/pipeline/<pipeline-id>/workflow"
curl -sS -H "Circle-Token: $CIRCLECI_TOKEN" \
  "https://circleci.com/api/v2/workflow/<workflow-id>/job"

# Optional: CircleCI CLI (same token)
#   echo "token: $CIRCLECI_TOKEN" > ~/.circleci/cli.yml   # host: https://circleci.com
#   export CIRCLECI_CLI_TOKEN="$CIRCLECI_TOKEN"
```

Do **not** re-add ephemeral `webhook.site` failure dumps unless actively
debugging a new red job with no token available.

## What still uses GitHub Actions

| Workflow | Trigger left | Reason |
|---|---|---|
| `release.yml` | tags + manual | GHCR / GitHub Release publish |
| `soak-deploy.yml` | manual / `workflow_call` only (no PR) | Long soak / GHCR deploy |
| `ci.yml` / `sast-scan.yml` / `devcontainer-ci.yml` / `closed-loop-promote.yml` | manual only | Emergency fallback; do not use for day-to-day CI |

To stop **all** GitHub Actions minutes (including releases), disable Actions in
the repo settings or delete those remaining workflows after a CircleCI release
path exists.

## Local parity

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pip install -e "./python/symbotree_orchestrator[dev]"
ruff check python/symbotree_orchestrator
PYTHONPATH=python/symbotree_orchestrator pytest -q python/symbotree_orchestrator/tests
bash scripts/bootstrap.sh && bash scripts/bootstrap.sh
```
