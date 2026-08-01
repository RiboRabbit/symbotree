# Symbotree LangGraph Orchestrator

Plans and executes Symbotree engineering tickets from `agents/tickets.yaml`
(derived from EPIC-000 / the master sprint plan).

## Graph

```
load_catalog → select_next → plan_ticket → execute_ticket → verify_ticket
                     ↑                                         │
                     └──────────── (more work) ←───────────────┘
                                   │
                                   └→ done
```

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
