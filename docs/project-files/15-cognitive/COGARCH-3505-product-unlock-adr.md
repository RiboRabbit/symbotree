# COGARCH-3505 | Product-Authorized Unlock — Default-On σ Load, E5 Clinic, Fleet Phase 0

**Type:** Architecture Decision Record (ADR) + product-ask record  
**Status:** Accepted — implementing (explicit product ask 2026-08-08)  
**Location:** `15-cognitive/`  
**Depends on:** COGARCH-3504 session evidence; COGARCH-3503 \(P_{\mathrm{load}}\); PoA `arrival: true`; WORLD-3406 `promote_ready`  
**Invariants preserved:** C1–C8; one `pack_context` tool; `pack_context` off `autonomy-edge`; eviction ≻ clamp; no L5 force-push to `main`; ADR D7 fixed-policy **eval** honesty (CI pin via explicit `LOAD=0`)  
**Product ask (verbatim intent):** unlock (1) E5 attending clinic, (2) default-on σ load, (3) E2–E∞ / fleet cognition

---

## 0. Assumptions

1. **[Master Roadmapper]:** This message is the **explicit product ask** required by WORLD-3300 / COGARCH-3500 to open E5 and E2–E∞ charters, and to authorize default-on σ load (previously a refused risk class).
2. **[Systems Architect]:** Unlock ≠ remove safety. E5 stays **sandbox + human merge** (false-promote to `main` = 0). Fleet Phase 0 ships **isolation proofs**, not multi-host sticky atlas.
3. **[AI/ML Specialist]:** Default-on loads a **frozen offline-calibrated prior**. CI Cal gates keep D7 fixed-policy snapshots via `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`. Do not claim online SGD.
4. **[Cognitive Neuroscientist]:** E5 auto-Dx→Rx is **proposal generation** (like a clinical decision-support list), not unsupervised action on production tissue (`main`).
5. **[Applied Mathematician]:** Default-on changes the Bernoulli enablement prior from \(P(\mathrm{load})=0\) (unset) to \(P(\mathrm{load})=1\) (unset); explicit off restores \(0\). Artifact miss ⇒ fixed (fail-closed).
6. **[Senior Developer]:** Historical WORLD-3406 `load_enabled_default: false` remains the **Cal-gate-time** receipt; runtime posture is updated in COGARCH-3505 evidence + PoA constraints.
7. **[Out-of-the-Box]:** Do not widen `AUTONOMY_EDGE_TOOLS` or add a second MCP tool to “unlock” clinic — extend `world_clinic` orchestration.
8. **[Algorithmic Master]:** Fleet Phase 0 tenant check is \(O(1)\) key partition on `tenant_id` / `world_id` prefix; full E3 CRDT merge is out of Phase 0.

---

## 1. Unlock matrix

| ID | Unlock | Mechanism | Hard safety | Metric / target |
|----|--------|-----------|-------------|-----------------|
| **3505** | Default-on σ load | `sigma_weights_load_enabled`: unset ⇒ ON; `0/false/off` ⇒ OFF | Bad artifact → fixed; D7 eval pin `LOAD=0` | `load_enabled_default=true`; honesty `calibrated:<hash>` when artifact present |
| **3506** | E5 attending clinic | σ-ranked Dx→Rx via existing heal/closed-loop | Sandbox only; `main_untouched`; no L5 auto-merge | `false_promote_to_main=0`; precision@K ≥ fixture floor |
| **3507** | Fleet Phase 0 (E2–E∞ charter open) | Tenant isolation stub + epoch open table | Zero cross-tenant weight/`H(S)` merge | `cross_tenant_leakage=0` adversarial suite |

---

## 2. Default-on math / claim

Let \(L\in\{0,1\}\) be the load enable bit.

\[
L =
\begin{cases}
0 & \text{if env}\in\{0,\mathrm{false},\mathrm{no},\mathrm{off}\}\\
1 & \text{otherwise (including unset)}
\end{cases}
\]

If \(L=1\) and artifact validates (feature dim + context keys), \(H=\texttt{calibrated:}\Vert h\); else \(H=\texttt{fixed}\).

**Complexity:** unchanged \(O(1)\) env parse + \(O(d\cdot|C|)\) artifact load with \(d=\mathrm{FEATURE\_DIM}=10\), \(|C|=4\).

**Given up:** ops must remember explicit `LOAD=0` for fixed-policy eval. **Gained:** deployments with a placed artifact get calibrated prior without tribal `export`.

---

## 3. E5 claim

Auto-Dx→Rx proposals select top-\(K\) loci by \(\sigma(v\mid C=\mathrm{heal})\) (or security), emit Rx plans through existing mutators, and **never** merge to `main` without human OVERSEER path.

\[
\mathrm{false\_promote\_to\_main}=0
\]

Falsification: any clinic path that sets `main_untouched=false` or force-pushes `main`.

---

## 4. Fleet Phase 0 claim

For tenants \(A\neq B\), weight tables and world Merkle digests are partitioned:

\[
\mathrm{Merge}(W_A,W_B)=\bot,\qquad H(S_A)\not\equiv H(S_B)\ \text{as shared mutable state}
\]

Measured by adversarial suite attempting cross-tenant read/merge → leakage count \(=0\).

E2 quotient atlas / E3 CRDT / E4 FS stitch / E6 sticky host / E∞ Cov→1 remain **chartered open** with Phase 0 stubs only — full implementations need follow-on tickets.

---

## 5. Build sequence

| Phase | Ticket | Build | Gate |
|------:|--------|-------|------|
| 35 | COGARCH-3505 | Default-on code + artifact placement + evidence | Ontology tests green; `load_enabled_default=true` |
| 36 | COGARCH-3506 | E5 attending clinic module + evidence | `e5_opened`; `false_promote=0`; edge stable |
| 37 | COGARCH-3507 | Fleet isolation Phase 0 + epoch open evidence | `cross_tenant_leakage=0`; epochs marked open |

---

## 6. Final-phase falsification

**Unlocked** iff committed evidence shows default-on authorized, E5 sandbox clinic green with zero false promotes to `main`, fleet Phase 0 isolation holds, edge allowlist unchanged, and full local CI green.

**Not unlocked** iff default-on without honesty stamp, E5 merges to `main`, edge widens, STREAM-302 rewritten, or cross-tenant leakage > 0.

---

## 7. Stress-test

- **[Systems Architect]:** Default-on in shared CI without `LOAD=0` poisons D7 eval — mitigate by `with_clean_env` pinning `LOAD=0` and documenting CI pin.
- **[Senior Developer]:** Opening E5 without `main_untouched` checks recreates L5 footgun — hard-fail clinic verify.
- **Where this breaks:** Full fleet multi-host (E6) is not this ticket; a single-tenant deployment does not need fleet isolation — simpler path skips 3507.
- **Scale limit:** Quotient atlas (E2) at corpus scale needs separate STREAM work; Phase 0 does not rewrite STREAM-302.
