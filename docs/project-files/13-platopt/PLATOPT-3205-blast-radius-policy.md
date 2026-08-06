# PLATOPT-3205 | Blast-radius & heal policy governor

**Type:** Ticket  
**Epic:** PLATOPT-3200  
**Status:** Proposed  
**Depends on:** PLATOPT-3201

## Intent

Encode what the autonomous loop may touch: classifications, max files/intents, component allow/deny, and hard forbids (edge widen, force-push, STREAM reopen).

## Deliverables

- Machine-readable policy under `.symbotree/platopt-policy.json` (or equivalent)  
- Docs + tests refusing out-of-policy apply  
- Tie-in notes for `run_closed_loop` operators

## DoD

- [ ] Policy artifact committed  
- [ ] Tests cover deny cases  
- [ ] No MCP allowlist widening  
