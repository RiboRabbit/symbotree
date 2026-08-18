# SYMBODOC-3807 | Conflict Priority + optional Cheeger / Ising

**Type:** Ticket  
**Status:** Implemented  
**Priority:** 208  
**Depends on:** SYMBODOC-3804, SYMBODOC-3805  
**Epic:** SYMBODOC-3800  
**Default:** Features **off** unless corpus flags `conflict_rate>0.01` or \(|C|>5000\), **and** an explicit flag is set.

## Intent

Handle contradictory sources without dropping OpenAPI MUST. Optional community pack (Cheeger) and consistency projection (Ising/BP) for large/conflicted corpora.

## Build

- Conflict Priority Stack: OpenAPI MUST ≻ prose MUST ≻ SHOULD ≻ EXAMPLE
- Linked-pair graph from **rule** contradict edges (3805 `EntailLabel` polarity + deterministic OpenAPI-vs-prose / same-pred pairing). Neural NLI is **not** shipped.
- Projection: drop lower-priority endpoint of each frustrated edge. Two OpenAPI MUSTs: neither dropped; frustration reported (`conflict_ok=false`).
- Optional: Fiedler sweep to restrict pack to query community (never drops OpenAPI MUST)
- Feature flags + honesty fields `frustration`, `community_restricted`, `cheeger_on`, `ising_on`, `cheeger_eval`

## Complexity

- Priority key: \(O(1)\) per card. Projection: \(O(|E_{\mathrm{link}}|)\). Space \(O(|C|+|E_{\mathrm{link}}|)\).
- Default-off skip: \(O(|C|\cdot A_{\mathrm{args}})\) polarity peek, no graph allocation when no mixed sources and no opposite arg polarities (\(|C|\le 5000\)).
- BP on trees: \(O(|C|)\); general graphs: capped Gibbs (`GIBBS_CAP=16`)
- Lanczos / dense Jacobi community: \(O(k|E|)\) when enabled, \(k=2\); Jacobi for \(n\le 64\) (eval graph; no new crates)
- **Give up** global sparsest cut optimum (UG-hard); Cheeger sweep approximate

## Math claims

1. Priority projection never decreases OpenAPI MUST recall. OpenAPI MUST is uniquely maximal (key \(0\)), so it is never the lower-priority endpoint. Proof: any other card has key \(\ge 1\). Two OpenAPI MUSTs (both key \(0\)) are left frustrated (fail-closed honesty).
2. Frustration \(\mathrm{Frustr}(S)\le 0.02\) after projection on eval conflict set.
3. Cheeger sweep conductance within classical \(\lambda_2/2\le h\le\sqrt{2\lambda_2}\) motivation (report \(\lambda_2\), \(h\)). Not a UG-hard cut solver. `cheeger_eval=skipped` on the default path — **do not claim +0.08 F1**.

## Metrics / acceptance

| Metric | Target | Measured |
|--------|-------:|----------|
| OpenAPI MUST recall under conflicts | \(1.0\) | **1.0** mixed-conflict + EC5 + EC11 |
| Frustration | \(\le 0.02\) | **0** on mixed-conflict after drop; two-OpenAPI-MUST case reports remaining frustration (not silent) |
| Flag-off overhead vs 3804 | \(\le 5\%\) latency | release \(n=200\), \(\lvert C\rvert=80\) no-conflict: skip/pack **0.0379** (skip=144µs, pack=3.81ms). Debug skip/pack=0.0776 (5% gate is release-only; debug asserts skip < pack). |
| Default-off selected ids | bit-identical to 3804 | `openapi-only.json` `docs_pack_gated.selected == docs_pack.selected` |
| Multi-hop F1 lift when on | \(\ge +0.08\) vs top-k | **`cheeger_eval=skipped`** on default. Flag-on synthetic 2-community reports \(\lambda_2\), \(h\) and keeps OpenAPI MUST recall 1.0. **+0.08 F1 not claimed.** |
| `mcp_tools_new` | \(0\) | catalog 17 tools, 9-value mode enum |
| `allowlist.rs` | empty diff vs origin/main | empty |
| STREAM prefix | unchanged | no `CACHE_LINE_*` edits |
| `ppr_wired` | `false` | docs replies |
| Neural NLI | not shipped | no ONNX/MiniLM; ECE tests remain skipped |
| Docs session \(\rho\) | not this ticket | 3809 measured \(\rho=0.3836387434554974\); Dual-Baseline ok; floor miss. Not recooked. |

## Implementation (3807)

Library-first: `crates/symbotree-decoder/src/symbodoc/conflict.rs`. Wired through `docs_pack_gated` **after Hess admit, before osmotic fill**. Daemon honesty on the existing 3808 docs envelope. **No new MCP tool. No new mode.**

Osmotic rank now uses the same 4-level stack, so OpenAPI MUST outranks prose MUST even without a frustrated edge. All-Md 3804 fixtures keep MUST≻SHOULD≻EXAMPLE order (bit-identical).

Cheeger/Ising auto-enable only if `cheeger`/`ising` flags are on **and** (`conflict_rate>0.01` or \(|C|>5000\)). Default-off does not allocate community state.

## Tests

| Test | Result |
|------|--------|
| `mixed_conflict_openapi_must_retained_prose_dropped` | PASS (recall 1.0, Frustr ≤ 0.02) |
| `example_vs_openapi_must_drops_example_ec5` | PASS |
| `prose_must_vs_openapi_must_openapi_wins_ec11` | PASS |
| `two_openapi_musts_neither_dropped_frustration_reported` | PASS (`conflict_ok=false`) |
| `no_conflict_openapi_only_selected_eq_docs_pack` | PASS |
| `flag_off_cheeger_ising_do_not_run` | PASS |
| `flag_on_two_community_reports_lambda2_h_keeps_openapi_must` | PASS |
| `flag_off_overhead_vs_3804_le_5pct` | PASS (release skip/pack=0.0379) |
| `quarantine_never_served_in_pack` | PASS (unregressed) |
| 3804 pack tests | PASS (unregressed) |
| daemon `comprehend_docs_mixed_conflict_retains_openapi_must` | PASS (`frustration` echoed, `ppr_wired=false`, `mcp_tools_new=0`) |
| daemon `docs_land_quest_travel_refuse_without_invoking_world` | PASS (`docs_forbidden_primitive`) |

## Gate to 3810

Conflict fixtures green; default-off path bit-identical to 3804 on no-conflict corpora. **Epic not closed:** `next_open(48)=SYMBODOC-3811` (3810 stays blocked on 3807+3809+3811).

## Stress-test (as shipped)

- Hash-keyed same-pred projection without Cheeger already solves EC5/EC11 on the mixed-conflict fixture (one pred: `name` required vs optional).
- Ising/BP on a 2-node frustrated edge is the priority MAP; Gibbs cap does not override OpenAPI MUST.
- Conflict is claim-vs-claim; Hess remains claim-vs-evidence. Quarantine never re-enters via pairing.
- Cheeger default OFF because a noisy Fiedler on tiny \(n\) can isolate the query from a valid OpenAPI community. OpenAPI MUST recall is the hard gate.
