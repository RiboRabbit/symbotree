# AGENT-3733 | r1b_cheap_first_signal

**Status:** arrived  
**Epic:** AGENT-3730  
**mcp_tools_new:** 0  
**Depends on:** AGENT-3731

---

## Aim

Encode CTXPACK-1802 R1b as a compiler signal, not taste:

- If the session will read **one** source file under **~2300** `approx_cl100k` tokens (~8 KB) and then answer → raw-read is cheaper (schema prefix tax).
- Else `pack_context` mode=comprehend.

`comprehend_known_file` cost estimate should branch on this. Do not shrink the static schema prefix (prefix stability is the cache).

## Non-goals

New MCP tool; dropping pack_context from private plane; changing the 1941-token prefix bytes.
