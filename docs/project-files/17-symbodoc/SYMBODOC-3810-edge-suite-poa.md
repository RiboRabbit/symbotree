# SYMBODOC-3810 | Edge-case suite + Proof of Arrival (epic close)

**Type:** Ticket  
**Status:** Open (`gate_pass=false` — Dual-Baseline \(\rho\) floor miss)  
**Priority:** 212  
**Depends on:** SYMBODOC-3807, SYMBODOC-3809, SYMBODOC-3811  
**Epic:** SYMBODOC-3800

## Intent

Falsifiable closeout: EC1–EC12 automated suite + PoA aggregator (pattern after AGENT-3714). Mark phase 48 `next_open=None` only on `gate_pass=true`.

This turn shipped the suite, the 3810 session remeasure, the PoA JSON, and live MCP smokes after tinf n1 `32173631165` (prior n1 `32150844957` kept in `redeploys`). **It does not close Phase 48.** Live docs-path green does not cook Dual-Baseline \(\rho\).

## Build (shipped)

- `crates/symbotree-daemon/tests/symbodoc_edge_cases.rs` — one named test per EC1–EC12; v2 cites; chaos pin-bump + webhook storm; concurrent-cite **quarantine** (not a silent pass)
- `crates/symbotree-decoder/src/symbodoc/pack.rs::ec12_topic_shift_tv_gt_015_reseeds`
- MUST-safe `since=H(S)` / `mode=evolve` lever on the 3809 harness (`pass_since_h_s`; 3809 default path unchanged)
- Session remeasure: `docs/project-files/17-symbodoc/SYMBODOC-3810-session-report.json` (**new file**; 3809 JSON not rewritten)
- PoA: `docs/project-files/17-symbodoc/SYMBODOC-3810-endstate-poa-evidence.json`
- Live MCP: `docs/project-files/17-symbodoc/SYMBODOC-3810-live-mcp-evidence.json` (post n1 32173631165; prior 32150844957 in `redeploys`; does not change `gate_pass`)

## Measured (Dual-Baseline, \(\hat p=4\ge 2\))

| Metric | Target | 3810 measured | Honesty |
|--------|-------:|--------------:|---------|
| EC1–EC12 | \(12/12\) | **12/12** | Named tests in `symbodoc_edge_cases.rs` + cited 3804–3811 units |
| Session \(\rho\) | \(\ge 0.40\) | **0.33808900523560215** | Dual-Baseline ok; short arm \(\rho=-0.1039\) present. **Floor miss.** |
| 3809 historical \(\rho\) | immutable | 0.3836387434554974 | Not recooked; `meets_session_target=false` |
| Card p95 / docs prefix \(S\) | \(\le 16\) / \(\le 400\) | 12 / 349 | approx_cl100k |
| Tool-schema \(\Delta\) | \(\le 80\) | 0 | vs `origin/main` |
| MUST recall on \(C_q\) | \(\ge 0.95\) | 1.0 | gold claims; empty-Δ credited to session union |
| Unsupported | \(\le 0.05\) | 0.0 | Hess fail-closed; neural NLI not shipped |
| Cite exact | \(1.0\) | 1.0 | `content_hash` |
| Stale MUST | \(\le 0.01\) | \(8.33\times 10^{-4}\) | 3806 closed-form; not re-soaked |
| Topic-shift reseed | TV\(>0.15\) | pass | EC12 `prior_selected` path |
| Edge allowlist stable | true | true | empty diff vs `origin/main` |
| `mcp_tools_new` | \(0\) | 0 | 17 tools, 9-value mode |
| Silent MUST (`context_loss=false`) | 0 | 0 | |
| Cheeger/Ising | default OFF | `cheeger_eval=skipped` | not reopened |
| Warm p95 pack | \(\le 200\,\mathrm{ms}\) | **unmeasured** | do not invent timers |
| Stretch \(\rho\ge 0.70\) | extra credit | false | not a silent requirement |
| empty-Δ / evolve turns | lever | 3 / 8 | MUST-safe (verify + uncovered gold stay comprehend) |

**\(\rho\) accounting (why the lever did not clear 0.40).** Session \(\rho=1-T_{\mathrm{packed}}/T_{\mathrm{baseline}}\). Baseline session tokens stayed 22920 (`tool_schema=7772` both arms). Packed rose 14127 → 15171 vs 3809, so \(\rho\) fell 0.3836 → 0.3381. Drivers: (1) T01 packed reply 566 → 737 (3811 honesty fields + docs prefix \(S=287\to 349\)); (2) empty-Δ JSON envelope ~281 tokens, which is **not** smaller than a small comprehend body (~260 on 3809 T02); (3) catalog 7772 is still sent every turn — empty-Δ cannot invent a codec win against that mass. Need packed \(\le 0.6\times 22920=13752\) (cut \(\approx 1419\) from this packed arm, or \(\approx 375\) vs 3809) to hit the floor.

## QA matrix

| Layer | Coverage |
|-------|----------|
| Unit | IR, hash, pack math, Doc-R1b, EC12 TV reseed |
| Integration | Extract→gate→pack→cite; clamp batch; mixed conflict |
| E2E | 12-turn 3810 session report (`v2-since`) |
| Chaos | Pin bump; webhook storm; concurrent-cite **quarantine** |
| Adversarial | OpenAPI MUST ≻ EXAMPLE / prose MUST (EC5/EC11); Cheeger not reopened |

## Falsifiers checked this turn

| Falsifier | Result |
|-----------|--------|
| Silent MUST drop with `context_loss=false` | **not observed** (0) |
| \(\rho\) claimed without Dual-Baseline / \(\hat p<2\) | **not claimed**; \(\hat p=4\), dual ok, floor miss reported |
| Public edge widened | **false** (`allowlist.rs` byte-stable) |
| Short-session negative arm omitted | **present** (\(\rho=-0.1039\)) |
| `next_open(48)=None` while \(\rho\) red | **not done**; 3810 stays open |
| Cheeger on hot path; MiniLM/ONNX; joules; new MCP tool/mode; STREAM-304 | **not done** |
| 3809 JSON rewritten | **not done** |

## Gate

`gate_pass=false`. Residual: `rho=0.33808900523560215 dual=true hat_p=4 floor=0.4`.

SYMBODOC-3800 remains Open. `next_open(48)=SYMBODOC-3810`. Catalog status stays `open`. Do not start Phase 49 in this PR.

**Stress-test:** OpenAPI-only + typed client + code `pack_context` still beats SymboDoc when prose adds no contracts. This corpus is that thin (4 unique files, OpenAPI-heavy). Empty-Δ cannot create \(\rho\) while later turns re-send the 7772-token tool catalog.
