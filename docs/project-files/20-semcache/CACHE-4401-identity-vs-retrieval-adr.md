# CACHE-4401 | identity_vs_retrieval_adr

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted — implemented (charter)  
**Epic:** CACHE-4400  
**Catechism name:** `identity_vs_retrieval_adr`  
**Priority:** 260  
**mcp_tools_new:** 0  
**Depends on:** CACHE-202, CTXPACK-1803, CTXPACK-4303, KERNEL-4205, COGARCH-3509, CACHE-203

---

## 0. Assumptions

1. The external note is a **gap prompt**, not a greenfield spec.  
2. Surgery, stale-hash refuse, and Merkle invalidation require an **exact** ordered structural identity.  
3. Pack reuse may offer a **second**, lossy index for “find a similar STREAM” without changing identity.  
4. One AEAD is already in-tree (ChaCha20-Poly1305). A second AEAD is a ninth-module smell.  
5. `mcp_tools_new=0`. Public edge stays inspect-only.

---

## 1. Problem

The note collapses three jobs onto one SHA-256:

1. **Identity** — is this the same AST node / file root?  
2. **Invalidation** — did meaning-bearing text change?  
3. **Retrieval** — is there a cached context close enough to skip a re-pack or a re-prompt?

Symbotree already split (1) and (2) into `H_node` vs `content_hash`. The note’s LSH/vector fallbacks would smash (1) and (3) back together and make `execute_ast_surgery` aim at a neighbor.

---

## 2. Decisions

| Id | Decision | Owner lens |
|----|----------|------------|
| D1 | **Two-key law.** Identity = `H_node` + `node_id` (+ `content_hash` when witnessing). Retrieval keys are a different type and must not type-pun into surgery `hash`. | Systems Architect |
| D2 | Keep CACHE-202 SHA-256 Merkle `H_node` (ordered children). Child-order sensitivity is required, not a defect. | Algorithmic Master |
| D3 | Exact pack reuse stays CTXPACK-4303 (`digest_id` ‖ cutoff ‖ schema). Do not widen that key with LSH. | Senior Dev |
| D4 | Near-match (4402) reuses COGARCH-3509 **order-insensitive IntentOp-set** signatures. It is a retrieval index beside the cache, not a new hash algorithm for `nodes.hash`. | Systems Architect |
| D5 | Do **not** add AES-GCM. Any at-rest wrap of session-pack payloads (4403) reuses `SecretVault` ChaCha20-Poly1305. | Security |
| D6 | Do **not** encrypt the AST SQLite file in-process. Catechism §447: host disk encryption. | Security |
| D7 | No new MCP tool. Near-match surfaces as honesty fields on existing `pack_context` replies (`session_pack_reuse=near`). | Product / Fluency |
| D8 | Parser remains polyglot. Python is one grammar, not the product boundary. | Senior Dev |

---

## 3. Consequences

- Declaration reorder: `H_node` miss (correct); 4402 may return a near STREAM; 4404 stamps `near`; surgery still requires `query_ast_node` bind.  
- Rename: `H_node` hit, `content_hash` miss (already).  
- Comment/format: both hashes stable (already).  
- Agents that treat `near` as `hit` fail QA soaks.  
- Adding `aes-gcm` to first-party manifests fails `semcache_validate`.  

---

## 4. Falsifiers

- `execute_ast_surgery` admits a target whose hash came only from a near-match index.  
- `session_pack_reuse=hit` on a child-order-only change.  
- First-party crate depends on `aes-gcm`.  
- New tool appears on the private-plane allowlist.  
- Phase 52/53 tickets reopened to “make hashes fuzzy.”

---

## 5. Paths

`docs/project-files/20-semcache/` (this ADR). No daemon change in 4401.

## Next (Ponytail)

CACHE-4402 `order_insensitive_near_match` after CTXPACK-4305. New implement goal; do not auto-Mut from this ADR.
