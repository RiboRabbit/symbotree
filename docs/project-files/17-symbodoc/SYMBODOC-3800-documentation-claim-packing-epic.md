# SYMBODOC-3800 | SymboDoc — Documentation Claim Packing for Agents

**Type:** Epic (post–AGENT-3700 / post–CTXPACK-1800)  
**Status:** Open (charter only — no implementation in this ticket set’s landing commit)  
**Owner role:** Principal Architect  
**Phase:** 48  
**Depends on:** CTXPACK-1801..1804 (`pack_context` + session accounting), STREAM-301..304 (`approx_cl100k`), CACHE-201..203 (hash cache patterns), CLI-1102 (`symbotreed`), SELFOPT-1701 (private-plane allowlist discipline), AGENT-3707 (non-AST adapter lattice — MD splice patterns reused, not docs pack)  
**Outcomes:** Agents consume **budgeted, claim-addressed, fidelity-honest documentation context** with the same honesty shape as code packing: measured session-token reduction, `context_loss` / refuse for MUST drops, cite-for-evidence, freshness pins — without pretending prose is an AST surgery target.

> **Scope sentinel:** This epic adds **documentation claim packing**. It does
> **not** reopen STREAM-302 ranking math for code, does **not** widen the
> public Cloud Run `autonomy-edge` allowlist, does **not** set
> `SYMBOTREE_ALLOW_TOOLS=all` on a public endpoint, and does **not** replace
> OpenAPI-first typed clients when a schema alone is sufficient. "Optimize"
> means *docs context packing*, never platform self-heal.

---

## 1. Assumptions (explicit)

1. Target users are coding agents onboarding to **new frameworks/APIs** (illustrative: broker/trading docs), not general web QA.
2. SymboDoc is **not yet measured** on live third-party docs; Phase 48 DoD requires a committed accounting report (dual of CTXPACK-1802).
3. Prefer **one read surface**: extend `pack_context` with docs modes rather than a second MCP tool, unless ADR SYMBODOC-3801 proves mode coupling is worse than `mcp_tools_new=1` on the **private** plane only.
4. Physics/chemistry vocabulary in prior design notes maps to **named controls** (budget \(B\), Trust decay, frustration) — not runtime PDE solvers.

---

## 2. Verdict (architecture)

**[Systems Architect]** Feasible by reusing daemon dispatch, response budget clamp, session scoping, and allowlist presets. New work is a **Claim IR + ClaimCache + pack/cite/verify path**, not a new gateway.

**[Out-of-the-Box]** Invert code STREAM: rank **claims** (normative atoms), not Markdown headings. Structure is the index; claims are the payload; evidence spans are reversible storage (`cite`).

```text
Cursor ── stdio / private plane (existing bridges)
             │
        symbotreed
             │
   pack_context { mode: docs_comprehend|docs_cite|docs_verify, ... }
             │
   Ingress → Claim extract → Hess gate → Trust/pin
        → (opt) community/consistency → osmotic pack + μ-trim
        → Landauer encode (cards + H_claim pointers)
             │
   claim stream + {raw_tokens, stream_tokens, reduction_ratio,
                   must_recall, context_loss, trust_min, frustration}
```

**Modes**

| Mode | Returns | Code dual |
|-------|---------|-----------|
| `docs_comprehend` | Ranked claim cards under budget \(B\) | `comprehend` |
| `docs_cite` | Verbatim evidence for one `H_claim` (+ id) | `edit` (bytes only; **no** surgery) |
| `docs_verify` | Unsupported claims in an agent draft vs cache | Z3-like admit for prose |

---

## 3. Selected stack (frozen from design council)

| Mechanism | Engineering property | Edge fix |
|-----------|----------------------|----------|
| Landauer codec | Pointer stream + byte-exact cite | — |
| Osmotic order | MUST ≻ SHOULD ≻ EXAMPLE | — |
| μ-trim | \(\lvert N-B\rvert/B\le 0.02\) | — |
| Hess / NLI gate | Fail-closed \(c\models e\) | EC7 |
| Arrhenius + webhook | Trust + version_pin | N4 webhook-first |
| Doc-R1b | Raw if \(N\le S+\mathrm{body}\) | EC2/EC9 |
| MUST-Split Cite Cascade | ID-only when \(Mt>B\) | EC1 |
| Dual-Baseline Honesty | Don’t claim \(\rho\ge 0.40\) if \(\hat p<2\) | EC4 |
| Conflict Priority Stack | OpenAPI ≻ prose | EC5/EC11 |
| Clamp-Aware Batch | \(\lfloor(8000-S)/\mathrm{body}\rfloor\) streams | EC8 |
| Cheeger / Ising | **Opt-in** when \(|C|\) large or conflict rate high | Hot path stays \(O(|C|\log|C|)\) |

**[Algorithmic Master]** Default hot path after warm cache: \(O(|C|\log|C|+|E_{\mathrm{link}}|)\) time, \(O(|C|+|E|)\) space. Cite \(O(1)\) expected. Give up non-monotone knapsack optimum; osmotic threshold policy is **exact** when scores are modality-monotone.

---

## 4. Mathematical claims (epic-level)

1. **Budget feasibility for MUST cards:**  
   \(\mathrm{Recall}_{\mathrm{MUST}}=\min(1,\lfloor B/t\rfloor/M)\) for full cards; MUST-Split gives \(\mathrm{Recall}_{\mathrm{id}}=1\) when \(B\ge 8M\).
2. **Doc-R1b:** Prefer pack iff \(N > S+\mathrm{body}\) (schema tax). Analogous to measured code short-session loss \(-36.8\%\) (CTXPACK-1802).
3. **Session target:** \(\rho\ge 0.40\) on the frozen 12-turn docs suite **only if** baseline pages/turn \(\hat p\ge 2\) (Dual-Baseline). Derived operating point \(B=1200\), \(\hat p=4\) gave \(\rho\approx 0.73\) — **not** production proof.
4. **Staleness:** Under Poisson \(\lambda\), \(P(\mathrm{stale})=1-e^{-\lambda\Delta t}\). Polling alone at \(\Delta t=1\mathrm{h}\), \(\lambda=2/\mathrm{day}\) ⇒ \(P\approx 0.08>0.01\); webhook residual required for target \(\le 0.01\).
5. **Clamp:** Max streams \(=\lfloor(B_{\mathrm{clamp}}-S)/\mathrm{body}\rfloor\) with \(B_{\mathrm{clamp}}=8000\), \(S=1941\).

---

## 5. Ticket plan

| ID | Title | Priority | Status | Intent |
|----|--------|----------|--------|--------|
| **SYMBODOC-3801** | ADR + metrics freeze + edge-case ledger | 202 | Open | Freeze D1–D12, modes, allowlist posture, falsifiers |
| **SYMBODOC-3802** | Claim IR + \(H_{claim}\) + ClaimCache | 203 | Open | Landauer codec storage; cite byte-exact |
| **SYMBODOC-3803** | Ingress: Markdown / OpenAPI / HTML normalize + extract | 204 | Open | Deterministic extractors first; LLM residual optional later |
| **SYMBODOC-3804** | Osmotic pack + μ-trim + Doc-R1b + MUST-Split | 205 | Open | Core pack algorithm + EC1/EC2 guards |
| **SYMBODOC-3805** | Hess / NLI fail-closed gate | 206 | Open | Entailment admit; unsupported metric path |
| **SYMBODOC-3806** | Version pins + webhook/sweep freshness | 207 | Open | EC6 Arrhenius controls |
| **SYMBODOC-3807** | Conflict Priority + optional Cheeger/Ising | 208 | Open | EC5/EC11; opt-in spectral/consistency |
| **SYMBODOC-3808** | MCP docs modes + agent rules + private allowlist | 209 | Open | Delivery path; **not** public edge |
| **SYMBODOC-3809** | Session accounting harness + committed report | 210 | Open | Dual of CTXPACK-1802 for docs |
| **SYMBODOC-3810** | Edge-case suite + PoA close | 211 | Open | EC1–EC12 harness; epic gate |

**Dependency DAG**

```text
3801
  ├─► 3802 ─► 3803 ─► 3804 ─► 3808 ─► 3809 ─► 3810
  │              │       │
  │              │       └─► 3805 ─► 3809
  │              └─► 3806 ─► 3809
  └─► 3807 (after 3804+3805; optional path default-off)
```

---

## 6. Invariants (must remain intact)

1. **C1** One primary read tool family (`pack_context`); docs are modes, not a mutator.
2. **C2** `docs_cite` never writes source; no AST surgery on docs spans.
3. **C3** Response budget clamp at dispatch remains the single clamp point.
4. **C4** Public `autonomy-edge` unchanged unless a **separate** security epic explicitly widens it.
5. **C5** Secret masking / redaction policy applies to evidence spans before egress.
6. **C6** Honesty fields: `context_loss`, `clamped`, `must_recall`, `trust_min`, `frustration`, `baseline_pages_per_turn` (when known).
7. **C7** Silent MUST drop forbidden: refuse or MUST-Split; never omit without flag.
8. **C8** Maturity / WORLD pins untouched by this epic unless a named unlock says otherwise.

---

## 7. Out of scope

- Rewriting STREAM-302 code ranking
- Training a foundation model on docs (catastrophic forgetting risk for version pins)
- Scraping arbitrary internet without allowlists
- Replacing Context7/`llms.txt` — those are **ingress**, SymboDoc is **pack**
- Shipping PDE / full simulated-annealing on the hot path

---

## 8. Success definition (falsifiable)

**Achieved** when SYMBODOC-3810 commits evidence with all of:

| Metric | Target | Method |
|--------|-------:|--------|
| Session reduction \(\rho\) | \(\ge 0.40\) | Offline harness vs naive multi-page baseline, \(\hat p\ge 2\) |
| MUST recall@\(B=1200\) | \(\ge 0.95\) | Gold claims on frozen corpus |
| Unsupported rate | \(\le 0.05\) | NLI vs cited evidence on agent drafts |
| Cite byte-exact | \(=1.0\) | content_hash equality |
| Stale MUST | \(\le 0.01\) | Pin vs upstream after webhook soak |
| Warm p95 pack | \(\le 200\,\mathrm{ms}\) | Daemon timers, \(|C|\le 5\cdot 10^4\) |
| Short-session arm | **Negative** when \(N\) small | Dual of CTXPACK short_session |
| Public edge allowlist | Byte-stable | Diff gate |

**Not achieved** if \(\rho\ge 0.40\) is bought by silent MUST omission, or short-session arm is hidden, or docs modes appear on public edge without a security epic.

---

## 9. Stress-test (epic)

1. **Analogy break:** “Landauer” is an informational reversible-encode story; do not log physical \(k_B T\).
2. **Scales badly:** Per-claim LLM NLI on \(10^7\) spans — OpenAPI-first + shard by package/version.
3. **Simpler wins:** Complete OpenAPI + generated client + **code** `pack_context` beats SymboDoc when prose adds no contracts.

---

## 10. References

- Code pack epic: `docs/project-files/08-ctxpack/CTXPACK-1800-session-context-packing.md`
- Measured code economics: `docs/project-files/08-ctxpack/CTXPACK-1802-session-report.json`
- Pack rules: `.cursor/rules/symbotree-pack-context.mdc`
- Non-AST MD adapter: AGENT-3707 (splice only — not claim pack)
- Catalog: `agents/tickets.yaml` phase 48
