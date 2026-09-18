# CACHE-4406 | minhash_file_dedup_retrieval

**Status:** implemented (retrieval-only park; refuse-as-identity)  
**Epic:** CACHE-4400 / research WORLD-4010 §3.14 / §5 ticket CACHE-4406  
**Catechism name:** `minhash_file_dedup_retrieval`  
**Park id:** PARK-H-3  
**Priority:** 265  
**mcp_tools_new:** 0  
**Depends on:** CACHE-4402 aid, CACHE-4401 two-key law, CACHE-4400 refuse-as-identity, CACHE-202 Merkle `H_node`

Not a Phase-54 catalog child (the five remain 4401–4405). Not a new MCP tool. No new `pack_context` mode. Not embeddings (CACHE-4405 stays parked). Not skip-the-call (CACHE-4502).

---

## 1. Intent

WORLD-4010 §3.14: Graphify uses MinHash+band-LSH to dedup corpus files without scipy. CACHE-4400 already **refused** LSH as cache identity. Same ruling: `H_node` stays ordered Merkle (CACHE-202). Graphify MinHash looks like a cheaper `H_node`. It is not.

**Allowed park (this ticket):** file-level MinHash (stdlib SHA-256 permutations, no LSH crate) as **retrieval only** for near-duplicate **files** in `detect_near_duplicate_files` / pack-candidate ranking.

Must sit **next to** CACHE-4402 op-set `aid`, not replace it. Never as `H_node` identity, never as `execute_ast_surgery` address, never as SQLite `nodes.hash` / primary key.

CACHE-4401 D1 two-key law: identity = `H_node` + `node_id` (+ `content_hash` when witnessing). Retrieval keys are a different type (`FileMinHashSketch`, wire prefix `file_minhash_v1:`) and must not type-pun into surgery `hash`. Exact pack reuse stays CTXPACK-4303 (`digest_id` ‖ cutoff ‖ schema). Near file-dup must not stamp `session_pack_reuse=hit`. Reorder-only stays 4402/4404 `near`.

---

## 2. Schema / honesty

Committed JSON Schema: `CACHE-4406-file-minhash-schema.json`. Fixture corpus: `CACHE-4406-file-dedup-fixture-corpus.jsonl` (near-dup files that are **not** the same bytes / `H_node`).

| Field | Contract |
|-------|----------|
| `ticket` | `CACHE-4406` |
| `role` | `retrieval_only` |
| `not_h_node` | `true` |
| `not_nodes_hash` | `true` |
| `not_surgery_address` | `true` |
| wire sketch | `file_minhash_v1:` + 32×u64 hex (not 64-char Merkle) |

Opt-in flag: `SYMBOTREE_FILE_MINHASH_RETRIEVAL=1`. Default / CI unset → detect/rank/index empty (fail-closed). The surgery refuse check is **always** armed.

---

## 3. Acceptance

1. MinHash/sketch **cannot** be used as `execute_ast_surgery` hash (assert `refuse_as_surgery_hash` exists; refuse `stale_hash` / applied=0).  
2. Exact 4303 `session_pack_reuse=hit` unchanged on identical digest‖cutoff‖schema.  
3. Reorder-only still 4402/4404 `near`, not `hit`, not a MinHash identity.  
4. `H_node` / `content_hash` algebra unchanged (child-order sensitive). No LSH as SQLite PK.  
5. `|P|==20≤32`; `mcp_tools_new=0`; no `god_nodes` / `query_graph` / `fuzzy_cache` MCP.  
6. AGENT-3743 observations still do not change `playbook_id`; 3742 sidecar byte-stable.  
7. Job A `edit allowlist.rs::from_names` still query→edit; 3740 connect/trace query×2+travel unchanged.  
8. KERNEL-4203; `semcache_validate` still red-greps LSH-as-identity / `aes-gcm` / embedding MCP names.  
9. Catalog `CACHE-4406` stays **absent** (not a 6th Phase-54 child). AUTONOMY_EDGE_TOOLS byte-stable. Maturity pin untouched.

---

## 4. Non-goals

LSH/MinHash/SimHash as `H_node` / `nodes.hash` / surgery address. New playbook. Unpark CACHE-4405. CACHE-4502 skip-the-call. AES-GCM. New MCP `query_graph` / `god_nodes` / `fuzzy_cache` / `semantic_search` / `retrieve_blob`. Widen public autonomy-edge. Vendor Graphify. SCIP ingest. SGD. Maturity-pin rewrite. L5 auto-merge main. Reopen AGENT-3743 / 3742 / 3741 / 3740 or WORLD-4011–4014.

---

## 5. Paths

`crates/symbotree-daemon/src/file_minhash.rs`  
`python/symbotree_orchestrator/symbotree_orchestrator/file_minhash.py`  
`docs/project-files/20-semcache/CACHE-4406-*`

## Next

Shipped. SCIP ingest is WORLD-4015 (extractor adapter). CACHE-4405 embeddings stay parked.
