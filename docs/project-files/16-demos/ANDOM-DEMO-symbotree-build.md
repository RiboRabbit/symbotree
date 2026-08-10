# ANDOM-DEMO — Symbotree tackles a build problem

**Type:** Live MCP build demo (sample app + evidence)  
**Date:** 2026-08-10  
**World:** `andom-demo-b7d1`

## Assumptions (stated before build)

1. Language = C, so DECODER-501 `parameterized_query` codegen exists on the private plane.
2. App lives under `samples/andom/` for humans; allowlisted mirror under `.symbotree/fixtures/andom/` for tip catch-up.
3. New files are invisible to `plane_checkout` until merge/staging — live surgery proof uses the already-tipped fixture `.symbotree/fixtures/raw_sql.c`.

## Problem framing

**[Systems Architect]** Isolate a single failure domain: one ledger write site (`RawSQLExecution`) behind a stub SQL executor. No network, no real DB — the risk is *string construction*, not storage.

**[Cognitive Neuroscientist]** Capacity \(B=8\) models working-memory limits: when the open set saturates, admit fails closed (homeostasis / refuse-under-load), rather than silently dropping oldest tags (which would be unchecked synaptic overwrite).

**[Applied Mathematician]** Concatenation attack surface: for alphabet \(\Sigma\) and tag length \(n\), adversarial strings live in \(\Sigma^n\). Bound parameters collapse the query *text* to a constant template; user bytes never enter the SQL AST. Proof sketch: if `execute_sql_bound(q, p)` treats `p` as a typed value (not spliced text), then \(\forall p \in \Sigma^*\), the statement shape is invariant — injection requires a different vulnerability class.

**[Algorithmic Master]** Open-set ops are \(O(1)\) admit check + \(O(n)\) mean with \(n\le B=8\) (constant in practice). Surgery itself is \(O(|T|)\) on the target subtree with \(O(1)\) rollback pointer restore (DECODER-504) — not a full-file rewrite.

**[AI/ML Specialist]** The LLM never emits source; it proposes / selects SurgeryIntents against NodeHash. Credit assignment for the heal goes to the SMT-gated decoder, avoiding the usual codegen overfitting (hallucinated APIs).

**[Out-of-the-Box]** Tip lag is not only a constraint — it is the demo's teaching feature: show why session staging / plane tip catch-up exists, instead of pretending every workspace path is live on the MCP plane.

## What shipped (Phase 0 PoC)

- `samples/andom/andom_vuln.c` — intentional `snprintf` SQL concat
- `samples/andom/andom.c` — healed `execute_sql_bound` form
- Tests: capacity, reject bounds, mean energy, overflow refuse
- Live MCP evidence: land → roam → comprehend → quest → query → edit → surgery dry_run → heal-queue → closed-loop dry_run

## Metrics & targets

| Metric | Target | Observed |
|--------|--------|----------|
| Unit tests | 100% pass | pass |
| Pack reduction (3-file batch) | \(R \ge 0.75\) | \(R \approx 0.905\) |
| Surgery fidelity outside span | identical | `true` |
| LLM syntax bypassed | true | `true` |
| Closed-loop `main_untouched` | true | `true` |
| False promote to main | 0 | 0 |

## Buildable roadmap

### Phase 0 — PoC (this PR)
- **Build:** Andom vuln+healed+tests; evidence JSON; fixture mirror
- **Depends:** private-plane MCP; DECODER-501 C parameterized_query
- **Claim:** Replace on `RawSQLExecution` preserves outside bytes; \(R\ge0.75\) packing on sample batch
- **Metric:** evidence acceptance block all `true`
- **Gate:** `make test` green; evidence falsifiers unchecked

### Phase 1 — Plane-native Andom surgery
- **Build:** After merge to `main`, re-run `execute_ast_surgery` on `.symbotree/fixtures/andom/andom_vuln.c` with `apply=true` (allowlisted)
- **Depends:** tip catch-up (`plane_tip == origin/main` including Andom fixture)
- **Claim:** `bytes_source=plane_checkout`, `persisted=true`, `plane_persisted=true`
- **Metric:** post-apply reparse `ok`; healed body matches Phase 0
- **Gate:** no session cache miss on fixture path

### Phase 2 — SAST-first Andom finding
- **Build:** Wire Andom vuln into differential SAST / heal-queue ingest as a first-class finding
- **Depends:** Phase 1 path addressable; SAST rule for raw SQL concat
- **Claim:** ingest classifies `bug_fix` with repro steps; closed-loop shadow heal localizes `RawSQLExecution`
- **Metric:** `list_heal_queue` contains Andom fingerprint; shadow `healed=true`
- **Gate:** localization no longer `skipped_unlocalized`

### Phase 3 — Real bound executor
- **Build:** Replace stub `execute_sql_bound` with sqlite3 prepared statements
- **Depends:** Phase 0 API stable
- **Claim:** adversarial tags never appear in `sqlite3_sql()` text of prepared stmt
- **Metric:** property test: 1000 fuzz tags, 0 appear in prepared SQL text
- **Gate:** fuzz suite green under ASAN

### Phase N — Falsifiable end-state
**Achieved if:** (a) Andom heal is plane-applied without hand transfer, (b) packing \(R\ge0.75\) on Andom sources with `context_loss=false`, (c) closed-loop never touches `main`, (d) fuzz shows 0 SQL-text leaks of user tags.

**Not achieved if:** any of (a)–(d) fail on a clean main tip with allowlisted fixtures present.

## Stress-test (where this breaks)

1. **Analogy limit:** \(B=8\) working-memory metaphor does not justify capacity choice for a production ledger — a simpler unbounded ring buffer or DB table would outperform for real traffic.
2. **Scale:** structural surgery on one named function is \(O(|T|)\); a codebase with thousands of isomorphic concat sites needs batch intents + ranking, not one-off demo transfers.
3. **Simpler approach wins when:** the app is greenfield and you can just write parameterized SQL from day one — Symbotree's value is *healing existing* concat sites under fidelity + SMT gates, not beating `sqlite3_prepare` on a blank file.

## Evidence

See [`samples/andom/evidence/ANDOM-demo-evidence.json`](../../samples/andom/evidence/ANDOM-demo-evidence.json).
