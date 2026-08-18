# SYMBODOC-3801 | ADR — SymboDoc architecture, metrics freeze, edge-case ledger

**Type:** Ticket (epic SYMBODOC-3800)  
**Status:** Open  
**Priority:** 202  
**Depends on:** CTXPACK-1800 complete; AGENT-3700 phase close (fluency invariants referenced, not blocked on L5 unlocks)

---

## 1. Decision

**Accept SymboDoc Core** as the documentation packing architecture for Symbotree agents:

- Extend **`pack_context`** with modes `docs_comprehend` | `docs_cite` | `docs_verify` (**D1**: one read surface; `mcp_tools_new=0` preferred).
- Claim IR + ClaimCache (dual of AstCache), not Markdown-AST thresholding as the product.
- Private / `autonomy` plane first; **public edge unchanged** (**D2**).

**Alternative rejected:** New `pack_docs` MCP tool by default — only reopen if 3808 proves mode schemas bloat tool prompts past a measured threshold (document in 3808; require architect sign-off).

---

## 2. Decisions register (D1–D12)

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

## 4. Edge-case ledger (must be tested in 3810)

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

---

## 5. Acceptance

- [ ] ADR Accepted status recorded in this file + catalog `notes`
- [ ] D1–D12 frozen; change requires new ticket
- [ ] Edge ledger EC1–EC12 mapped to tickets
- [ ] No code paths required beyond docs (this ticket is charter)

**Gate to 3802:** ADR Accepted.

---

## 6. Stress-test

If product insists on a separate MCP tool name for UX, that is a **3808 unlock**, not a silent ADR override — measure tool-schema token cost first (MCP schemas are re-sent every turn).
