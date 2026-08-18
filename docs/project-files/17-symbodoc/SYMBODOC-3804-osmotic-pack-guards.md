# SYMBODOC-3804 | Osmotic pack + μ-trim + Doc-R1b + MUST-Split

**Type:** Ticket  
**Status:** Open  
**Priority:** 205  
**Depends on:** SYMBODOC-3803  
**Epic:** SYMBODOC-3800

## Intent

Implement the default packer: modality order, budget trim, one-shot guard, and MUST overflow cascade.

## Build

- `docs_pack(corpus, q, B)` → ranked claim cards
- Osmotic fill MUST→SHOULD→EXAMPLE
- μ-trim / projection onto \(\sum t\le B\) (\(\lvert N-B\rvert/B\le 0.02\))
- Doc-R1b advisor: return `prefer_raw=true` when \(N\le S+\mathrm{body}\)
- MUST-Split: if \(M t>B\), emit id-cards (\(t_{id}=8\)) + `cascade=must_split`

## Complexity

- Sort + fill: \(O(|C|\log|C|)\)  
- Exact for modality-monotone scores (knapsack gap \(0\))

## Math claims

1. \(\mathrm{Recall}_{\mathrm{MUST}}=\min(1,\lfloor B/t\rfloor/M)\) without split; with split, \(\mathrm{Recall}_{id}=1\) if \(B\ge 8M\).  
2. Doc-R1b: pack expected tokens \(S+\mathrm{body}\); prefer raw when \(N\le S+\mathrm{body}\).

## Metrics / acceptance

| Case | Metric | Target |
|------|--------|-------:|
| \(B=1200\), \(t=28\), \(M=18\) | MUST recall | \(1.0\) |
| \(B=400\), MUST-Split on | id recall | \(1.0\) |
| \(N=1850\) one-shot | `prefer_raw` | true |
| \(N=7400\) | `prefer_raw` | false |
| Budget error | \(\lvert N-B\rvert/B\) | \(\le 0.02\) |

## Gate to 3805 / 3808

Pack library tests cover EC1, EC2, EC3, EC9; CLI smoke optional.
