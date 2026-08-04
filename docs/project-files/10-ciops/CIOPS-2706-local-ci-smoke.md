# CIOPS-2706 | Local CI smoke + LangGraph validate

**Type:** Implementation  
**Status:** Implemented  
**Epic:** CIOPS-2700  
**Depends on:** CIOPS-2705  

## Problem
Need offline/smoke validation that local CI MCP tools + capacity path exist, plus LangGraph chunks for the epic.

## Fix
- `scripts/smoke_local_ci_mcp.py`
- Graph node `local_ci_validate` (noop for other tickets)
- Catalog phase 16 closure assertions

## Acceptance
- [x] Smoke script checks tools + capacity tool call shape
- [x] LangGraph noop for non-CIOPS-270x
- [x] Phase 16 tickets marked implemented

## Out of scope
Live Tailscale session evidence (optional operator follow-up)
