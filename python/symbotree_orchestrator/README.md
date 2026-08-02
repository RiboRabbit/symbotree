# Symbotree LangGraph Orchestrator

Plans and executes Symbotree engineering tickets from `agents/tickets.yaml`
(derived from EPIC-000 / the master sprint plan).

## Graph

```
load_catalog → select_next → plan_ticket → execute_ticket → … → verify_ticket
                     │
                     └→ catalog_closure → done   (no open tickets / EPIC-000 closed)
```

When `select_next` finds no ACTIVE ticket, the async `catalog_closure` node
confirms `catalog.next_open() is None`, EPIC-000 priority order (47 tickets),
and critical invariant path presence. Apply-mode additionally fans a
representative CI-1004 / SETUP-004 dispatch smoke batch without blocking the
event loop.

`dispatch_parse` is an async node (PARSER-103): for `PARSER-10x` tickets run
with `--apply`, it awaits the `symbotree parse-batch` subprocess -- backed by
the Rust `ParserWorkerPool` (`crates/symbotree-parser/src/worker_pool.rs`) --
without blocking the graph's event loop.

`differential_scan` is an async node (CACHE-202): for `CACHE-20x` tickets run
with `--apply`, it fans a fixture batch out across concurrently awaited
`symbotree diff` subprocesses and collects the AST subtrees whose structural
hash changed against the SQLite cache. Concurrent scans share one cache file
safely thanks to CACHE-201's WAL + busy-timeout configuration.

`leak_audit` is an async node (CACHE-203): for `CACHE-203` run with
`--apply`, it fans `samples/secrets/` out across concurrently awaited
`symbotree mask --audit` subprocesses and fails the ticket if any credential
shape survives into the outbound payload. It checks twice -- the CLI's own
audit verdict, plus a Python-side pass that re-derives candidate plaintexts
from the fixtures and searches the CLI's stdout for them -- and never
records anything (`--no-vault`), so an audit leaves no key or vault file
behind.

All three nodes are no-ops for other tickets and for dry runs. Because the graph
contains async nodes, `run_orchestrator` drives it via
`run_orchestrator_async`/`app.ainvoke` under the hood while keeping its
existing synchronous call signature.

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
