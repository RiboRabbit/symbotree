# CACHE-4405 | embedding_ninth_park

**Status:** chartered (pending, parked / flag-off)  
**Epic:** CACHE-4400  
**Catechism name:** `embedding_ninth_park`  
**Park id:** PARK-E-1  
**Priority:** 264  
**mcp_tools_new:** 0  
**Depends on:** CACHE-4401

---

## Aim

Name and **refuse to ship** the note’s local vector-embedding nearest-neighbor layer as a v1 module. Functional-equivalence search is a ninth module (model weights, ANN index, a new miss class). Fit-or-displace: it does not displace walker, cache, session, mutator, gate, lexicon, catalog, or errors.

## Before / after

| Before | After |
|--------|-------|
| Unpriced “add embeddings” | Explicit park; validator red-greps embedding crates and MCP tool names |

## Why park (not later-this-phase)

- Source embeddings **are** the proprietary logic the note claims to hide.  
- Stream embeddings still need a local model, version pin, and a collision story vs `H_node`.  
- 4402 already covers **structural** near-miss (reorder) without weights.  
- Remote embeddings violate private-plane / no-cloud-weights doctrine.

## Gate to unpark (all required)

1. Weekly JSON: 4402 near-miss rate yellow **and** the misses are semantic (rename-across-files, algorithm swap), not sibling-order.  
2. Embed **STREAM markers only**, never source, never secrets.  
3. No new MCP tool (field on `pack_context` or internal index).  
4. Offline, local weights; CI `policy=fast` does not download models.  
5. Architect names this ticket only — no extra child.

Until then: **zero code**. This ticket’s “implementation” is the park + red greps in `semcache_validate`.

## Acceptance (park holds)

1. First-party manifests do not add `candle`, `ort`, `sqlite-vec`, `hnsw`, `usearch`, or cloud embed SDKs.  
2. Allowlists do not gain `semantic_search` / `embed_context`.  
3. `mcp_tools_new=0`.

## Next

Stop. Do not implement from the charter last-reply.
