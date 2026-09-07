# Agent Playwright suite

Scripted browser tests for Cloud Agents. This tree is **not** part of
CircleCI / Cargo product CI.

| App | Default URL | Notes |
|---|---|---|
| Carbn Console (`apps/loan-id-resolver`) | `http://127.0.0.1:18501` | FastAPI SPA. Smoke tests do not need cluster credentials. |
| Story Canvas (`apps/story-canvas`) | `http://127.0.0.1:18765` | stdlib host. |

## Install (once per machine)

```bash
bash scripts/install_playwright.sh
# Linux VMs without browser libs:
bash scripts/install_playwright.sh --with-deps
```

## Run

```bash
bash scripts/run_playwright.sh
bash scripts/run_playwright.sh --project loan-id-resolver
bash scripts/run_playwright.sh --project story-canvas
```

Against a server you already started:

```bash
LOAN_ID_RESOLVER_URL=http://127.0.0.1:8501 bash scripts/run_playwright.sh --project loan-id-resolver
STORY_CANVAS_URL=http://127.0.0.1:8765 bash scripts/run_playwright.sh --project story-canvas
```

Record a new flow:

```bash
# start the app first, then:
npm --prefix e2e run codegen:loan
npm --prefix e2e run codegen:canvas
```

Add specs under `e2e/tests/`. Keep product-CI off this folder.
