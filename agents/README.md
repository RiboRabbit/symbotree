# Agentic execution

This directory holds machine-readable inputs for autonomous builders.

| File | Purpose |
|------|---------|
| `tickets.yaml` | Ticket catalog (EPIC-000 closed + AUTONOMY-1500 Phase 6) with statuses and paths |
| `../python/symbotree_orchestrator` | LangGraph planner/executor |

## Quick start

```bash
export PYTHONPATH=python/symbotree_orchestrator
pip install -e python/symbotree_orchestrator
python -m symbotree_orchestrator status
python -m symbotree_orchestrator plan --phase 1
python -m symbotree_orchestrator next
python -m symbotree_orchestrator execute --ticket SETUP-001 --apply
```

Human-readable specs remain under `docs/project-files/`.
