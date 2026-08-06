# PLATOPT-3201 | Architect MCP inventory playbook (crate matrix)

**Type:** Ticket  
**Epic:** PLATOPT-3200  
**Status:** Proposed  
**Depends on:** PLATOPT-3200 epic brief; private plane with `pack_context` (`autonomy` or `all`)

## Intent

MCP-strict L0 inventory of the entire first-party platform (§2.4 of the epic): batched `pack_context` comprehend + targeted `query_ast_node`. Produce durable inventory evidence JSON. No surgery, no edge changes.

## MCP-strict steps

1. `pack_context` batch crate entrypoints / critical modules  
2. Re-pack any `context_loss: true` at threshold 60 then 40  
3. `query_ast_node` for risk / hotspot names  
4. Write `PLATOPT-3201-inventory-evidence.json` (redacted)

## DoD

- [ ] All §2.4 components appear in evidence  
- [ ] `context_loss=false` after ladder (or documented irreducible)  
- [ ] No public allowlist / STREAM-302 changes  
