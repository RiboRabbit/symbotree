# SYMBODOC Metric Ratchet (v0 → v1)

**Status:** Design correction on the Phase 48 charter (still unmeasured on live docs)  
**Depends on:** CTXPACK-1802 measured economics; SYMBODOC-3800 v0 operating point  
**Owner:** Principal Architect

This note is the double-check. v0 was internally consistent but **left free token mass on the table** and would have **taxed every code-pack session** if we naively added three long `pack_context` modes.

---

## 1. What was already good (keep)

| Keep | Why (lens) |
|------|------------|
| MUST-first osmotic order | Exact for modality-monotone scores |
| MUST-Split when \(Mt>B\) | EC1 recall invariant |
| Doc-R1b | Measured code short-session \(\rho=-0.368\) |
| Hess fail-closed | Unsupported bound depends on FPR |
| Webhook-first freshness | Poisson \(P(\mathrm{stale})\approx 0.08\) at 1h without it |
| Cite ≠ surgery | C2 |
| Dual-Baseline honesty | Don’t advertise a derived 0.73 as proven |
| Cheeger/Ising default off | Hot-path \(O(|C|\log|C|)\) |

---

## 2. Measured facts that change the design (CTXPACK-1802)

| Quantity | Value | Implication |
|----------|------:|-------------|
| STREAM schema prefix | **1941** tokens, once | Reusing it for docs is a **tax**, not a feature |
| Tool schema | **4237** tokens **every** request (24×) | New enum/description text is billed on **code** sessions too |
| First-call stream body share | **0.107** | Prefix dominates; shrink prefix first |
| Billed-prompt reduction (code) | **0.256** vs session **0.493** | Session \(\rho\) overstates $ savings; don’t grow tool schema |
| Short-session packed | **−0.368** | Schema tax is the killer; a smaller docs prefix flips one-shot math |

**[Systems Architect]** `pack_context`’s `description` + `mode.enum` is already a megaphone (land/roam/travel/… + plasticity novels). Adding `docs_comprehend|docs_cite|docs_verify` with long prose is a **cross-product regression** on the measured 49% code-pack win.

---

## 3. Improvements (each with a formula)

### I1 — Compact claim codec (\(t\downarrow 28\to 12\))

STREAM already proved markers beat prose: ranked stream **1383** vs source **12966** (ratio **0.893**).

Claim card v1: `must[POST /orders.hdr.access-token] #c42`  
**Target:** p95 card tokens \(\le 16\), median \(\le 12\).

v0 body \(42\times 28+98=1274\) → compact \(42\times 12+50=554\).  
Isolated session \(\rho\): **0.731 → 0.822** (same 12-turn, \(\hat p=4\) model).

### I2 — Tiny docs schema prefix (\(S\downarrow 1941\to \le 400\))

Docs do **not** need STREAM-304’s 1.9k marker bible. Emit `symbodoc-claim-schema-v1` \(\le 400\) tokens once; later `schema_ref`.

Isolated: \(\rho\) **0.731 → 0.748**. Small alone; **large stacked with I1** and **decisive for one-shot**.

### I3 — Short docs rules (\(\le 500\), not 1396)

Do not clone R1–R7. Docs rules are: MUST-first, Doc-R1b, cite+id, honour honesty, no surgery.

Isolated: \(\rho\) **0.731 → 0.741**. Avoids packing a second novel into the system prompt.

### I4 — Query-conditional neighborhood

v0 packed **18 global MUST + 24 SHOULD**. A “place order” query needs \(\sim 8\) MUST.

\[
C_q=\mathrm{Top}_k(q)\cup \mathrm{N}_{\mathrm{MUST}}(q),\quad |C_q|\le 80
\]

Rank cost \(O(|C|\log|C|)\) → \(O(|C_q|\log|C_q|)\): **\(\approx 7.4\times\)** fewer compare ops (\(430\to 80\)).

16 cards × 28t → body **546**; isolated \(\rho\) **0.823**.  
**MUST recall is vs \(C_q^\star\)**, not the whole manual — state that in 3809.

### I5 — Working-set delta (session simplex, implement this)

v0 resent **1274 tokens every turn**. After turn 1, send only \(\Delta\) with TV \(\le 0.20\).

Isolated \(\delta=0.18\): \(\rho\) **0.731 → 0.851**. **Largest single lever** besides query-cond.

**[Cognitive Neuroscientist]** Working-memory update = sparse overwrite, not full reload.  
**Failure:** query shift with TV \(>0.15\) must **invalidate** and send a fresh seed pack (EC12).

### I6 — Cite-on-fail, short evidence

v0 assumed \(0.35\) cites × 95 tokens/turn. Flip: cite when `docs_verify` fails or agent hits a MUST id. \(\gamma=0.10\), snippet \(48\) tokens.

Isolated: small \(\rho\) lift; **big for clamp headroom**.

### I7 — OpenAPI table before prose cards

When `openapi.json` exists, emit a compact operation table (method, path, required, security) — often \(\sim 200\) tokens for a task slice.

Isolated \(\rho\) **0.894** in the same session model. **Unsupported** for schema-exact claims: FPR \(\approx 0\). Mix 70% OAS + 30% NLI prose ⇒ model \(U\approx 0.0026\) (still **unmeasured**).

**[QA]** This is the case where **simpler beats fancy**: typed OpenAPI IR > NLI cards.

### I8 — Zero new MCP modes if possible (schema-bloat guard)

Reuse:

- `mode=comprehend` + `paths` to `.md` / OpenAPI / `focus=docs:<corpus>`
- `mode=edit` as **cite**: `hash=H_claim`, `node_id=claim_id`

House style: AGENT-3708 added soak via **focus token**, not a new mode.

**Measured tax if we instead add ~180 tokens to tool schema:** \(180\times 24=4320\) billed tokens **per code session** (\(\approx 1.8\%\) of packed billed 245992). A **new** MCP tool at ~800 tokens ×24 = **19200** is worse.

**Hard cap:** \(\Delta\) tool-schema tokens \(\le 80\) or **0 new enum values**.

---

## 4. Stacked operating point **v1** (derived, not proven)

| Knob | v0 | v1 |
|------|----|----|
| Card tokens \(t\) | 28 | **12** (p95 \(\le 16\)) |
| Query cards | 42 global | **16** (8 MUST + 8 SHOULD) |
| Body | 1274 | **232** |
| Schema prefix \(S\) | 1941 | **280** (cap 400) |
| Rules | 1396 | **450** (cap 500) |
| Resend | 100%/turn | **\(\delta=0.20\)** |
| Cite | \(0.35\times 95\) | **\(0.10\times 48\)** |
| Default \(B\) | 1200 | **240** query budget (MUST floor \(8\times 12=96\)) |

**Same 12-turn, \(\hat p=4\) model:**

| | v0 | v1 |
|--|---:|---:|
| Packed session tokens | 25630 | **8136** |
| Packed tool replies | 17628 | **1080** |
| Session \(\rho\) | 0.731 | **0.915** |
| Save/turn | 6093 | **7349** |
| One-shot \(N=1850\) | \(\rho=-0.74\) (prefer raw) | **\(\rho=+0.72\)** (prefer pack) |
| \(\hat p=1\) session \(\rho\) | 0.10 (**miss** 0.40) | **0.716** (meets 0.40 **in this model**) |
| 5-stream clamp | 8311 **>8000** | 1440 **≪8000** |
| Rank speedup | 1× | \(\sim 7.4\times\) on \(|C_q|\) |

**Break-even:** v1 first turn already net-positive vs 4-page baseline (derived).

---

## 5. What we do **not** claim

- v1 **0.915** is **not** a live measurement. 3809 must reproduce with `approx_cl100k`.
- Query-conditional recall \(\ge 0.95\) is vs **task gold MUST in \(C_q\)**, not the whole corpus.
- Compact cards can raise unsupported if predicates are underspecified — **3805 + cite** remain mandatory.
- \(\delta\)-sync can starve a sudden topic change — **TV \(>0.15\) ⇒ full reseed**.

---

## 6. Ratcheted DoD (still falsifiable)

| Metric | v0 target | v1 target | How |
|--------|----------:|----------:|-----|
| Session \(\rho\) (\(\hat p\ge 2\)) | \(\ge 0.40\) | \(\ge 0.40\) **stretch \(\ge 0.70\)** | 3809 harness |
| Card token p95 | (implicit 28) | \(\le 16\) | 3802/3803 |
| Docs schema prefix | 1941 reuse | \(\le 400\) | 3808 |
| Docs rules tokens | clone R1–R7 | \(\le 500\) | 3808 |
| Tool-schema \(\Delta\) | unbounded modes | \(\le 80\) or 0 new enums | 3808 diff vs main |
| Warm p95 | \(\le 200\,\mathrm{ms}\) | \(\le 80\,\mathrm{ms}\) for \(|C_q|\le 80\) | timers |
| One-shot \(N=1850\) | prefer raw | **prefer pack if \(S+\mathrm{body}<N\)** | Doc-R1b uses measured \(S\) |
| Unsupported | \(\le 0.05\) | \(\le 0.05\) (OAS-first stretch \(\le 0.02\)) | 3805 |

Floor **0.40** stays so a weak corpus cannot fake stretch. Stretch is extra credit, not a silent fail of the epic.

---

## 7. Ticket deltas (implement these)

| Ticket | Change |
|--------|--------|
| 3801 | Add D13–D18 (compact codec, tiny prefix, focus-not-mode, delta WS, OAS-first, schema-Δ cap) |
| 3802 | Marker encoding budget; p95 \(t\le 16\) |
| 3803 | OpenAPI table IR first; prose cards residual |
| 3804 | Query neighborhood + default \(B=240\) for task slice; delta pack API |
| 3808 | **No new mode names** unless schema-Δ cap fails; `edit`=cite |
| 3809 | Report `codec=v1`, `schema_prefix_docs`, `delta_frac`, stretch ρ |
| 3810 | EC: topic-shift reseed; tool-schema byte-size ratchet vs `main` |

---

## 8. Stress-test of the ratchet

1. If agents **cannot parse** 12-token cards, quality (unsupported) will beat compression — then raise \(t\) to 16–20, keep I2/I5.  
2. If `focus=docs:` is ignored by models, a **single** extra enum value `docs` (not three) is the fallback — still under 80-token Δ.  
3. OpenAPI-only APIs: skip claim NLI entirely (I7); 3805 becomes a no-op for those claims.
