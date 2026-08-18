# SYMBODOC-3804 | Osmotic pack + μ-trim + Doc-R1b + MUST-Split

**Type:** Ticket  
**Status:** Implemented  
**Priority:** 205  
**Depends on:** SYMBODOC-3803  
**Epic:** SYMBODOC-3800
**Gate to 3805:** met (library tests green; EC1/EC2/EC3/EC9 covered; no MCP).

## Intent

Implement the default packer: modality order, budget trim, one-shot guard, and MUST overflow cascade.

## Build

- `docs_pack(corpus, q, B)` → ranked **compact** markers; default task \(B=240\)
- Query neighborhood \(\lvert C_q\rvert\le 80\) (D17)
- Working-set delta pack: turn 1 full seed; later \(\delta\le 0.20\); TV\(>0.15\) reseed
- Osmotic fill MUST→SHOULD→EXAMPLE
- μ-trim / projection onto \(\sum t\le B\) (\(\lvert N-B\rvert/B\le 0.02\))
- Doc-R1b advisor: `prefer_raw` iff \(N\le S+\mathrm{body}\) with **measured docs \(S\le 400\)**
- MUST-Split: if \(M t>B\), emit id-cards (\(t_{id}=8\)) + `cascade=must_split`

## Complexity

- Sort + fill: \(O(|C|\log|C|)\)  
- Exact for modality-monotone scores (knapsack gap \(0\))

## Math claims

1. van't Hoff concentration \(\pi=M t/B\). Split iff \(\pi>1\). After split
   \(t_{\mathrm{id}}=8\), \(\mathrm{Recall}_{id}=1\) iff \(B\ge 8M\)
   (\(M_{\max}=30\) at \(B=240\)). Without split,
   \(\mathrm{Recall}_{\mathrm{MUST}}=\min(1,\lfloor B/t\rfloor/M)\).
2. Doc-R1b: pack expected tokens \(S+\mathrm{body}\); prefer raw when \(N\le S+\mathrm{body}\).
3. Kraft: \(n\cdot 2^{-t}\le 1\). \(t=12\) and MUST-Split \(t=8\) are OK;
   \(t=4\) saturates at \(n=16\). Do not shrink below 8.
4. MUST items enter `knapsack_evict_b` with `cost=0` (density \(+\infty\)).

## Metrics / acceptance

| Case | Metric | Target |
|------|--------|-------:|
| \(B=240\), \(t=12\), query \(M=8\) | MUST recall | \(1.0\) |
| \(B=1200\), \(t=28\) (v0 compat) | MUST recall | \(1.0\) |
| \(B=400\), MUST-Split on | id recall | \(1.0\) |
| \(N=1850\), v1 \(S=280\) body \(\sim 232\) | `prefer_raw` | **false** (pack wins) |
| \(N=1850\), v0 \(S=1941\) body 1274 | `prefer_raw` | true |
| Delta turn 2 | \(\lvert\Delta\rvert/\mathrm{body}\) | \(\le 0.20\) |
| Budget error | \(\lvert N-B\rvert/B\) | \(\le 0.02\) |

## Gate to 3805 / 3808

Pack library tests cover EC1, EC2, EC3, EC9; CLI smoke optional.

## Implementation (3804)

Library: `crates/symbotree-decoder/src/symbodoc/pack.rs`. No MCP, no STREAM prefix,
no land/quest/travel. Reuses `vant_hoff_pi` / `needs_must_split` /
`fits_after_must_split` / `claim_to_budget_item` / `knapsack_evict_b` / `kraft`.

P9 attention: STREAM-303 bonuses (+10 anchor / +20 modified) applied locally.
Full `symbolic_attention` is stubbed (needs `PagedKvCache` + `RankedSymbol`).
Modality-monotone scores ⇒ greedy fill exact (knapsack gap 0). Greedy
`Evict_B` remains ½-approx when mixing cost>0 items; MUST `cost=0` is the
retention invariant, not optimality.

Delta tests use a **synthetic prior-set**, not a measured 3809 session δ.

| Test | Result |
|------|--------|
| `b240_t12_query_m8_must_recall_1` | PASS (recall 1.0) |
| `b1200_t28_v0_compat_must_recall_1` | PASS |
| `b400_must_split_id_recall_1` | PASS |
| `m22_t12_b240_cascade_must_split_ids_fit` | PASS (π=1.1, cascade, ids fit) |
| `m31_tid8_b240_id_recall_fails` | PASS (30/31, π(t=8)>1) |
| `doc_r1b_v1_pack_wins_n1850_s280_body232` | PASS prefer_raw=false |
| `doc_r1b_v0_prefer_raw_n1850_s1941_body1274` | PASS prefer_raw=true |
| `delta_turn2_synthetic_prior_le_020` | PASS (synthetic) |
| `budget_error_le_002_when_corpus_fills` | PASS |
| `mixed_should_example_must_retained_after_knapsack` | PASS |
| `kraft_t8_n16_pass` / budget `kraft_t8_n16_ok_t4_n17_fail` | PASS |
| `ec9_empty_prefers_raw` / `ec2_tiny_n_prefers_raw` | PASS |

No measured docs session ρ (3809). van't Hoff is dimensionless \(Mt/B\), not pascals.
