# AGENT-3730 Parking Lot

**Rule:** parking has no dates and is not a roadmap. If an idea is not AGENT-3731..3735, it lives here or as a red grep.

Phase 47 Fluency stays closed (`next_open(47)=None`). Phase 52–55 stay closed. CACHE-4405 and CACHE-4502–4505 stay parked.

---

## A. Phase 56 five (this window)

| Id | Name | Status |
|----|------|--------|
| AGENT-3730 | charter | **implemented** |
| AGENT-3731 | negated_implement_does_not_steal | **implemented** |
| AGENT-3732 | land_budget_floor | **implemented** |
| AGENT-3733 | r1b_cheap_first_signal | **implemented** |
| AGENT-3734 | cloud_agent_pack_harbor | **implemented** |
| AGENT-3735 | live_model_soak_label | **implemented** |

Ship order: 3731 → 3732 → 3733 → 3734 → 3735.

---

## B. Refused as written

- Unpark CACHE-4502 because “complete” sounds like skip-the-call
- New MCP tool / `retrieve_completion` / `semantic_search`
- `pack_context` on public `autonomy-edge`
- Subset tool schemas (needs a new tool or mode → `mcp_tools_new≠0`)
- L5 auto-merge `main`
- AES-GCM; kernel cipher on AstCache; embeddings as identity

---

## C. Already the design (not tickets)

- Verify-on-apply + human L5 merge is the complete write loop (`false_promote_to_main=0`).
- Ghost meter `gate_pass=false` remains success until a **live** soak clears `n≥50` and `would_hit_rate≥0.25` **and** the user asks.

---

## D. External research (WORLD-4010) — not Phase 56

ECC (affaan-m/ECC) instincts that auto-write PLAYBOOKS, the 68-agent zoo, markdown memory vaults, AgentShield-as-npm, and Graphify new MCP tools (`query_graph`, `god_nodes`, `explain`) stay **refused** here. Cross-file EXTRACTED/INFERRED edges, symbol travel, evolve `edge_delta`, PromptIR connect→travel, and phase-boundary compact hints are sketched as WORLD-4011..4014 / AGENT-3740..3742 in [`../14-world/WORLD-4010-ecc-graphify-research.md`](../14-world/WORLD-4010-ecc-graphify-research.md). Q-gated playbook pins (ecc2 harness-eval shape) stay parked on AGENT-3711.
