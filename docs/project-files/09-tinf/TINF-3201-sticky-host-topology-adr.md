# TINF-3201 | ADR: sticky host topology

**Type:** Ticket  
**Epic:** TINF-3200  
**Status:** Proposed  
**Depends on:** TINF-3200 epic brief

## Intent

Decide sticky private-plane host shape: GCE VM vs infra self-hosted Actions
runner vs hybrid. Compare cost and ops vs ephemeral `n1.yml`. Keep n1 as cold
fallback. Public edge unchanged.

## DoD

- [ ] Decision table in ADR (cost, Tailscale, bpftime durability, MCP URL stability)  
- [ ] Explicit: when sticky vs when n1  
- [ ] Secret model named (no tokens in git)  
- [ ] No public Cloud Run widen  
