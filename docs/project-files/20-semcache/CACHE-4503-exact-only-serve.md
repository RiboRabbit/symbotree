# CACHE-4503 | exact_only_serve

**Status:** chartered (**parked**) — blocked on 4502  
**Epic:** CACHE-4500  
**Catechism name:** `exact_only_serve`  
**mcp_tools_new:** 0

---

## Aim

Serve only on byte-equal composite keys. Near-match / LSH / embeddings of completions are runtime-disabled (kill criterion). Replay still goes through `decode_with_rollback` + live `H_node`+`node_id` (stale tree → miss, not force-apply).

## Acceptance

Soak: same code+prompt+model+policy → replay admitted; any one field changed → miss; near-match probe cannot serve.
