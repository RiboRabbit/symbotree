# COGARCH-3517 | Durable plastic artifact (hash-audited; never silent maturity overwrite)

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted — implementing  
**Location:** `15-cognitive/`  
**Depends on:** COGARCH-3516 plastic overlay → ontology tint; COGARCH-3515 guarded online plasticity; COGARCH-3508 calibrated maturity `ee35f1f…`; 3509–3514 honesty non-regress  
**Invariants preserved:** C1–C8; one `pack_context` tool; `pack_context` off `autonomy-edge`; eviction ≻ clamp; no L5 auto-merge; clinic stays `sandbox_human_merge` / `main_untouched`; no STREAM-302 rewrite; ADR D7 eval pin via `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`; CI `policy=fast`; **fail-closed plasticity default** via `SYMBOTREE_PLASTICITY=0`; **3507 cross-tenant refuse**; **3512–3516 honesty non-regress**; **zero silent maturity FS mutation**  
**Out of scope:** new MCP tools / new `pack_context` modes; public-edge mutators; L5 auto-merge; CLOUD-1607 full E4 FS stitch / multi-host plastic sync; continuous STDP; silent maturity-file mutation; CI default `PLASTICITY=1`; auto-set `promote_ready=true` without human authorize

---

## 0. Assumptions

1. **[Master Roadmapper]:** Ships **3517 only** — durable plastic checkpoint distinct from maturity prior. E4 multi-host plastic sync remains residual.
2. **[Systems Architect]:** Persistence rides the existing `plasticity` honesty envelope on `land` / `roam` / `evolve` — **no new MCP tool, no new mode enum**.
3. **[Senior Developer]:** Maturity loader in `ontology.rs` remains the sole maturity authority; plastic artifact never shares that filename.
4. **[Algorithmic Master]:** Persist/load \(O(d)\) with \(d=40\); hash over flat weights + metadata; no full-corpus rescan.
5. **[AI/ML]:** Durable artifact is a **separate checkpoint** (fine-tune adapter semantics), not a rewrite of the 3508 base prior. Eval remains frozen under `LOAD=0` / `PLASTICITY=0`.
6. **[Cognitive Neuroscientist]:** Memory consolidation WM→LTM: session overlay may become a durable plastic prior only after consolidation predicates (Cal + env pins + human promote gate). Measurement sessions keep plasticity off and never promote. Homeostatic box \(\Pi_{\mathcal{C}}\) remains invariant across persist/reload/tint.
7. **[Out-of-the-Box]:** Constraint is the feature — separate filename + hash pin + human `promote_ready` prevent silent “maturity overwrite by accident.”
8. **Product ask:** 3516 ADR Phase 2 froze durable plastic artifact as next; implement now.

---

## 1. Problem

3515/3516 maintain session-local \(w^{\mathrm{plastic}}_{\mathrm{session}}\) under \(\Pi_{\mathcal{C}}\) and may tint σ when gated. Process death discards the overlay. Need an optional **durable plastic artifact** loadable on later sessions under the same gates, with human-gated promote and **zero silent maturity FS mutation**.

---

## 2. Mechanism (named — no metaphor)

### 2.1 Biological / ML borrows → engineering properties

| Borrow | Mechanism | Engineering property |
|--------|-----------|----------------------|
| Memory consolidation WM→LTM | Cal + LOAD/PLASTICITY + human `promote_ready` | Session overlay becomes durable prior only after predicates |
| Homeostatic synaptic scaling | Box clip \(\Pi_{\mathcal{C}}\) from 3515 | \(\|w-w_0\|_\infty\le\varepsilon\) after persist/reload/tint |
| Eval freeze | `LOAD=0` / `PLASTICITY=0` | No durable load/write; deterministic ranks |
| Fine-tune adapter file | Separate path from base checkpoint | `.symbotree/sigma-weights-plastic-v1.json` ≠ maturity filename |
| Credit assignment | Existing clinic/hub residuals | No parallel ranking universe |

### 2.2 Artifact schema

\[
A_{\mathrm{plastic}}
=
\big(
  w^{\mathrm{plastic}},\;
  w_0^{\mathrm{hash}}=\texttt{ee35f1f}\ldots,\;
  \varepsilon,\;
  \mathrm{content\_hash}(A_{\mathrm{plastic}}),\;
  \mathrm{promote\_ready},\;
  \mathrm{schema}
\big)
\]

**Path:** `.symbotree/sigma-weights-plastic-v1.json` (gitignored under `.symbotree/*`; never the maturity filename).

**Schema id:** `symbotree.sigma_weights_plastic.v1`

**content_hash:** SHA-256 over canonical JSON of `{schema, ticket, prior_hash, epsilon, promote_ready, updates_applied, weights}` (excludes `content_hash` itself) — \(O(d)\).

### 2.3 Load precedence (armed path)

1. If `LOAD=0` or `PLASTICITY=0` ⇒ frozen maturity/fixed path; **no** plastic load/write.
2. Else if Cal fails ⇒ refuse plastic load/write (`cal_gate_failed`).
3. Else if durable artifact present + schema/hash valid + `prior_hash` matches current maturity pin ⇒ seed session overlay from \(A_{\mathrm{plastic}}\) (then 3516 tint may apply when `updates_applied>0`).
4. Else session overlay bootstraps from calibrated prior as today (3515).
5. Persist: only when gated **and** `SYMBOTREE_PLASTIC_DURABLE_WRITE∈{1,true,on,yes}` after an admitted update; **default no write in CI**.
6. Promote: `promote_ready` stays `false` until `SYMBOTREE_PLASTIC_PROMOTE_AUTHORIZE` human/ops signal at write time; promote API **refuses** maturity path and never overwrites maturity bytes.

### 2.4 Honesty envelope field adds (not a new mode)

- `durable_ticket: "COGARCH-3517"`
- `durable_loaded: bool`
- `durable_written: bool`
- `durable_path` (relative / redacted)
- `durable_content_hash`
- `promote_ready: bool` (false by default)
- `maturity_fs_mutated: false` always under this ticket’s paths
- keep 3515/3516 fields: `applied`, `tint_applied`, `tint_reason`, `cal_gate`, `clip`, `mcp_tools_new=0`

---

## 3. Math claim / complexity

| Step | Bound |
|------|-------|
| Gate checks | \(O(1)\) |
| Hash / serialize \(d=40\) weights | \(O(d)=O(1)\) |
| Load / persist artifact | \(O(d)\) I/O + hash |
| Full-corpus rescan | **refused** |
| Exact Bayes / multi-host CRDT plastic sync | **refused** (post-3517 / E4) |

**[Applied Mathematician]:** Clip invariant is preserved by re-projecting on load if needed and refusing artifacts with \(\|w-w_0\|_\infty>\varepsilon\). Reload roundtrip identity (within float tolerance) is the measurable claim; no closed-form claim of clinic Precision@K without held labels.

---

## 4. Metrics / gate

| Metric | Target | How measured |
|--------|--------|--------------|
| Silent maturity drift | **0** | maturity `content_hash` + file sha256 identical across N≥3 lands / persist paths |
| Tint/durable under default CI pins | **0** | `tint_applied=false`, `durable_written=false` in CI |
| Cal bypass durable load | **0** | adversarial suite |
| Edge mutator | **0** | `AUTONOMY_EDGE_TOOLS` byte-stable (len=8) |
| Weight explosion | \(\|w-w_0\|_\infty\le\varepsilon\) | unit + reload |
| Auto promote_ready | false unless human authorize | unit + evidence |
| Non-regress 3508–3516 | envelopes present | live land/roam/evolve |
| `mcp_tools_new` | **0** | schema inventory |
| Auto-merge | false | promote/policy |

Defaults unchanged: \(\eta=0.01\), \(\lambda=0.1\), \(\varepsilon=0.25\).

Env pins:

| Env | Default | Effect |
|-----|---------|--------|
| `SYMBOTREE_SIGMA_WEIGHTS_LOAD` | `0` (CI) | fail-closed; no plastic load/write |
| `SYMBOTREE_PLASTICITY` | unset/`0` | fail-closed |
| `SYMBOTREE_PLASTIC_DURABLE_WRITE` | unset/`0` | no durable write |
| `SYMBOTREE_PLASTIC_PROMOTE_AUTHORIZE` | unset/`0` | `promote_ready=false` |

---

## 5. Falsifiers

- Silent maturity overwrite / rewrite under any 3517 path (including “promote”).
- Cal bypass durable load (`durable_loaded=true` without calibrated maturity).
- Edge allowlist gains `pack_context` or any plastic mutator tool.
- \(\|w-w_0\|_\infty>\varepsilon\) after reload.
- New MCP tool or new `pack_context` mode.
- L5 auto-merge / `main` promotion by closed-loop.
- CI default `PLASTICITY=1` or durable write enabled in CI jobs.
- `promote_ready=true` without human authorize env.
- 3508–3516 honesty envelopes regress on private-plane.

---

## 6. Stress-test

- **Breaks:** Stale adapter vs new maturity hash — if maturity pin rotates, durable `prior_hash` mismatch refuses load (correct fail-closed; operator must re-seed). Promote confusion with maturity — adversarial path pointing at maturity filename is refused.
- **Scales badly:** Overfit replay across sessions — durable weights from a noisy session can systematically bias retrieval until artifact is deleted; multi-host without E4 bit-identity diverges.
- **Dumb wins:** Session-only 3515/3516 overlay (no durable) and frozen calibrated weights (`PLASTICITY=0`) beat fancy durable plastic on short deterministic eval fixtures — that is the intended CI path.
- **Overfit:** Persisting after few large residuals pins box corners across sessions; human promote gate is the systems-level consolidation brake.

---

## 7. Residual risks

1. Plane redeploy required for live enablement proof of durable fields on private-plane binary.
2. Multi-host plastic sync blocked on E4 (CLOUD-1607 residual).
3. Parallel tests must not leak `PLASTICITY=1` / `LOAD=1` / durable-write pins (serial `PlasticTestGuard` + restore maturity sha).

---

## 8. Roadmap (buildable)

| Phase | Build | Deps | Math claim | Metric | Gate |
|------:|-------|------|------------|--------|------|
| **0 (3515 done)** | Guarded overlay + envelope | 3514 | \(\Pi_{\mathcal{C}}\) bound; \(O(d)\) | LOAD=0 drift=0 | live MCP |
| **1 (3516 done)** | Overlay → ontology tint | Phase 0 | score Δ bounded by clip | tint CI=0 | live MCP |
| **2 (this PR)** | Durable plastic artifact + honesty | Phase 1 | hash-audited persist/reload; promote≠maturity | promote_ready=false until human; maturity sha unchanged | tests + draft PR + live MCP |
| **N (residual)** | E4-gated multi-host plastic sync | E4 + 3517 | CRDT/LWW on plastic deltas | cross-host drift=0 same tenant | else prove single-host only |

**Final falsifiable end-state:** Under operable private-plane with calibrated maturity, enabling plasticity + durable write yields a separate plastic artifact with clip-bounded weights, `promote_ready=false` unless authorized, and unchanged maturity hash `ee35f1f…` / file sha256. Under default CI pins, N≥3 lands leave `durable_written=false`, `tint_applied=false`, maturity bytes identical. Failure of either proves the goal was not achieved.

---

## 9. What this PR does *not* do

- Widen `autonomy-edge` / set `SYMBOTREE_ALLOW_TOOLS=all`.
- Add a new MCP tool or `pack_context` mode.
- Rewrite STREAM-302.
- L5 auto-merge to `main`.
- CLOUD-1607 full E4 FS stitch / multi-host plastic sync.
- Silently overwrite `.symbotree/sigma-weights-maturity-v1.json`.
- Continuous STDP / unbounded spike logs.
- Reopen 3510–3516 as product work beyond non-regress + thin wiring.
- Make `PLASTICITY=1` the CI default.
- Auto-set `promote_ready=true` without explicit human/ops authorize.
