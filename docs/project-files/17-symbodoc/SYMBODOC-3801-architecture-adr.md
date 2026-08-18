# SYMBODOC-3801 | ADR — SymboDoc architecture, metrics freeze, edge-case ledger

**Type:** Ticket (epic SYMBODOC-3800)  
**Status:** Accepted  
**Priority:** 202  
**Depends on:** CTXPACK-1800 complete; AGENT-3700 phase close (fluency invariants referenced, not blocked on L5 unlocks)  
**Accepted on:** 2026-08-18 (Phase 0 freeze; D1–D18 + v3 P9–P18 + EC1–EC12)

---

## 1. Decision

**Accept SymboDoc Core** as the documentation packing architecture for Symbotree agents:

- One read surface: **`pack_context`** (**D1** / **D16**): reuse `comprehend` (`focus=docs:…`) and `edit` as cite (`hash`=\(H_{claim}\), `node_id`). Prefer **zero new mode enum values**; `mcp_tools_new=0`. Schema-Δ ≤ 80 tokens; docs prefix \(S\le 400\).
- Claim IR + ClaimCache (dual of AstCache), not Markdown-AST thresholding as the product.
- Private / `autonomy` plane first; **public edge unchanged** (**D2**). Never widen `autonomy-edge` / `allowlist.rs`. Never `SYMBOTREE_ALLOW_TOOLS=all`.

**Alternative rejected:** New `pack_docs` MCP tool by default — only reopen if 3808 proves mode schemas bloat tool prompts past a measured threshold (document in 3808; require architect sign-off).

**Alternative rejected (names):** `docs_comprehend` / `docs_cite` / `docs_verify` as new mode strings — superseded by D16 reuse of existing modes.

---

## 2. Decisions register (D1–D18) — FROZEN Accepted

| ID | Decision | Rationale lens |
|-----|----------|----------------|
| D1 | One read surface: `pack_context` (no new tool). Prefer **reuse comprehend/edit** over new mode names (D16) | Systems Architect — one read surface + schema-Δ cap |
| D2 | Private plane only for v1 | R7 / edge threat model |
| D3 | Osmotic MUST≻SHOULD≻EXAMPLE default rank | Exact for modality-monotone scores |
| D4 | Default **task-slice** \(B=240\) (compact \(t=12\)); clamp still 8000; global browse may use \(B=1200\) | v1 ratchet; EC8 headroom |
| D5 | Doc-R1b: raw when \(N\le S+\mathrm{body}\) | Measured code short-session analogy |
| D6 | MUST-Split Cite Cascade when \(Mt>B\) | EC1 recall invariant |
| D7 | Hess/NLI fail-closed before cache admit | Unsupported target |
| D8 | Webhook-first freshness; polling insufficient alone | Poisson stale bound |
| D9 | Conflict Priority: OpenAPI ≻ prose | EC5/EC11 |
| D10 | Cheeger/Ising **default off** | Hot-path Big-O |
| D11 | Dual-Baseline: claim \(\rho\ge 0.40\) only if \(\hat p\ge 2\) | EC4 honesty |
| D12 | No docs surgery / no decoder write on cite | Cite ≠ edit |
| D13 | Compact claim markers; p95 \(t\le 16\) | STREAM body-share lesson (0.107) |
| D14 | Docs schema prefix \(\le 400\) tokens; not STREAM-304 1941 | Schema tax is the one-shot killer |
| D15 | Docs rules \(\le 500\) tokens; do not clone R1–R7 | System-prompt premium |
| D16 | Prefer **0 new `mode` enum values**: `comprehend`+`focus=docs:…`; `edit` = cite (`hash`+\(H_{claim}\), `node_id`) | Tool schema 4237×N requests; Δ\(\le 80\) tokens |
| D17 | Query neighborhood \(\lvert C_q\rvert\le 80\); default task \(B=240\) | Rank \(O(\lvert C_q\rvert\log\lvert C_q\rvert)\) |
| D18 | Working-set \(\delta\le 0.20\) after turn 1; TV\(>0.15\) full reseed | Largest session-ρ lever (derived 0.731→0.851 isolated) |

See `SYMBODOC-3800-metric-ratchet-v1.md` for stacked derived \(\rho\approx 0.915\) (unmeasured). Stretch session target \(\ge 0.70\) when \(\hat p\ge 2\); floor remains \(\ge 0.40\).

**Change control:** altering any D-item requires a new ticket. Zero undecided D-items remain.

---

## 2b. Accepted addendum — v3 engine physics (P9–P18)

Frozen from `SYMBODOC-3800-engine-physics-chemistry-v3.md`. These are **Accepted** D-extensions (not a thirteenth epic). Calculator: `scripts/engine_physics_metrics.py`.

| ID | Decision | Metric / target |
|----|----------|-----------------|
| P9 | Bind claim rank to `symbolic_attention`: MUST ⇒ anchor (+10); recently cited \(H_{claim}\) ⇒ modified (+20) | MUST precision@\(k\) = 1.0 for \(k\ge\lvert MUST\rvert\) on shared path |
| P10 | Cite working set = KV pages; refuse cite if occupancy \(>0.01\) | 16 cites ⇒ \(16/4096\le 0.01\) |
| P11 | SMT 50 ms = OpenAPI Hess only; neural NLI opt-in with own p95 | OpenAPI Hess \(O(1)\)/card inside 50 ms |
| P12 | NLI stress \(T=1.5\); ECE \(\le 0.05\) or fail-closed | Boltzmann logistic gap calibrated |
| P13 | van't Hoff \(\pi=Mt/B\); split iff \(\pi>1\); \(t_{id}=8\); \(M_{\max}=\lfloor B/8\rfloor=30\) | At \(t=12,B=240\): \(M=22\) splits; after \(t_{id}=8\), \(M\le 30\) fits |
| P14 | Kraft: do not shrink cards below \(t=8\) | \(n\cdot 2^{-t}\le 1\); \(t=4,n=17\) FAIL |
| P15 | Docs primitives: comprehend / edit / roam only. **FORBIDDEN:** land, quest, travel for \(B_{docs}=240\) | land floor \(3600\gg 240\) (LIVE-0004) |
| P16 | Docs roam hop \(k=4..6\) (PPR mass); cap iters 43 at \(\varepsilon=10^{-3}\) | \(\alpha=0.15\), \(d=0.85\) |
| P17 | Q10 sizes miss-path sweeper only; webhook mandatory for \(P_{\mathrm{stale}}\le 0.01\) | No Landauer / Arrhenius joules in 3809 |
| P18 | Le Chatelier for 3807 (default off): never drop OpenAPI MUST | OpenAPI MUST recall 1.0 |

Honesty (frozen): TTFT/thermal are `simulate_ttft_us` / `thermal_work`; `knapsack_evict_b` is greedy ½-approx; docs session \(\rho\) is **derived / engine-model** until 3809 harness runs `approx_cl100k`.

---

## 3. Metrics freeze (targets)

| Metric | Target | Measured how |
|--------|-------:|--------------|
| Session \(\rho\) | \(\ge 0.40\) (stretch \(\ge 0.70\) v1) | SYMBODOC-3809 harness |
| Card p95 | \(\le 16\) | 3802/3803 |
| Docs schema prefix | \(\le 400\) | 3808 |
| Tool-schema \(\Delta\) | \(\le 80\) | 3808 vs main |
| MUST recall@\(C_q\) | \(\ge 0.95\) | Gold set |
| Unsupported | \(\le 0.05\) | NLI on drafts |
| Cite exact | \(1.0\) | Hash equality |
| Stale MUST | \(\le 0.01\) | Pin soak |
| Warm p95 \(\lvert C_q\rvert\le 80\) | \(\le 80\,\mathrm{ms}\) | Timers |
| Budget error | \(\le 0.02\) | μ-trim |
| Frustration | \(\le 0.02\) | Linked pairs |
| Short-session | honest; v1 may prefer pack at 1 page | 3809 |

**Anchors (MEASURED code — not docs proof):** CTXPACK-1802 session \(\rho=0.4931\), short-session \(-0.368\), schema \(1941\), clamp \(8000\).

---

## 4. Edge-case ledger EC1–EC12 — FROZEN

| ID | Edge | Invariant / formula | Owner ticket |
|----|-------|---------------------|--------------|
| EC1 | MUST floor \(>B\) | MUST-Split; \(\mathrm{Recall}_{id}=1\) if \(B\ge 8M\) | 3804 |
| EC2 | One-shot tiny \(N\) | Doc-R1b | 3804, 3809 |
| EC3 | Fat cards \(t\) | Extract cap; fail if \(Mt>B\) without split | 3803, 3804 |
| EC4 | Thin baseline \(\hat p<2\) | Dual-Baseline honesty | 3809 |
| EC5 | Conflicts | Priority stack; no MUST drop for EXAMPLE | 3807 |
| EC6 | Stale | Webhook; \(P_{\mathrm{stale}}\le 0.01\) | 3806 |
| EC7 | NLI FPR | Gate quality gate before 3809 green | 3805 |
| EC8 | Clamp | Batch planner | 3808 |
| EC9 | Empty/tiny | Doc-R1b | 3804 |
| EC10 | Ambiguous \(H_{claim}\) | Refuse + id (1803 dual) | 3802, 3808 |
| EC11 | OpenAPI vs prose | D9 | 3803, 3807 |
| EC12 | Thrash | TV \(\le 0.15\) session projection | 3808, 3809 |

**No EC13** unless a test forces it.

---

## 5. Acceptance

- [x] ADR Accepted status recorded in this file + catalog `notes`
- [x] D1–D18 frozen; change requires new ticket
- [x] v3 P9–P18 Accepted addendum
- [x] Edge ledger EC1–EC12 mapped to tickets
- [x] No undecided D-items; reviewer can implement 3802 without product questions
- [x] Edge allowlist remains byte-stable (no code change required by this ADR)

**Gate to 3802:** ADR Accepted — **met**.

---

## 6. Stress-test

If product insists on a separate MCP tool name for UX, that is a **3808 unlock**, not a silent ADR override — measure tool-schema token cost first (MCP schemas are re-sent every turn).

If the corpus is a complete OpenAPI + typed client, skip docs pack; code `pack_context` wins. Claim IR (3802) must still exist so 3803 can no-op prose.

Simpler win still valid: complete OpenAPI + typed client + code pack beats SymboDoc when prose adds no contracts.
