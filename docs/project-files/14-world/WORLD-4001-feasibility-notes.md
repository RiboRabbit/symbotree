# WORLD-4001 | BREF feasibility estimator — notes

**Status:** Implemented (Phase 0; no daemon ledger)  
**Evidence:** [`WORLD-4001-feasibility-evidence.json`](./WORLD-4001-feasibility-evidence.json)  
**Does not:** persist engrams; add MCP tools/modes; claim live \(K\)-agent Cursor wall-clock; run Hess/NLI.

## Ship shape

Python library + tests. No new MCP tool / `pack_context` mode.

| Piece | Path |
|-------|------|
| Closed-form + MC estimator | `python/symbotree_orchestrator/symbotree_orchestrator/bref_estimator.py` |
| Tests | `python/symbotree_orchestrator/tests/test_bref_estimator.py` |
| ADR | `WORLD-4001-architecture-adr.md` |
| Epic | `WORLD-4000-budgeted-repo-engram-field-epic.md` |

## How to recompute

```text
PYTHONPATH=python/symbotree_orchestrator python3 -m symbotree_orchestrator.bref_estimator
PYTHONPATH=python/symbotree_orchestrator python3 -m pytest python/symbotree_orchestrator/tests/test_bref_estimator.py
```

`emit_evidence(live_bytes=…)` is the JSON body (plus the live land/roam envelope merged in the committed evidence file).

## Pinned vs live bytes

Pinned rust+python bytes \(7\,053\,322\) were measured before this ticket's Python files landed. Live recount is allowed to grow; tests require \(\le 20\%\) drift so a tokenizer/repo explosion cannot silently invert B1.

## Next

**WORLD-4002** site engram ledger (daemon). Do not start it in this PR.
