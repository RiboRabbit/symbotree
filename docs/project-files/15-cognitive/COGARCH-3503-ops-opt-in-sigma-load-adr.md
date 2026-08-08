# COGARCH-3503 | Ops Opt-In Calibrated σ Load Gate — ADR

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted — implemented (fail-closed ops enablement precheck + runbook)  
**Location choice:** `15-cognitive/` (post-arrival COGARCH-3500 slice). Depends on WORLD-3406 E1 promote receipts but is **not** an E1 trainer/gate ticket; epic remains `COGARCH-3500`.  
**Depends on:** COGARCH-3502 PoA (`arrival: true`); WORLD-3406 Cal gate (`gate_pass`, `promote_ready`, non-fixture-heavy); WORLD-3404 load path (default-off + `weight_source` honesty)  
**Invariants preserved:** C1–C8; one `pack_context` tool; off `autonomy-edge`; `SYMBOTREE_SIGMA_WEIGHTS_LOAD` default **OFF**; E5 closed; no STREAM-302 rewrite  
**Out of scope:** Attending clinic (E5); runtime σ load default-on; second MCP tool; autonomy-edge allowlist widen; online SGD / per-pack retrain; Phase 7 fleet cognition

---

## 0. Problem statement

PoA arrived and WORLD-3406 stamped `promote_ready: true`, but ops still lack a **machine-checkable, fail-closed, reversible** procedure to set `SYMBOTREE_SIGMA_WEIGHTS_LOAD` for a deployment/session. Without a precheck, enablement becomes tribal knowledge and will be flipped on a red day against stale or fixture-heavy receipts.

This ticket ships the smallest post-arrival slice: a Python gate \(P_{\mathrm{load}}\), a one-page runbook, evidence JSON, CI hygiene so PoA pins stop needing restore hacks, and catalog phase 33. It does **not** flip the default.

---

## 1. Assumptions

1. **[Systems Architect]:** Enablement is a deployment/session decision outside the daemon binary. The gate authorizes; it does not mutate env templates or code defaults.
2. **[Senior Developer]:** `promote_ready` without a live content-hash echo is a lie after silent retrain — reuse WORLD-3406 `artifact_authority` + PoA `sha256_pin` on the gate receipt.
3. **[Applied Mathematician]:** Enablement is a decidable predicate over finite JSON + pins: \(P_{\mathrm{load}}(e)\in\{0,1\}\). No probabilistic promote claim beyond thresholds already measured in WORLD-3406.
4. **[AI/ML Specialist]:** Loading \(\hat{w}\) is **not** online learning. ADR D7 fixed-policy eval remains; do not score under the same σ-biased policy that generated labels; do not claim SGD.
5. **[Cognitive Neuroscientist]:** Mechanism borrowed = **frozen offline-calibrated prior** (like a consolidated prior loaded into working set), **not** wild plasticity / live synaptic update. Homeostasis and attention budgets are unchanged.
6. **[Algorithmic Master]:** Checker is \(O(B)\) SHA-256 + field reads over a constant number of receipts — same class as PoA.
7. **[Out-of-the-Box]:** Prefer runbook + fail-closed precheck over a second promote stack. If \(P_{\mathrm{load}}\) cannot be falsified in CI, ship markdown only — do not fake green.
8. **[Master Roadmapper]:** Default-on is a **different risk class** (distribution shift under live σ-biased policy vs fixed \(w_0\)) and is **refused** here. E5 remains a separate explicit ask.

---

## 2. Contract: \(P_{\mathrm{load}}\)

Let \(e\) be the tuple of pinned receipts (PoA JSON, WORLD-3406 gate evidence, ontology markers, edge allowlist).

\[
P_{\mathrm{load}}(e)=1 \iff
\begin{aligned}
&\mathrm{PoA.arrival}=1 \\
&\land\ \mathrm{gate\_pass}=1 \\
&\land\ \mathrm{promote\_ready}=1 \\
&\land\ \mathrm{fixture\_heavy}=0 \\
&\land\ \mathrm{content\_hash\_match}=1 \\
&\land\ \mathrm{land\_travel.pass}=1 \\
&\land\ \mathrm{edge\_byte\_stable}=1 \\
&\land\ \mathrm{pack\_context\_on\_edge}=0 \\
&\land\ \mathrm{load\_enabled\_default}=0 \\
&\land\ \mathrm{e5\_closed}=1
\end{aligned}
\]

**Default remains** \(\mathrm{load}=0\) in code, CI, and sample env even when \(P_{\mathrm{load}}=1\).

**Semantics of `ok: true`:** ops **may** set `SYMBOTREE_SIGMA_WEIGHTS_LOAD=1` for this checkout/deployment. It does **not** mean the flag is already on, and it does **not** open E5.

**Fail-closed:** any missing artifact, PoA pin mismatch on WORLD-3406, stale hash, fixture-heavy, edge drift, or `arrival: false` ⇒ \(P_{\mathrm{load}}=0\) and the runbook forbids enablement.

### Complexity

Let \(B\) be total cited JSON bytes. Then

\[
T=O(B),\qquad S=O(B_{\max})
\]

SHA-256 dominates. No retrain, no soak, no PageRank. Exactness traded: we cite committed receipts (same freshness class as PoA) rather than re-proving Cal live — **gain** CI stability / \(O(B)\) cost; **give up** detecting code regressions that leave old green JSON untouched (owned by originating unit tests).

---

## 3. Honesty + reversibility

| Path | `weight_source` | How measured |
|------|-----------------|--------------|
| Flag unset / off | `fixed` | Ontology unit tests + WORLD-3404 markers |
| Flag on + valid artifact | `calibrated:<content_hash>` | Daemon stamps hash from loaded artifact |
| Override env | `override:<content_hash>` | Existing WORLD-3404 path |

**Rollback:** unset `SYMBOTREE_SIGMA_WEIGHTS_LOAD` (or remove artifact) → immediate return to fixed \(w(C)\); no rebuild required (WORLD-3404 `rollback`).

---

## 4. Ops runbook (normative)

### Preconditions (machine)

```bash
PYTHONPATH=python/symbotree_orchestrator \
  python3 scripts/ops_opt_in_sigma_load.py
# expect: ok=true  load_enabled_default=false  e5_closed=true
```

Refuse enablement if exit code ≠ 0.

### Enable (session / deployment only)

1. Confirm checkout matches the receipts the gate just verified (same commit / image digest).
2. Place the WORLD-3406 maturity weight artifact where the daemon resolves it (see WORLD-3404 resolution order; maturity artifact path is documented on the 3406 receipt).
3. Export **only for this process/deployment**:

   ```bash
   export SYMBOTREE_SIGMA_WEIGHTS_LOAD=1
   ```

4. Smoke one world reply and assert `weight_source` starts with `calibrated:` and echoes the expected content hash.
5. Keep E5 closed. Do not widen `AUTONOMY_EDGE_TOOLS`.

### Disable (reverse)

```bash
unset SYMBOTREE_SIGMA_WEIGHTS_LOAD
# or restart without the var
```

Expect `weight_source: fixed`.

### Explicit refusals

| Ask | Response |
|-----|----------|
| “Turn calibrated load on by default in code/CI/sample env” | **Refuse.** Default-on is a different risk class: live σ-biased policy can shift the outcome distribution relative to fixed-\(w_0\) eval (ADR D7). Requires a separate ticket with its own falsifiers. |
| “Open attending clinic / auto-Dx→Rx” | **Refuse.** That is COGARCH-3500 Phase 6 / E5 — needs an *explicit* E5 ask, sandbox + human merge, false-promote rate \(=0\) to `main`. |

---

## 5. CI hygiene (WORLD-340x write quarantine)

**Problem:** sigma `write_evidence` / maturity pipeline tests rewrote committed WORLD-340x JSON, forcing PoA tests to `git checkout --` pinned paths.

**Rule:** committed docs under `docs/project-files/14-world/WORLD-340*.json` are written only when:

1. caller passes an explicit `path` / `evidence_dir` (tests → temp), **or**
2. `SYMBOTREE_WRITE_SIGMA_EVIDENCE=1` (intentional receipt refresh; update PoA pins in the same commit).

Mirrors `SYMBOTREE_WRITE_SOAK_EVIDENCE` for COGARCH-3501.

**Metric / target:** full `pytest -m "not integration"` leaves PoA-pinned WORLD-3404/3406 bytes unchanged without restore hacks (or only changes under the opt-in env).

---

## 6. Stress-test (required)

- **[Systems Architect]:** Opt-in flag without precheck → tribal flip on red day. Mitigated by machine-checkable \(P_{\mathrm{load}}\) + runbook refuse on `ok=false`.
- **[Senior Developer]:** Stale content-hash after silent retrain → pin + `content_hash_match` fail closed.
- **[AI/ML Specialist]:** Feedback risk if labels generated under σ-biased policy are used to re-score online — D7 fixed-policy eval kept; this ticket loads a **frozen** prior only.
- **[Out-of-the-Box]:** A one-page runbook + existing `sigma_weight_load` / ontology tests beat a new promote framework — shipped as precheck + runbook only; no second promote stack.
- **[Cognitive Neuroscientist]:** Not learning in the wild; offline-calibrated prior load.
- **Where this breaks:** If ops bypass the script and export the flag against a dirty tree, the gate cannot stop them — same class as any env-var footgun. Simpler approach that can outperform for a single operator: reading WORLD-3406 + PoA JSON by eye — the gate’s value is CI + shared refuse reasons, not interactive UX.
- **Scale limit:** Multi-megabyte receipts would make \(B\) painful; keep evidence compact (current ≪ 50 KB).

---

## 7. Build sequence

| ID | Build | Hard deps | Math / claim | Metric + target | Gate |
|----|-------|-----------|--------------|-----------------|------|
| **3503-0** | This ADR | PoA `arrival:true`; WORLD-3406 `promote_ready` | Enablement iff \(P_{\mathrm{load}}=1\); default \(\mathrm{load}=0\) | Schema review; no prod default flipped | ADR accepted |
| **3503-1** | Python precheck + unit tests | 3503-0 | Deterministic: same inputs ⇒ same `ok` | Refuse paths covered | Checker green |
| **3503-2** | Runbook + evidence JSON | 3503-1 | Opt-in reversible; honesty distinguishable | `load_enabled_default=false`; edge pin stable | JSON committed |
| **3503-3** | CI hygiene for sigma writes | 3503-1 | Working-tree receipts stable under pytest | No WORLD-340x churn without env | Hygiene green |
| **3503-4** | Catalog phase 33 + §6 update | 3503-2 | Post-arrival posture documented | `next_open(33)=None`; E5 closed | Ticket `implemented` |

---

## 8. Final-phase falsification

**Goal achieved** iff committed evidence has `ok: true`, `load_enabled_default: false`, `opt_in_path_documented: true`, `e5_closed: true`, `edge_byte_stable: true`, catalog phase 33 `implemented` with `next_open(33)=None`, ontology default still OFF, and full local CI green **without** committing incidental WORLD-340x churn.

**Goal not achieved** iff any of: default flipped ON; E5 opened; gate returns `ok: true` on PoA-false / stale-hash / fixture-heavy; edge allowlist widened; STREAM-302 rewritten; or evidence claims success while `falsification` conditions fire.
