# Symbotree

Neuro-symbolic AST engineering platform.

Symbotree translates polyglot source into deterministic AST graphs, caches structural hashes in SQLite, compresses them into ranked symbol streams, validates LLM intent with Z3, and applies local AST surgery — never trusting the model to emit raw syntax.

## Current status

**Phase 1 (Foundation / DevX / CI)** is scaffolded and executable.  
**Phase 2 (Parser + Cache)** has a working baseline for Python / Rust / JavaScript.  
A **LangGraph orchestrator** plans and verifies tickets from `agents/tickets.yaml`.

## Quick start

```bash
# Toolchain smoke (SETUP-001 testing strategy)
bash scripts/bootstrap.sh
bash scripts/smoke_compile.sh

# Rust workspace
cargo test --workspace
cargo run -p symbotree-cli -- parse samples/hello/hello.py
cargo run -p symbotree-cli -- hash samples/hello/hello.py

# Differential scan: which cached AST subtrees does a re-parse invalidate?
cargo run -p symbotree-cli -- diff --refresh samples/diff/file_A.cpp

# Zero-trust masking: credentials are replaced with deterministic #CRED_*
# tokens at the parser boundary, and the audit fails if any shape survives.
cargo run -p symbotree-cli -- mask --audit samples/secrets/payments_service.py

# LangGraph orchestrator (EPIC-000 planner)
pip install -e python/symbotree_orchestrator
python -m symbotree_orchestrator status
python -m symbotree_orchestrator plan --phase 1
python -m symbotree_orchestrator next
```

Open in VS Code / Cursor and **Reopen in Container** (`.devcontainer/`) for full polyglot parity.

## Repository layout

| Path | Purpose |
|------|---------|
| `crates/` | Rust workspace (`parser`, `cache`, `cli`, `core`) |
| `python/symbotree_orchestrator/` | LangGraph ticket planner/executor |
| `agents/tickets.yaml` | Machine-readable EPIC-000 catalog |
| `.devcontainer/` | SETUP-001 universal Dev Container |
| `.github/workflows/` | CI-1001 / CI-1002 / CI-1004 |
| `docs/project-files/` | Canonical architecture & sprint `.docx` specs |
| `docs/architecture/CONTEXT.md` | Condensed architecture restore brief |

## Project planning documents

Start with:

1. [`docs/project-files/00-architecture/SPEC-SYMBOTREE-2026-V2-MASTER.docx`](docs/project-files/00-architecture/SPEC-SYMBOTREE-2026-V2-MASTER.docx)
2. [`docs/project-files/01-master-plans/EPIC-000-master-execution-roadmap.docx`](docs/project-files/01-master-plans/EPIC-000-master-execution-roadmap.docx)
3. [`docs/project-files/01-master-plans/master-sprint-plan-all-tickets.docx`](docs/project-files/01-master-plans/master-sprint-plan-all-tickets.docx)

Full index: [`docs/project-files/README.md`](docs/project-files/README.md)

## Roadmap phases (EPIC-000)

1. Foundation, DevX & quality gates
2. Core deterministic data pipeline (parser + SQLite cache)
3. Neuro-symbolic integration & execution (stream, engine, decoder, CLI)
4. Dynamic instrumentation, observability & CI
5. Self-hosting & domain adaptations (security, quant)
