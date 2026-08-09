# COGARCH-3522 | Offline maturity retrain / new calibrated σ pin (hash-rotated)

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted — implemented  
**Location:** `15-cognitive/`  
**Depends on:** COGARCH-3521 element-wise float CRDT; COGARCH-3508 calibrated maturity `ee35f1f…`; 3515–3520 plasticity/sync honesty non-regress  
**Invariants preserved:** C1–C8; one `pack_context` tool; `pack_context` off `autonomy-edge`; eviction ≻ clamp; no L5 auto-merge; clinic stays `sandbox_human_merge` / `main_untouched`; no STREAM-302 rewrite; ADR D7 eval pin via `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`; CI `policy=fast`; **fail-closed plasticity default**; **3507 cross-tenant refuse**; **3515–3521 honesty non-regress**; **zero silent maturity FS mutation outside audited 3522 rotation**  
**Out of scope:** new MCP tools / new `pack_context` modes; public-edge mutators; L5 auto-merge; true multi-host soak as primary product; CI default enablement of PLASTICITY / DURABLE_WRITE / PROMOTE_AUTHORIZE / SYNC_* / WORKSPACE_SESSION / PLASTIC_CRDT / **MATURITY_RETRAIN**

---

## 0. Assumptions

1. **[Master Roadmapper]:** Ships **3522 only** — offline retrain → new pin \(H'\) → plastic prior_hash migrate/refuse → honesty field. True multi-host soak / L5 remain residual.
2. **[Systems Architect]:** Maturity loader in `ontology.rs` remains sole maturity authority. Plastic promote/sync/CRDT never rewrite maturity. Rotation is an explicit audited path under unlock + ops pin.
3. **[Senior Developer]:** Product-owner task body “Open and implement 3522 now …” is recorded as `human_unlock_3522_maturity_retrain=granted` with `grant_text_sha256`. 3517 plastic unlock does **not** authorize maturity retrain.
4. **[Algorithmic Master]:** Retrain \(O(n\cdot d\cdot T)\) per context table; pin swap \(O(1)\); plastic migrate \(O(d)\) with \(d=40\).
5. **[AI/ML]:** Maturity = base checkpoint; plastic = adapter. Offline retrain rotates the base. Eval stays frozen under `LOAD=0` until ops opts in. Stale adapters with `prior_hash=ee35f1f…` fail closed or migrate+clip.
6. **[Cognitive Neuroscientist]:** Offline retrain ≈ **systems consolidation / memory reconsolidation** of LTM prior \(w_0\). Online land stays retrieval + optional plastic adapter (not continuous base STDP). Homeostatic box \(\|w-w_0\|_\infty\le\varepsilon\) rebinds to the **new** prior after migrate.
7. **[Out-of-the-Box]:** Constraint is the feature — without unlock∧`SYMBOTREE_MATURITY_RETRAIN=1`, maturity bytes are immutable. Same corpus alone would reproduce \(H=\texttt{ee35f1f}\ldots\); 3522 adds a committed reconsolidation JSONL (12 non-fixture rows) so \(H'\neq H\) is falsifiable.
8. **Product ask:** 3521 ADR residual froze offline maturity retrain as next; unlock granted in-thread (refs #211/#212 + #203–#210).

---

## 1. Problem

3508 shipped calibrated maturity \(H=\texttt{ee35f1f}\ldots\) (file sha256 `4e7891be…`). Online plasticity (3515–3521) is an adapter around prior \(w_0(H)\). Corpus growth and reconsolidation require rotating the **base checkpoint** without:

- silent maturity FS mutation,
- treating plastic promote/sync/CRDT as retrain,
- leaving restore fixtures on the old pin,
- serving stale adapters against the new base (catastrophic mismatch).

---

## 2. Mechanism (named — no metaphor)

### 2.1 Biological / ML borrows → engineering properties

| Borrow | Mechanism | Engineering property |
|--------|-----------|----------------------|
| Systems consolidation / reconsolidation | Offline batch ridge/logistic retrain | Updates LTM prior \(w_0\), not online land STDP of base |
| Homeostatic synaptic scaling | Box clip \(\Pi_{\mathcal{C}}\) after plastic migrate | \(\|w-w'_0\|_\infty\le\varepsilon\) vs **new** prior |
| Attention as scarce resource | Retrain only \(d=40\) flat / 4×10 tables | No corpus broadcast on session transport |
| Base checkpoint vs LoRA adapter | Separate maturity vs plastic files | Rotation ≠ 3517 promote |
| Catastrophic forgetting guard | `prior_hash` must match current pin | Stale `ee35f1f…` refuse or explicit migrate |
| Eval freeze | `LOAD=0` / `MATURITY_RETRAIN` default off | Train≠inference; CI never rotates |

### 2.2 Rotation algebra

\[
H'=\mathrm{Hash}(A'_{\mathrm{maturity}}),\qquad
A'_{\mathrm{maturity}}=\mathrm{Retrain}_{\mathrm{offline}}(D\cup D_{3522};\Theta)
\]

where \(\mathrm{Hash}\) is `content_hash_for` over the canonical weights blob (schema, version, feature_dim, beta, weights, w0, max_l2_delta, ridge_lambda) — **not** `trained_at`.

**Produced pin (this ticket):**

| Field | Prior (3508) | New (3522) |
|-------|--------------|------------|
| `content_hash` | `ee35f1f05197a8c0…` | `57319b315ba20d4f…` |
| file sha256 | `4e7891be8fce8c09…` | `5e29a6ec6683c666…` |
| archive | — | `docs/project-files/14-world/fixtures/prior-maturity-ee35f1f-…json` |

### 2.3 Plastic migrate / refuse

- **Refuse:** `prior_hash ≠ H'` ⇒ `durable_prior_hash_mismatch` (Rust + harness).
- **Migrate (explicit):** rewrite `prior_hash→H'`, \(w\leftarrow\Pi_{\mathcal{C}}(w;w'_0)\), recompute plastic `content_hash`. Never silent.

### 2.4 Honesty envelope (not a new mode)

- add `retrain_ticket=COGARCH-3522` on existing plasticity envelope
- keep 3515–3521 tickets; `maturity_fs_mutated=false` under default pins; `mcp_tools_new=0`

### 2.5 Ops pin recipe (never CI default)

| Pin | Authorized value | Meaning |
|-----|------------------|---------|
| `SYMBOTREE_MATURITY_RETRAIN` | 1 | Arm audited atomic maturity replace |
| `SYMBOTREE_SIGMA_WEIGHTS_LOAD` | ≠0 | Runtime load of calibrated pin (inference) |
| Unlock | `human_unlock_3522_maturity_retrain=granted` | Product-owner grant recorded in evidence |

**Still forbidden:** silent rewrite without unlock; CI enablement; edge mutators; L5 auto-merge.

---

## 3. Math claim / complexity

| Step | Bound |
|------|-------|
| Corpus merge + floors | \(O(n)\) |
| Ridge/logistic fit (4 contexts) | \(O(n\cdot d\cdot T)\), \(d=10\) |
| `content_hash` | \(O(d_{\mathrm{flat}})=O(40)\) |
| Atomic pin swap | \(O(1)\) after bytes ready |
| Plastic migrate + clip | \(O(d)=O(40)\) |
| Full-corpus rescan / unbounded history | **refused** |

**Cal claim (measured, not vibes):** held-pooled binary log-loss \(\mathrm{Cal}(\hat\sigma)-\mathrm{Cal}(w_0)<0\) on the frozen held split (\(n=42\)); pairwise accuracy \(\ge\) \(w_0\). Method: `sigma_weight_trainer._pooled_held_eval`.

**Proof sketch (no silent drift):** committed write requires unlock∧`MATURITY_RETRAIN=1`; autouse restore fixture restores pin sha256 after every non-rotation test; adversarial suite asserts unlock-absent ⇒ bytes unchanged.

---

## 4. Metrics / acceptance

| Metric | Target | How measured |
|--------|--------|--------------|
| Silent maturity drift (non-rotation) | **0** | sha256 across N≥3 lands / unit restore |
| Retrain without unlock/pin | **0** | adversarial suite |
| Cal after rotation | pass on \(H'\) | held pooled \(\mathrm{cal\_delta}<0\); live `weight_source` post-redeploy |
| Stale plastic serve | **0** | prior_hash mismatch refuse or migrated+clip_ok |
| Edge mutator | **0** | allowlist byte-stable |
| `mcp_tools_new` | **0** | schema inventory |
| Non-regress 3508–3521 envelopes | present | live land/roam/evolve |
| L5 auto-merge | refused | catalog / promote status |

Falsifiers: silent overwrite without unlock; Cal bypass; edge mutator; auto-merge; CI default enablement; fixtures left on `ee35f1f…` after rotation; Cal improvement claim without metric; new MCP tool/mode.

---

## 5. Phases (buildable)

### Phase 0 — unlock + baselines
- Live default-pin fail-closed; Cal on prior pin pre-rotation; `mcp_tools_new=0`; unlock continuity recorded.
- **Gate:** unlock granted (this ticket).

### Phase 1 — offline retrain PoC
- Reconsol JSONL + trainer → temp artifact; prove \(H'\neq H\); Cal metric recorded.
- **Gate:** dry-run hash rotation + Cal beats \(w_0\).

### Phase 2 — atomic pin rotation
- Replace `.symbotree/` + fixture bytes; update `SIGMA_WEIGHTS_MATURITY_CONTENT_HASH`; restore fixtures → new sha256; archive prior.
- **Gate:** byte-identity of committed pins; ontology pin = \(H'\).

### Phase 3 — plastic migrate/refuse + honesty
- Refuse stale prior_hash; explicit migrate+clip; `retrain_ticket` on envelope; MCP schema text (no new tool/mode).
- **Gate:** unit matrix green; Rust envelope advertises `retrain_ticket`.

### Phase 4 — evidence + residual
- ADR/evidence/catalog/living-brain; live MCP proof (pre-redeploy honesty under default pins; post-redeploy Cal on \(H'\) when plane updates).
- **Residual:** true multi-host soak; L5 still refused.

### Final falsifier (end-state)
- **Achieved if:** committed pin sha256=`5e29a6ec…`, content_hash=`57319b31…`, prior archived, Cal held pooled beats \(w_0\), stale plastic refuse/migrate, edge allowlist unchanged, `mcp_tools_new=0`, default pins fail-closed.
- **Not achieved if:** maturity mutates without unlock∧pin; fixtures still on `4e7891be…`; Cal claim without measured \(\mathrm{cal\_delta}\); new MCP tool/mode; L5 merge.

---

## 6. Stress-test (where this loses)

1. **Distribution shift:** reconsol rows are small (\(n_{+}=12\)); a hostile soak corpus could worsen security held Cal (already \(\mathrm{cal\_beats\_w0}=\mathrm{false}\) on security alone — pooled still passes). Simpler baseline that can beat 3522: **keep `ee35f1f…` frozen** and stay on plastic-only 3517–3521 adapters.
2. **Plastic invalidation storm:** every adapter with old `prior_hash` refuses until migrate — operational cost on multi-host fleets (residual soak).
3. **Fixture churn:** every harness that pins sha256 must rotate together; missed pin ⇒ CI red (feature, not bug).
4. **Cal regression risk:** if future retrain fails held pooled lift, rotation must not ship — gate on measured \(\mathrm{cal\_delta}<0\).

---

## 7. Decision

**Accept COGARCH-3522** as implemented: offline retrain with reconsolidation corpus, hash-rotated pin \(H'=\texttt{57319b31}\ldots\), plastic refuse/migrate, `retrain_ticket` honesty, prior archive, CI pins unchanged.
