# COGARCH-3504 | Opt-In Calibrated-Load Session Evidence — ADR

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted — implemented (env-scoped session harness + honesty/rollback evidence)  
**Location choice:** `15-cognitive/` (post-gate COGARCH-3500 slice after COGARCH-3503). Not an E1 trainer ticket; epic remains `COGARCH-3500`.  
**Depends on:** COGARCH-3503 \(P_{\mathrm{load}}=1\), `ok: true`); COGARCH-3502 PoA (`arrival: true`); WORLD-3406 (`gate_pass`, `promote_ready`); WORLD-3404 load path + `ontology.rs` calibrated stamp tests  
**Invariants preserved:** C1–C8; one `pack_context` tool; off `autonomy-edge`; `SYMBOTREE_SIGMA_WEIGHTS_LOAD` default **OFF**; E5 closed; no STREAM-302 rewrite; ADR D7 fixed-policy eval honesty  
**Out of scope:** Attending clinic (E5); runtime σ load default-on; second MCP tool; autonomy-edge allowlist widen; online SGD / per-pack retrain; Phase 7 fleet cognition; claiming Cal lift under σ-biased live policy

---

## 0. Problem statement

COGARCH-3503 authorized ops to *may* set `SYMBOTREE_SIGMA_WEIGHTS_LOAD` when \(P_{\mathrm{load}}=1\). It did **not** prove that an opt-in session actually stamps distinguishable honesty and rolls back to `fixed` without rebuild. Without that session evidence, enablement remains an unexercised runbook step.

This ticket ships the smallest post-gate slice: an **env-scoped** session harness, honesty + rollback predicates, machine-checkable evidence JSON, and catalog phase 34. It does **not** flip the default and does **not** open E5.

**[Out-of-the-Box]:** `ontology.rs` already owns `calibrated_load_requires_explicit_flag_and_stamps_hash` (plus refuse-on-bad-artifact tests). Do **not** invent a second weight stack — aggregate + env-isolate + evidence those tests.

---

## 1. Assumptions

1. **[Systems Architect]:** Session enablement is process-local. Shared CI process env must not poison sibling tests — RAII / `ScopedLoadEnv` restores prior env on exit.
2. **[Senior Developer]:** `calibrated:` without echoing the loaded artifact `content_hash` is a lie after artifact swap — require `weight_source == calibrated:<content_hash>` exact match.
3. **[Applied Mathematician]:** Session enablement is gated by the prior discrete predicate: enable only if \(P_{\mathrm{load}}=1\); default remains \(\mathrm{load}=0\). Rollback is immediate: \(\mathrm{unset}\Rightarrow\mathrm{fixed}\).
4. **[AI/ML Specialist]:** This loads a **frozen offline-calibrated prior**. Do not claim online learning, SGD, or Cal improve-under-σ-policy. Keep ADR D7 fixed-policy eval.
5. **[Cognitive Neuroscientist]:** Mechanism borrowed = **consolidated offline prior → working set → unload**, not wild plasticity / live synaptic update. Attention budgets and homeostasis are unchanged.
6. **[Algorithmic Master]:** Harness is \(O(B)\) cite-and-verify over constant receipts + \(O(|S|)\) ontology marker scan. Rust unit tests that actually resolve weights remain \(O(1)\) per fixture (constant feature dim).
7. **[Master Roadmapper]:** Default-on and E5 are separate risk classes and stay closed. Next *product* fork after this ticket is still E5 — only on an explicit ask.
8. **[Ultra-Realistic Creative]:** Illustrative only — an operator exports the flag in one shell for a smoke reply, asserts `calibrated:<hash>`, then `unset` and expects `fixed`. Not a claim that CI permanently enables load.

---

## 2. Contract: session opt-in

Let \(P_{\mathrm{load}}\) be the COGARCH-3503 fail-closed gate. Let \(H(w)\) be the honesty string for resolved weights \(w\).

\[
\begin{aligned}
\mathrm{session\_enable} &\iff P_{\mathrm{load}}=1 \land \mathrm{process\text{-}local\ env} \\
\mathrm{load\_default} &= 0 \quad\text{(code, CI, sample env)} \\
H(w_{\mathrm{cal}}) &= \texttt{calibrated:}\Vert \mathrm{content\_hash}(artifact) \\
\mathrm{rollback} &\Rightarrow H(w)= \texttt{fixed},\ \text{no rebuild}
\end{aligned}
\]

**Semantics of `ok: true`:** the opt-in session path was exercised under a process-local enable; honesty echoes the artifact hash; rollback restored `fixed`; default remains OFF; E5 closed; edge byte-stable. It does **not** mean the flag is on in CI or prod.

### Complexity

Let \(B\) be cited receipt bytes and \(S\) ontology source bytes:

\[
T=O(B+|S|),\qquad S_{\mathrm{space}}=O(B_{\max})
\]

Exactness traded: session evidence cites existing Rust honesty tests rather than spawning a second daemon weight resolver in Python — **gain** no dual stack / \(O(B+|S|)\) CI cost; **give up** a Python-native live resolve (owned by `ontology.rs` unit tests, which CI already runs via `cargo test`).

---

## 3. Honesty + rollback predicates

| Step | Predicate | How measured |
|------|-----------|--------------|
| Flag off (baseline) | `weight_source = fixed` | Ontology markers + `default_weight_source_is_fixed_*` |
| Flag on + valid artifact | `weight_source = calibrated:<content_hash>` exact | `calibrated_load_requires_explicit_flag_and_stamps_hash` |
| Flag on + bad artifact | refuse → fall back `fixed` | `refuse_load_on_feature_dim_mismatch_*`, `refuse_load_on_missing_context_keys` |
| Unset / rollback | immediate `fixed`, no rebuild | same calibrated-load test after `remove_var` |
| Env isolation | sibling env restored | `ScopedLoadEnv` RAII in Python harness |

**Floor honesty (ADR D7):** under opt-in session, do not re-score labels under the same σ-biased policy that generated them; do not claim Cal lift from live σ-biased policy. PoA pins and edge pin stay stable.

---

## 4. Session runbook (normative)

### Preconditions

```bash
PYTHONPATH=python/symbotree_orchestrator \
  python3 scripts/ops_opt_in_sigma_load.py
# expect: ok=true  load_enabled_default=false  e5_closed=true

PYTHONPATH=python/symbotree_orchestrator \
  python3 scripts/ops_opt_in_load_session.py
# expect: ok=true  session_opt_in_exercised=true  rollback_to_fixed=true
```

Refuse the session if either exit ≠ 0.

### Enable (process-local only)

1. Confirm \(P_{\mathrm{load}}=1\) on this checkout.
2. In **one** process / test harness only (never shared CI default):

   ```bash
   export SYMBOTREE_SIGMA_WEIGHTS_LOAD=1
   ```

3. Place / point at a valid weight artifact; smoke a world/locus reply.
4. Assert `weight_source` equals `calibrated:<content_hash>` for that artifact.
5. Keep E5 closed. Do not widen `AUTONOMY_EDGE_TOOLS`. Do not set the flag in sample env or CI defaults.

### Disable (rollback)

```bash
unset SYMBOTREE_SIGMA_WEIGHTS_LOAD
```

Expect `weight_source: fixed` immediately (WORLD-3404 rollback; no rebuild).

### Explicit refusals

| Ask | Response |
|-----|----------|
| “Turn calibrated load on by default” | **Refuse.** Different risk class: distribution shift under live σ-biased policy vs fixed \(w_0\) (ADR D7). Cite COGARCH-3503 ADR. |
| “Open attending clinic / auto-Dx→Rx” | **Refuse.** COGARCH-3500 Phase 6 / E5 — needs an *explicit* E5 ask. |

---

## 5. CI hygiene

Reuse COGARCH-3503 quarantine: committed WORLD-340x / PoA JSON are not rewritten by default unit tests. Session tests isolate env via `ScopedLoadEnv` / monkeypatch and write evidence only to temp paths or when `SYMBOTREE_WRITE_SIGMA_EVIDENCE=1`.

**Metric / target:** full `pytest -m "not integration"` leaves PoA-pinned WORLD-3404/3406 and PoA JSON bytes unchanged without restore hacks.

---

## 6. Stress-test (required)

- **[Systems Architect]:** Enabling the flag in shared CI process env poisons sibling tests — mitigated by process-local RAII env guard that restores prior value on exit (including exception paths).
- **[Senior Developer]:** Calibrated stamp without hash echo is a lie after artifact swap — require `calibrated:<content_hash>` exact match to loaded artifact (existing Rust test + harness markers).
- **[AI/ML Specialist]:** Do not claim online learning or Cal improve-under-σ-policy; keep D7 fixed-policy eval; this is loading a frozen offline-calibrated prior.
- **[Out-of-the-Box]:** Existing `calibrated_load_requires_explicit_flag_and_stamps_hash` covers the load/honesty/rollback core — ship evidence aggregator + env-scoped harness only; no second weight stack.
- **[Cognitive Neuroscientist]:** Not learning in the wild; consolidated offline prior into working set, then unload.
- **Where this breaks:** If an operator exports the flag in a long-lived shared supervisor without the harness, sibling children inherit it — same class as any env footgun. Simpler approach that can outperform for a single smoke: run the Rust unit test alone — the harness’s value is gated enablement (\(P_{\mathrm{load}}\)) + machine-checkable evidence + env isolation contract for Python/CI.
- **Scale limit:** Spawning full `cargo test --workspace` inside every Python unit test would dominate wall time; evidence cites markers + existing cargo CI instead of nested full-workspace runs.

---

## 7. Build sequence

| ID | Build | Hard deps | Math / claim | Metric + target | Gate |
|----|-------|-----------|--------------|-----------------|------|
| **3504-0** | This ADR | COGARCH-3503 `ok:true`; PoA `arrival:true` | Session enable only if \(P_{\mathrm{load}}=1\); default \(\mathrm{load}=0\); rollback ⇒ fixed | Schema review; no prod default flipped | ADR accepted |
| **3504-1** | Env-scoped harness + unit tests | 3504-0 | Deterministic honesty string; RAII restore | Refuse + calibrated echo + rollback covered | Checker green |
| **3504-2** | Evidence JSON + thin glue | 3504-1 | `weight_source` distinguishable; unset restores fixed | `load_enabled_default=false`; edge pin stable | JSON committed |
| **3504-3** | Catalog phase 34 + COGARCH-3500 §6 | 3504-2 | Post-gate session posture documented | `next_open(34)=None`; E5 closed | Ticket `implemented` |

---

## 8. Final-phase falsification

**Goal achieved** iff committed evidence has `ok: true`, `load_enabled_default: false`, `session_opt_in_exercised: true`, `weight_source_calibrated_echo: true`, `rollback_to_fixed: true`, `e5_closed: true`, `edge_byte_stable: true`, `poa_arrival_cited: true`, catalog phase 34 `implemented` with `next_open(34)=None`, ontology default still OFF, and full local CI green **without** committing incidental WORLD-340x / PoA churn.

**Goal not achieved** iff any of: default flipped ON; E5 opened; session claims `ok` without calibrated hash echo or without rollback; edge allowlist widened; STREAM-302 rewritten; or evidence claims success while listed `falsification` conditions fire.
