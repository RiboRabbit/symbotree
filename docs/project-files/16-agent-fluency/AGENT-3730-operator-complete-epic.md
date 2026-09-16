# AGENT-3730 | Operator-complete Fluency (Phase 56)

**Status:** arrived (charter) — AGENT-3731, AGENT-3732, and AGENT-3733 arrived; two children pending; CACHE-4502 stays parked  
**Epic id:** AGENT-3730  
**Catalog phase:** 56  
**Parent lineage:** AGENT-3700 (Phase 47 closed) → CACHE-4501 meter stop → **this epic is operator delivery, not skip-the-call**  
**Tattoo:** Bytes only at the splice, structure everywhere else.

**mcp_tools_new:** 0  
**ErrorId cap:** 20  
**Public edge:** unchanged inspect-only; no `pack_context` on `autonomy-edge`.

---

## 0. Why this phase exists

Phases 52–55 are catalog-complete. The kernel packs, parses once, and splices on exact `H_node`+`node_id`. What is still missing is **operator completeness**:

1. Fluency steals Design/Read when the goal says “do not implement”.
2. Explore `land` at 3600 tokens can yield zero hubs, then roam a PEG placeholder.
3. R1b (single small file cheaper raw) is a rule, not a compiler signal.
4. Cloud Agents load repo rules but not `.cursor/mcp.json`.
5. Ghost-meter \(p\) is a unit-test cohort, not labeled live/mock.

Skip-the-call (`CACHE-4502`) stays parked. This epic does not reopen Package A.

---

## 1. The five tickets (ship order)

| Order | Id | Name | Before → after |
|------:|----|------|----------------|
| 1 | AGENT-3731 | `negated_implement_does_not_steal` | “do not implement” → Ponytail Ĵ=240 → Design/Read |
| 2 | AGENT-3732 | `land_budget_floor` | land 3600 / 0 hubs → measured floor or skip land |
| 3 | AGENT-3733 | `r1b_cheap_first_signal` | always-pack taste → token rule |
| 4 | AGENT-3734 | `cloud_agent_pack_harbor` | probe-or-raw → sock already up |
| 5 | AGENT-3735 | `live_model_soak_label` | unlabeled mock \(p\) → `source: mock\|live` |

---

## 2. Non-goals (parking lot)

- Unpark `CACHE-4502`–`4505` or `CACHE-4405`
- New MCP tool / `pack_context` mode
- Subset MCP schemas (Q7: no, without a new tool)
- L5 auto-merge `main` (Q5: verify-on-apply + human merge is already complete)
- AES-GCM; `SYMBOTREE_ALLOW_TOOLS=all` on public; `retrieve_completion`

---

## 3. Next

`next_open(56)` = AGENT-3734. AGENT-3731, AGENT-3732, and AGENT-3733 arrived. Implement one ticket per goal.
