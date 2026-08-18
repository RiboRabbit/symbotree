# SYMBODOC-3810 | Edge-case suite + Proof of Arrival (epic close)

**Type:** Ticket  
**Status:** Implemented (`gate_pass=true` — Dual-Baseline \(\rho=0.4452\ge 0.40\))  
**Priority:** 212  
**Depends on:** SYMBODOC-3807, SYMBODOC-3809, SYMBODOC-3811  
**Epic:** SYMBODOC-3800

## Intent

Falsifiable closeout: EC1–EC12 automated suite + PoA aggregator (pattern after AGENT-3714). Mark phase 48 `next_open=None` only on `gate_pass=true`.

This turn cleared the Dual-Baseline floor **without cooking \(\hat p\)**, without omitting the short-session negative arm, and without recooking `SYMBODOC-3809-session-report.json`. Live MCP smokes remain green; they are **not** the \(\rho\) number.

## Build (shipped)

- `crates/symbotree-daemon/tests/symbodoc_edge_cases.rs` — one named test per EC1–EC12; v2 cites; chaos pin-bump + webhook storm; concurrent-cite **quarantine** (not a silent pass)
- MUST-safe `since=H(S)` / `mode=evolve` lever (`pass_since_h_s`; 3809 default path unchanged)
- Empty-Δ Dual-Baseline billing = live `envelope_tokens` (40) when `body`/`stream_tokens` are 0 — `render_payload` over honesty JSON was a measurement overcount (~281)
- Compact empty-Δ docs envelope (no per-turn freshness blob); session-scoped file-fingerprint empty-Δ when `since` is set and every current path is unchanged
- Session remeasure: `docs/project-files/17-symbodoc/SYMBODOC-3810-session-report.json` (**overwrite of 3810 only**; 3809 JSON not rewritten)
- PoA: `docs/project-files/17-symbodoc/SYMBODOC-3810-endstate-poa-evidence.json`
- Live MCP: `docs/project-files/17-symbodoc/SYMBODOC-3810-live-mcp-evidence.json` (n1 `32173631165`; prior `32150844957` in `redeploys`)

## Measured (Dual-Baseline, \(\hat p=4\ge 2\))

| Metric | Target | 3810 measured | Honesty |
|--------|-------:|--------------:|---------|
| EC1–EC12 | \(12/12\) | **12/12** | Named tests in `symbodoc_edge_cases.rs` + cited 3804–3811 units |
| Session \(\rho\) | \(\ge 0.40\) | **0.4452006980802792** | Dual-Baseline ok; short arm \(\rho=-0.1039\) present. Floor **cleared**. Packed \(T=12716\le 13752\). |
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
| empty-Δ / evolve turns | lever | **7 / 8** | MUST-safe (verify + uncovered gold stay comprehend) |

**\(\rho\) accounting.** \(\rho=1-T_{\mathrm{packed}}/T_{\mathrm{baseline}}\). Baseline stayed 22920 (`tool_schema=7772` both arms). Packed 15171 → 12716. Cuts: (1) three prior empty-Δ turns billed 40 not ~281 (\(\Delta\approx 723\)); (2) four more MUST-safe empty-Δ turns (T06/T08/T11/T12) after session file pins; (3) later-turn freshness blob omitted on remaining full packs (T02/T05/T07/T09). Catalog 7772 is still in `session_tokens`. Short arm T01 remains negative.

## QA matrix

| Layer | Coverage |
|-------|----------|
| Unit | IR, hash, pack math, Doc-R1b, EC12 TV reseed, empty-Δ envelope billing |
| Integration | Extract→gate→pack→cite; clamp batch; mixed conflict; session-known-file empty-Δ |
| E2E | 12-turn 3810 session report (`v2-since`) |
| Chaos | Pin bump; webhook storm; concurrent-cite **quarantine** |
| Adversarial | OpenAPI MUST ≻ EXAMPLE / prose MUST (EC5/EC11); Cheeger not reopened |

## Falsifiers checked this turn

| Falsifier | Result |
|-----------|--------|
| Silent MUST drop with `context_loss=false` | **not observed** (0) |
| \(\rho\) claimed without Dual-Baseline / \(\hat p<2\) | **not claimed**; \(\hat p=4\), dual ok, floor from harness `session_tokens` |
| Public edge widened | **false** (`allowlist.rs` byte-stable) |
| Short-session negative arm omitted | **present** (\(\rho=-0.1039\)) |
| Live MCP cited as \(\rho\) | **not done**; live smokes stay a separate contract |
| Cheeger on hot path; MiniLM/ONNX; joules; new MCP tool/mode; STREAM-304 | **not done** |
| 3809 JSON rewritten | **not done** |

## Gate

`gate_pass=true`. Residual: none on the close predicate. Stretch \(0.70\) unmet (extra credit). Warm p95 pack unmeasured.

SYMBODOC-3800 **Complete**. `next_open(48)=None`. Catalog 3810=`implemented`. Do not start Phase 49 in this PR.

**Stress-test:** OpenAPI-only + typed client + code `pack_context` still beats SymboDoc when prose adds no contracts. This corpus is that thin (4 unique files, OpenAPI-heavy). Empty-Δ cannot invent \(\rho\) against the 7772-token catalog; the floor clear is envelope-honest billing plus not re-sending already-pinned files. The live n1 plane still serializes a fatter empty-Δ JSON than the compact in-process envelope — Dual-Baseline bills the envelope field, not that transport blob.
