# AGENT-3740 | PromptIR connect/trace → query×2 then travel

**Status:** implemented  
**Epic:** AGENT-3700 / research WORLD-4010 §3.4  
**Depends on:** AGENT-3721 PromptIR, WORLD-4013 symbol travel, AGENT-3718 named_miss  
**mcp_tools_new:** 0

Not a new MCP tool. No new `pack_context` mode. No 33rd playbook (`|P|≤32` byte-stable).

---

## 1. Intent

WORLD-4010 §3.4: when the user asks how X **connects to** / **traces to** / **is between** Y, Fluency must select travel **before** comprehend-file and **never** grep.

Symbotree shape: one PromptIR signal (`signals.graph_path`) when the goal has **two names** + connect/trace/between. The existing `world_navigate` rail emits:

1. `query_ast_node` for name X
2. `query_ast_node` for name Y
3. `pack_context` `mode=travel` with those endpoints (WORLD-4013 walks EXTRACTED; INFERRED only when landed `world_id`; 0 or N>1 hits → AGENT-3718 named_miss comprehend of the file)

Continent `navigate … continent` still lands then roams. That is not connect/trace.

## 2. Behavior

| Goal | Playbook | First calls |
|------|----------|-------------|
| `how does foo connect to bar` | `world_navigate` (`graph_path`) | query×2 → travel; `land_emitted=false` |
| `trace foo to bar` | same | same |
| `path between a.rs::caller and b.rs::foo` | same | queries carry paths; travel `from`/`to` are `path::name` |
| `how does foo work` / `explain pack_context` | Read | comprehend / explore; not travel |
| `edit allowlist.rs::from_names` | Job A | unchanged |
| `apply parameterized_query template` | Mut | unchanged |
| `implement via ponytail` | Ponytail | query+comprehend reuse, not travel-first |
| `how should we architect …` | Council | unchanged |
| `search for NAME` | locate | not `graph_path` |
| `navigate fluency continent` | `world_navigate` continent | land→roam; `graph_path=false` |

Continuation (AGENT-3717): after query 1, advance to query 2 (not `same_payload_retry`, not land). After both unique names, emit travel. LIVE-0005 `not_found=true` or N>1 matches → named_miss comprehend; never `<H_node_from_query>` placeholders and never an INFERRED hop as identity.

## 3. Reuse (do not rebuild)

- `mission_compiler.rs` — `compile_prompt_ir`, `PromptSignals`, `initiation_matches`, `emit_calls_for`, `world_navigate` playbook
- `world.rs` — `pack_context_travel` / `resolve_travel_endpoints` / `symbol_named_miss_payload` (WORLD-4013)
- AGENT-3721 golden — append-only connect/trace rows + sidecar; existing rows stay byte-stable (`graph_path` omitted when false)

## 4. Non-goals

New MCP `query_graph` / `god_nodes`. New playbook. AGENT-3741 compact hints, 3742 fingerprints, 3743 instincts, CACHE-4406 MinHash. Reopening WORLD-4011/4012/4013/4014. Maturity pin. Public `autonomy-edge` widen. Graphify HTML/wiki.

## 5. DoD

- [x] `signals.graph_path` on two names + connect/trace/between (close paraphrases: path from / reach)
- [x] `next_calls` = query×2 then `mode=travel`; no grep; `land_emitted=false`
- [x] Continuation binds the second query then travel; named_miss on 0 or N>1
- [x] Non-steal: Read / Job A / Mut / Ponytail / Council / loc search-for / continent navigate
- [x] Catalog `|P|≤32`; `mcp_tools_new=0`; AUTONOMY_EDGE_TOOLS still no `god_nodes`
- [x] Charter + evidence JSON + README row + AGENT-3721 sidecar golden
