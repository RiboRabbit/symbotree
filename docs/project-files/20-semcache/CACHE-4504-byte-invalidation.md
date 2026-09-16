# CACHE-4504 | byte_invalidation

**Status:** chartered (**parked**) — blocked on 4502  
**Epic:** CACHE-4500  
**Catechism name:** `byte_invalidation`  
**mcp_tools_new:** 0

---

## Aim

If an editor or other MCP tool changes file bytes, the next pack/query/apply sees a new masked `source_hash`. The code component of the composite key misses. No replay of intents from the old tree.

Prompt/model/policy identity is independent: unchanged bytes + changed prompt is still a miss (4503).
