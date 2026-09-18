# WORLD-4015 | scip_ingest_extractor_adapter

**Status:** implemented (extractor adapter; refuse-as-identity)  
**Epic:** WORLD-4010 §3.15 / §5  
**Catechism name:** `scip_ingest_extractor_adapter`  
**mcp_tools_new:** 0  
**Depends on:** WORLD-4011 native second pass, CACHE-201 `edges`, CACHE-4401 two-key law

Not a Phase-54 catalog child. Not a new MCP tool. No new `pack_context` mode. Not embeddings (CACHE-4405 stays parked). Not Graphify/SCIP vendoring.

---

## 1. Intent

WORLD-4010 §3.15: Graphify’s `scip_ingest.py` is an unwired skeleton for SCIP-JSON → nodes/edges, with stub external nodes so edges never dangle. Useful as an **extractor adapter** into CACHE-201 edges. It was parked until 3.1’s native second pass existed. WORLD-4011 is that pass and is on main.

**Allowed park (this ticket):** parse a committed SCIP-JSON fixture, build a graph whose edges never dangle (external symbols become stubs), and **optionally** persist in-corpus EXTRACTED hops as `scip_ref` beside WORLD-4011 `calls` / `imports`.

Must sit **next to** WORLD-4011, not replace it. Never as `H_node` identity, never as `execute_ast_surgery` address, never as SQLite `nodes.hash` / primary key. Stub paths (`external:scip`) are never inserted as `files` / `nodes` rows.

CACHE-4401 D1 two-key law: identity = `H_node` + `node_id`. SCIP symbol wires (`scip_v1:…`) are a different type and must not type-pun into surgery `hash`.

---

## 2. Schema / honesty

Committed JSON Schema: `WORLD-4015-scip-ingest-schema.json`. Fixture: `WORLD-4015-scip-ingest-fixture.json` (in-corpus `foo` plus a missing `external_bar`).

| Field | Contract |
|-------|----------|
| `ticket` | `WORLD-4015` |
| `role` | `extractor_adapter` |
| `not_h_node` | `true` |
| `not_nodes_hash` | `true` |
| `not_surgery_address` | `true` |
| wire symbol | `scip_v1:` + SCIP symbol (not 64-char Merkle) |
| persisted edge | `scip_ref` EXTRACTED only when both endpoints resolve via ident index |
| stub | in-memory `external:scip` node; never SQLite |

Opt-in flag: `SYMBOTREE_SCIP_INGEST=1`. Default / CI unset → persist empty (fail-closed). The surgery refuse check is **always** armed.

---

## 3. Acceptance

1. SCIP symbol / `external:scip` **cannot** be used as `execute_ast_surgery` hash (`stale_hash` / `applied=0`).  
2. Fixture graph never dangles; missing symbols become stubs.  
3. Native WORLD-4011 `calls` survive SCIP persist; `scip_ref` is not wiped by 4011 re-resolve.  
4. Merkle `H_node` / `content_hash` algebra unchanged; no SCIP wire as SQLite PK.  
5. `|P|==20≤32`; `mcp_tools_new=0`; no `god_nodes` / `query_graph` / `fuzzy_cache` MCP.  
6. AGENT-3742 sidecar byte-stable; Job A `edit allowlist.rs::from_names` still query→edit; 3740 connect/trace query×2+travel unchanged.  
7. Catalog `WORLD-4015` stays **absent** from `tickets.yaml`. AUTONOMY_EDGE_TOOLS byte-stable. Maturity pin untouched.

---

## 4. Non-goals

LSH/MinHash/SimHash/SCIP as `H_node` / `nodes.hash` / surgery address. New playbook. Unpark CACHE-4405. CACHE-4502 skip-the-call. AES-GCM. New MCP `query_graph` / `god_nodes` / `fuzzy_cache` / `semantic_search` / `retrieve_blob`. Widen public autonomy-edge. Vendor Graphify / SCIP protobuf. Replace WORLD-4011. SGD. Maturity-pin rewrite. L5 auto-merge main. Reopen AGENT-3743 / 3742 / 3741 / 3740 or WORLD-4011–4014. Reopen CACHE-4406 identity refuse.

---

## 5. Paths

`crates/symbotree-cache/src/scip_ingest.rs`  
`crates/symbotree-daemon/src/scip_ingest.rs`  
`python/symbotree_orchestrator/symbotree_orchestrator/scip_ingest.py`  
`docs/project-files/14-world/WORLD-4015-*`

## Next

Stop. CACHE-4405 embeddings stay parked. Do not start CACHE-4502.
