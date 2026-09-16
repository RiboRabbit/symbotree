# AGENT-3735 | live_model_soak_label

**Status:** pending  
**Epic:** AGENT-3730  
**mcp_tools_new:** 0  
**Depends on:** AGENT-3730, CACHE-4501

---

## Aim

Keep `MockBackend` as default. Opt-in live private-plane turns (`SYMBOTREE_LIVE_MODEL=1` or equivalent) may collect a **new** CACHE-4501 evidence JSON labeled `source: mock|live`. Rank-1 still holds (no raw source to the remote model). Ghost still serves nothing.

Do **not** implement CACHE-4502. Unpark 4502 only if a later **live** soak clears `n≥50` and `would_hit_rate≥0.25` **and** the user asks.

## Non-goals

Completion store; `retrieve_completion`; public-edge model replay; AES-GCM.
