# SYMBODOC-3806 | Version pins + webhook / sweep freshness

**Type:** Ticket  
**Status:** Open  
**Priority:** 207  
**Depends on:** SYMBODOC-3803  
**Epic:** SYMBODOC-3800

## Intent

Arrhenius-style Trust decay with **webhook-first** refresh. Polling alone cannot hit stale MUST \(\le 0.01\) under realistic edit rates.

## Build

- `version_pin`: semver / git sha / ETag / OpenAPI `info.version`
- Trust: \(\mathrm{Trust}(t)=\mathrm{Trust}_0 e^{-kt}\) with modality-dependent \(k\) (EXAMPLE decays faster than MUST)
- Webhook / FS watch → invalidate pin → re-extract affected paths
- Daily sweep of `Trust<\tau` as backstop (not primary)

## Math claim

Poisson edits rate \(\lambda\): \(P(\mathrm{stale})=1-e^{-\lambda\Delta t}\).  
For \(\lambda=2/\mathrm{day}\), \(\Delta t=1\mathrm{h}\) ⇒ \(P\approx 0.08>0.01\).  
Full reparse \(\kappa=\lambda/\varepsilon=200/\mathrm{day}\) impractical ⇒ webhook residual \(\le 0.01\) is the acceptance path.

## Metrics / acceptance

| Metric | Target |
|--------|-------:|
| Stale MUST after webhook soak | \(\le 0.01\) |
| Forced edit without webhook detected by sweep within 24h | \(1.0\) |
| Pin echoed on comprehend | \(1.0\) |

## Gate to 3809

Freshness soak test in CI (simulated webhook).
