# AGENT-3702 — Mission compiler notes

**Status:** Implemented (Phase 0 PoC)  
**Depends on:** AGENT-3701 ADR freeze; COGARCH-3525 `agent_tool_paths`  
**Public surface:** Rust library + `symbotree-mission-compiler` bin + Python orchestrator mirror + Cursor prompt pack  
**MCP:** `mission` tool **not** registered (`mcp_tools_new=0`). Unlock `human_unlock_3702_mcp_mission` documents refuse path only.

---

## Assumptions

1. Phase-0 catalog = five COGARCH-3525 jobs + four later-atom stubs (`stub_not_yet`); `|P|≤32`.
2. Known `(path,name)` — from fields or `path::name` in goal text — defaults to R3 locate→edit; never NAV/land-first.
3. `force_playbook` overrides selection; forcing a land-emitting playbook on a known symbol is a hard fail (`land_on_known_symbol`).
4. Mission equals bare `query_ast_node`→`pack_context edit` on known-symbol jobs: \(J=220\).
5. No autonomy-edge widen; maturity pin byte-identity unchanged; LOAD=0 / no plastic promote.

---

## Mechanism

| Piece | Bound | Behavior |
|-------|-------|----------|
| `SelectPlaybook(g)` | \(O(\|P\|)\), \|P\|≤32 | Exact argmin \(\hat J\) over initiation-matching **full** playbooks |
| `MissionStep` | INIT→(NAV?)→LOC→READ→MUT?→VER?→DONE | Emit `next_calls[]` for body steps |
| Reply | — | `{playbook_id, next_calls[], J_estimate, stop_when, recovery_hint, refuse_if[]}` |

**Cost model (frozen):** \(J=1\cdot T+50\cdot S+200\cdot E\).

**Stress-test (when mission would be worse):** Prepending land on known `(path,name)` costs \(\Delta J\ge +1154\) vs \(J_{\mathrm{opt}}=220\). Compiler proves equality: golden `edit allowlist.rs::from_names` → \(J_{\mathrm{estimate}}=220\), `land_emitted=false`.

---

## MCP refuse path

Calling MCP `mission` without unlock returns structured:

```json
{ "ok": false, "refuse_code": "mission_mcp_locked", "mcp_tools_new": 0, ... }
```

Even with unlock present, AGENT-3702 keeps the tool **unregistered** (`mission_mcp_not_registered`) — skill/orchestrator first (D3). Do not add `mission` to `mcp_tools()` or autonomy-edge.

Unlock artifact: `.symbotree/human_unlock_3702_mcp_mission.json`  
Unlock env: `SYMBOTREE_HUMAN_UNLOCK_3702_MCP_MISSION`

---

## Acceptance (measured)

| Metric | Target | Source |
|--------|--------|--------|
| Known-symbol land-skip | 1.0 | `run_scripted_eval` |
| First-call optimal | ≥0.95 | scripted fixtures |
| Follow-rate of `next_calls` | ≥0.90 | Phase-0 scripted |
| Blank goal | `refuse_code=goal_blank` | unit |
| `force_playbook` | works | unit |
| Land on known | hard fail | unit + ΔJ floor |
| `mcp_tools_new` | 0 | catalog assert |
| Maturity pin | `5e29a6ec…` / `calibrated:57319b31…` | integration |

---

## Non-goals (held)

No 3703+ DAG expansion, no kind-catalog/FileRoot/ast_splice, no L5, no multi-host fake, no edge widen, no hot-path SGD.
