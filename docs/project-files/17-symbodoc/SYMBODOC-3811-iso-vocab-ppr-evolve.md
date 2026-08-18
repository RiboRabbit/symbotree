# SYMBODOC-3811 | Adaptive iso-vocab + MUST-anchor + PPR roam + evolve Δ

**Type:** Ticket  
**Status:** `live_proven_post_redeploy`  
**Priority:** 211  
**Depends on:** SYMBODOC-3804, SYMBODOC-3808  
**Epic:** SYMBODOC-3800  
**Does not:** implement 3810 EC/PoA; reopen 3807 Cheeger/Ising; recook 3809 \(\rho\); mutate STREAM-304 / `CACHE_LINE_*`.

## Intent

Compose in-tree STREAM/WORLD mechanisms onto the existing 3808 `pack_context` docs path. No new MCP tool. No new mode. N1, N3–N7 only (N8 `encode_dense` is transport-only and is not claimed as a token/\(\rho\) win).

## Frozen product facts honoured

- D1/D16: one read surface `pack_context`; 9-value mode enum; `mcp_tools_new=0`.
- D2/R7: `allowlist.rs` empty diff vs `origin/main`.
- D7/P11: Hess remains OpenAPI + hash equality; no MiniLM/ONNX.
- D12: no docs surgery / no decoder write on cite.
- D14: docs prefix `symbodoc-claim-schema-v1`, \(S\le 400\); iso-vocab maps onto IntentOps.
- P15: `land`/`quest`/`travel` + `focus=docs:` → `docs_forbidden_primitive`. Land floor 3600 ≫ \(B_{\mathrm{docs}}=240\).
- P17: no joules. \(k\) is 1/time.
- D9/D10: Cheeger/Ising stay default OFF; `frustration` / `cheeger_on` / `ising_on` / `cheeger_eval` honesty preserved.
- D11: Dual-Baseline: claim \(\rho\ge 0.40\) only if \(\hat p\ge 2\). 3809 remains the v1 baseline (\(\rho=0.3836387434554974\), `meets_session_target=false`). This ticket is the \(\rho\) lever, not a recook.

## What shipped

### N1 — Adaptive iso-vocab prefix (\(O(1)\) session flag)

If `session_id` already emitted STREAM-304 (`pack_session_registry`), docs replies set `iso_vocab=true`, `schema_ref=symbotree-stream-schema-v1`, `schema_emitted=false`, `docs_prefix_s=0`. Markers map onto frozen IntentOps (`anchor`/`func`/`param`/`decl`/`if`). Docs-first still emits `symbodoc-claim-schema-v1` with \(S\le 400\). Blind iso-vocab \(S=1941\) is **not** shipped.

\[
C_{\mathrm{prefix}}(S,T)=S+(T-1)S(1-0.9)
\]

Docs-only \(S\le 400\) stays in the 588-class over 12 turns. Mixed extra docs \(S=0\).

### N3 — MUST ≡ STREAM-303 on the shared rank path

Claims pass `pagerank` + `percentile_cutoff` (STREAM-302/303 primitives). MUST tagged as anchors with `SEMANTIC_ANCHOR_SCORE`. Honesty: `must_anchor_path=pagerank_percentile`. Osmotic fill is unchanged (MUST-Split still required at \(\pi=Mt/B>1\)).

Metric: MUST recall **1.0** at thr=80 and thr=99 (`must_survives_99_percent_truncation_on_pagerank_path`).

### N4 — Docs roam \(C_q\) = Approx-PPR

Damping \(d=0.85\), restart \(\alpha=0.15\), \(k\le 43\) iterations. Complexity \(O(k(|V|+|E|))\). MUST reserved slots in \(C_q\) (anchor analogue) then PPR fill. Roam replies: `ppr_wired=true`, `neighborhood_kind=approx_ppr`. Comprehend stays `token_overlap_p9` / `ppr_wired=false`. Cheeger stays 3807 opt-in default OFF.

Metric: \(\lvert C_q\rvert\le 80\); MUST-in-\(C_q\) \(\ge 0.95\) on the constructed fixture vs lexical top-k.

### N5 — Evolve \(H(S)\) empty-Δ

`docs_working_set_digest` = CACHE-202 `content_hash` over sorted `id:h_claim`. `mode=evolve` on a docs task is the WORLD-3305 patch primitive (not `docs_evolve`). `since=H(S)` is also honoured on comprehend/roam. Unchanged pin ⇒ `empty_delta=true`, body empty (\(\le\) envelope 40).

Shipped path: **(a)** allow `evolve` + **(b)** `since=` on comprehend/roam.

### N6 — EX05 force-keep

Retained MUST emits attached `param` (required/security) and `if` (error:4xx/5xx). Extra tokens p95 \(\le 120\) (`ex05_required_params_survive_with_retained_must`).

### N7 — Threshold floor

\(\lvert C_q\rvert\le 32\) never percentile-drops MUST. Honesty: `threshold_floor_applied=true` (distinct from code `MIN_THRESHOLD_PRE_SYMBOLS=5`).

## Complexity (also in `pack.rs` comments)

- Adaptive prefix: \(O(1)\) session flag.
- Approx-PPR: \(O(k(|V|+|E|))\), \(k\le 43\). Not Cheeger.
- Evolve \(\Delta\): hash equality; empty \(\Delta\) is \(O(|C|)\) compare.
- Threshold floor: \(O(1)\) vs \(|C_q|\).
- Given up: blind iso-vocab (docs-only prefix disaster); UG-hard community cut.

## Metrics / acceptance (measured)

| Metric | Target | Result |
|--------|-------:|--------|
| Adaptive prefix, docs-first \(S\) | \(\le 400\) | PASS (`docs_schema_prefix_tokens_le_400`) |
| Mixed code→docs extra docs \(S\) | **0** | PASS (`docs_prefix_s=0`, `iso_vocab=true`) |
| Blind iso-vocab \(S=1941\) | not shipped | PASS (no STREAM-304 as docs dialect) |
| MUST recall thr=80 and 99 | 1.0 | PASS (`pagerank_percentile`) |
| \(\lvert C_q\rvert\) | \(\le 80\) | PASS |
| MUST-in-\(C_q\) vs lexical | \(\ge 0.95\) | PASS on constructed fixture; `ppr_wired=true` on roam |
| Empty-Δ later body | \(\le\) envelope; /seed \(\le 0.20\) | PASS |
| Tiny stream \(\lvert C_q\rvert=16\) | no percentile MUST drop | PASS (`threshold_floor_applied`) |
| EX05 extra tokens | p95 \(\le 120\) | PASS |
| Session \(\rho\) | attempt \(\ge 0.40\); Dual-Baseline | **not recooked**. 3809 remains \(\rho=0.3836387434554974\), `meets_session_target=false`. Empty-Δ is the lever; 3809 harness does not pass `since=H(S)`. |
| `mcp_tools_new` | 0 | PASS (17 tools, 9-value mode) |
| `allowlist.rs` | empty vs `origin/main` | PASS |
| STREAM prefix | unchanged | PASS (no `CACHE_LINE_*` edits) |
| Neural NLI | not shipped | PASS |
| 3807 mixed-conflict | OpenAPI MUST packed; Cheeger off | PASS |

## 3809 citation (historical v1 baseline)

\(\rho=0.3836387434554974\), Dual-Baseline ok, floor miss. Binding mass was MCP catalog (tool schema 7772) + no working-set \(\Delta\) on the 3808 wire. 3811 evolve-delta / adaptive prefix / PPR neighborhood is the lever. Do not rewrite `SYMBODOC-3809-session-report.json`.

## Falsifiers (this ticket would have failed)

STREAM prefix edited; new MCP tool/mode; blind iso-vocab on docs-only; `ppr_wired=true` when PPR did not run; MUST-in-\(C_q\) lift claimed without measurement; 3809 JSON recooked; \(\rho\ge 0.40\) with \(\hat p<2\); Cheeger on hot path; joules; `next_open(48)=None`; 3810 implemented here.

## Catalog

`agents/tickets.yaml`: 3811=`live_proven_post_redeploy`; **`next_open(48)=SYMBODOC-3810`**. Epic not closed. 3810 still needs EC1–EC12 + PoA.

Committed live matrix: [`SYMBODOC-3811-live-mcp-evidence.json`](./SYMBODOC-3811-live-mcp-evidence.json).

## Live post-redeploy (2026-08-18T12:24:36Z)

PR #297 merged to `main` (`0d73951`). Private-plane MCP redeployed via tinf `n1` [run 32133603034](https://github.com/RiboRabbit/tinf/actions/runs/32133603034) (dispatched 11:48 UTC, after merge). Live `pack_context` against `symbotree-private-plane` (`fs_identity=session`, `bytes_source=plane_checkout`). Public Cloud Run `autonomy-edge` untouched.

| Case | Surface | Observed |
|------|---------|----------|
| Docs-first prefix | live MCP comprehend `docs:openapi-only` | `schema_ref=symbodoc-claim-schema-v1`, `schema_emitted=true`, `docs_prefix_s=349` (≤400), `iso_vocab=false` |
| Second call, same session | live MCP comprehend | `schema_emitted=false`, `docs_prefix_s=0` |
| Docs roam | live MCP roam | `ppr_wired=true`, `neighborhood_kind=approx_ppr` |
| MUST-anchor / floor / EX05 | same docs-first reply | `must_anchor_path=pagerank_percentile`, `threshold_floor_applied=true`, `extra_ex05_tokens=24` (≤120) |
| Code then docs iso-vocab | live MCP comprehend | `iso_vocab=true`, `schema_ref=symbotree-stream-schema-v1`, extra docs \(S=0\); markers `anchor`/`param` |
| Evolve `since=H(S)` | live MCP evolve | `empty_delta=true`, body empty, `stream_tokens=0`, `envelope_tokens=40` |
| `land` + `docs:` | live MCP land | `ok=false`, `refuse_code=docs_forbidden_primitive` |
| `quest` + `docs:` | live MCP quest | `ok=false`, `refuse_code=docs_forbidden_primitive` |
| Catalog | live tools/list | 17 tools, 9-value mode enum, `mcp_tools_new=0` |
| Cheeger / Ising | live docs envelope | `cheeger_on=false`, `ising_on=false`, `cheeger_eval=skipped` |

**Not claimed:** 3809 \(\rho\) recook; \(\rho\ge 0.40\); 3810 EC/PoA; public-edge widen.
