# Symbotree LangGraph Orchestrator

Plans and executes Symbotree engineering tickets from `agents/tickets.yaml`
(derived from EPIC-000 / the master sprint plan).

## Graph

```
load_catalog → select_next → plan_ticket → execute_ticket → dispatch_parse → verify_ticket
                     ↑                                                            │
                     └───────────────────────── (more work) ←─────────────────────┘
                                   │
                                   └→ done
```

`dispatch_parse` is an async node (PARSER-103): for `PARSER-10x` tickets run
with `--apply`, it awaits the `symbotree parse-batch` subprocess -- backed by
the Rust `ParserWorkerPool` (`crates/symbotree-parser/src/worker_pool.rs`) --
without blocking the graph's event loop. It is a no-op for other tickets and
for dry runs. Because the graph now contains an async node, `run_orchestrator`
drives it via `run_orchestrator_async`/`app.ainvoke` under the hood while
keeping its existing synchronous call signature.

## Usage

```bash
# From repo root
export PYTHONPATH=python/symbotree_orchestrator
python -m symbotree_orchestrator plan --phase 1
python -m symbotree_orchestrator status
python -m symbotree_orchestrator next
python -m symbotree_orchestrator execute --ticket SETUP-001 --dry-run
```

`execute` runs verification commands for implemented tickets (bootstrap, cargo
test, etc.). Pending tickets emit an actionable implementation plan without
mutating the repo unless `--apply` is set for known scaffolds.
