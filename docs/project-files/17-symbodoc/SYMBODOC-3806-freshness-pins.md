# SYMBODOC-3806 | Version pins + webhook / sweep freshness

**Type:** Ticket  
**Status:** Implemented  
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
For \(\lambda=2/\mathrm{day}\), \(\Delta t=1\mathrm{h}\) ⇒ \(P\approx 0.080>0.01\);
\(\Delta t=24\mathrm{h}\) ⇒ \(P\approx 0.865\).  
Q10=+10 (chemistry) doubles \(\lambda\) → 1 h \(P\approx 0.154\). Sweeps alone
need a **7.2 min** period for \(P\le 0.01\) at \(\lambda=2\) — impractical as
primary. Full reparse \(\kappa=\lambda/\varepsilon=200/\mathrm{day}\) also
impractical ⇒ **webhook residual \(\le 0.01\)** is the acceptance path. Q10
only sizes the miss-path sweeper.

Closed form shipped: \(k_{\mathrm{MUST}}=1\,\mathrm{d}^{-1}\),
\(\tau=e^{-1}\), \(\mathrm{Trust}_{\mathrm{MUST}}(1\,\mathrm{d})=e^{-k_{\mathrm{MUST}}}=\tau\).
\(k_{\mathrm{EXAMPLE}}=4\,\mathrm{d}^{-1}>k_{\mathrm{MUST}}\). Webhook miss
\(p_m=0.01\): \(P=1-e^{-\lambda t p_m}\approx 8.33\times 10^{-4}\) at 1 h.

## Metrics / acceptance

| Metric | Target | Result |
|--------|-------:|--------|
| Stale MUST after webhook soak | \(\le 0.01\) | closed-form \(8.33\times 10^{-4}\); MC seed=3806 n=20000 |
| Forced edit without webhook detected by sweep within 24h | \(1.0\) | hash mismatch and/or \(\mathrm{Trust}_{\mathrm{MUST}}\le\tau\) |
| Pin echoed on comprehend | \(1.0\) | OpenAPI `info.version` `["1.0.0"]` + `pin_echoed=true` |
| `mcp_tools_new` | \(0\) | no webhook/sweep MCP tool; no new mode enum |
| joules in 3806 reports | \(0\) | `joules_reported=false`; honesty JSON has no Landauer/\(k_B T\) |

## Stress-test (keep)

- Complete OpenAPI + typed client: skip docs pack; still pin `info.version` so a stale spec cannot silently serve.
- Sweep-as-primary at 7.2 min would hit \(P\le 0.01\) without webhooks; do not ship it. Q10 only sizes the miss-path.
- Trust decay without a content_hash check false-stales an unchanged MUST at 24 h (backstop tax). Webhook avoids that tax on the hot path.
- Arrhenius here is exponential decay of a scalar, not activation energy over \(k_B T\).
- Verify-via-focus is still Hess exact-hash, not neural NLI.

## Gate to 3809

Freshness soak test in CI (simulated webhook) — **met**. 3809 may claim stale-MUST\(\le 0.01\) only after this soak; 3809 is still the only ticket allowed to write measured docs \(\rho\).
  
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
For \(\lambda=2/\mathrm{day}\), \(\Delta t=1\mathrm{h}\) ⇒ \(P\approx 0.080>0.01\);
\(\Delta t=24\mathrm{h}\) ⇒ \(P\approx 0.865\).  
Q10=+10 (chemistry) doubles \(\lambda\) → 1 h \(P\approx 0.154\). Sweeps alone
need a **7.2 min** period for \(P\le 0.01\) at \(\lambda=2\) — impractical as
primary. Full reparse \(\kappa=\lambda/\varepsilon=200/\mathrm{day}\) also
impractical ⇒ **webhook residual \(\le 0.01\)** is the acceptance path. Q10
only sizes the miss-path sweeper.

## Metrics / acceptance

| Metric | Target |
|--------|-------:|
| Stale MUST after webhook soak | \(\le 0.01\) |
| Forced edit without webhook detected by sweep within 24h | \(1.0\) |
| Pin echoed on comprehend | \(1.0\) |

## Gate to 3809

Freshness soak test in CI (simulated webhook).
