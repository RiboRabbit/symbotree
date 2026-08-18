# SYMBODOC-3810 | Edge-case suite + Proof of Arrival (epic close)

**Type:** Ticket  
**Status:** Open  
**Priority:** 211  
**Depends on:** SYMBODOC-3807, SYMBODOC-3809  
**Epic:** SYMBODOC-3800

## Intent

Falsifiable closeout: EC1–EC12 automated suite + PoA aggregator (pattern after AGENT-3714 / COGARCH arrival). Mark phase 48 `next_open=None` only on gate_pass.

## Build

- `tests/symbodoc_edge_cases.rs` (or daemon test binary) covering EC1–EC12
- Chaos: mid-session pin bump; concurrent cite during reindex
- PoA JSON: `SYMBODOC-3810-endstate-poa-evidence.json`
- Catalog phase 48 close notes

## QA matrix

| Layer | Coverage |
|-------|----------|
| Unit | IR, hash, pack math, Doc-R1b |
| Integration | Extract→gate→pack→cite |
| E2E | 12-turn session report |
| Chaos | Webhook storm; clamp batch |
| Adversarial | Conflicting OpenAPI vs blog |

## Metrics / acceptance (all required)

| Metric | Target |
|--------|-------:|
| EC1–EC12 pass | \(12/12\) |
| Session \(\rho\) (\(\hat p\ge 2\)) | \(\ge 0.40\) (stretch \(\ge 0.70\) v1) |
| Card p95 / docs prefix | \(\le 16\) / \(\le 400\) |
| Tool-schema \(\Delta\) | \(\le 80\) |
| MUST recall | \(\ge 0.95\) on \(C_q\) |
| Unsupported | \(\le 0.05\) |
| Cite exact | \(1.0\) |
| Stale MUST | \(\le 0.01\) |
| Topic-shift reseed (TV\(>0.15\)) | pass |
| Edge allowlist stable | true |
| `mcp_tools_new` | \(0\) |

## Falsifiers (epic not achieved)

- Any silent MUST drop with `context_loss=false`
- \(\rho\) claimed without Dual-Baseline
- Public edge widened in this epic’s diff
- Short-session negative arm omitted

## Gate

`gate_pass=true` ⇒ SYMBODOC-3800 Complete; `next_open(48)=None`.
