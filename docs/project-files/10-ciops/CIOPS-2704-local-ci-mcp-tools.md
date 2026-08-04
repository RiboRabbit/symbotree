# CIOPS-2704 | Local CI MCP tools + ci-ops allowlist

**Type:** Implementation  
**Status:** Implemented  
**Epic:** CIOPS-2700  
**Depends on:** CIOPS-2703  

## Problem
Architects need MCP tools to start/query/cancel capacity-gated local CI.

## Fix
- `local_ci.rs` registry + handlers
- Tools: `run_local_ci`, `list_local_ci_runs`, `get_local_ci_run`, `get_local_ci_logs`, `cancel_local_ci_run`, `get_local_ci_capacity`
- Extend `CI_OPS_TOOLS` + `EDGE_MUTATOR_DENYLIST`; wire `mcp.rs` + `platform.rs`
- `remote_mcp.rs` ci-ops list pin

## Acceptance
- [x] Tools listed under `ci-ops`
- [x] Denied on `autonomy-edge`
- [x] Capacity refuse path returns snapshot
- [x] Remote Actions tools unchanged

## Out of scope
cinf YAML (2705), smoke (2706)
