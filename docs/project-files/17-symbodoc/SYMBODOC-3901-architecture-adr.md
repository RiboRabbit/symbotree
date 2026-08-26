# SYMBODOC-3901 | ADR — Cite-span ratio + pack-reply journal contract

**Type:** Ticket (epic SYMBODOC-3900)  
**Status:** Accepted (architecture freeze; **no daemon rewrite**; \(r=17\) pinned)  
**Priority:** 213  
**Depends on:** SYMBODOC-3800 Complete  
**Epic:** SYMBODOC-3900  
**Does not:** implement clamp or ring; recook 3809/3810; add MCP tools; invent \(r\) without measurement.

---

## 1. Decision

**Accept two successor controls** on the existing `pack_context` surface:

- **D — span-ratio cap** on `pack_docs_cite` only. Claim tokens bound evidence tokens.
- **C — session-local ring of 8** successful pack **bodies**, rewindable via `since=turn:N`.

**Alternative rejected:** Putting the cap on comprehend `docs_pack` / `query_neighborhood`. Those paths pack **claims**, not evidence bytes. Clamping claim count is already \(|C_q|\le 80\).

**Alternative rejected:** Reusing `roam(since=H(S))` or docs `since` as the ring cursor. \(H(S)\) is a Merkle digest; colliding the namespaces is a silent miss class.

**Alternative rejected:** New MCP tool or mode enum value. D16 / C1.

---

## 2. Decisions register (D19–D28) — FROZEN once 3901 accepted

| ID | Decision | Rationale lens |
|----|----------|----------------|
| D19 | Clamp site = `pack_docs_cite` after `cite_bytes`, **before** `secret_guard` | Senior Developer — CACHE-203 last; current code masks immediately |
| D20 | \(r=\lceil Q_{0.95}(e/c)\rceil\) on `samples/symbodoc/` (openapi-only, md-only, mixed-conflict). Pin constant + re-derive test | Applied Mathematician — empirical quantile, not a magic number |
| D21 | `docs_span_unrecoverable` iff minimal UTF-8-safe anchor tokens \(a>r c\). **Not** heal-queued | Systems Architect — fail-closed; isolate from heal |
| D22 | `land`/`quest`/`travel` + docs still `docs_forbidden_primitive` in `dispatch_docs` **before** cite/clamp | QA Architect — existing 3808/3811 contract |
| D23 | Ring \(K=8\); store body + `H(S)` + `schema_ref`; **never** `schema_prefix` | Cognitive Neuroscientist — working-memory cap; R4 |
| D24 | Rewind `since=turn:N` or all-digit \(N\le 10^6\), intercepted **before** world roam. Out of window → `ok=false`. Stale if live \(H(S)\neq\) stored | Senior Developer — 3am collision |
| D25 | Honesty fields are **reply JSON**. Tool-schema \(\Delta\le 80\) unchanged | Systems Architect — I8 billed clamp is schema |
| D26 | Do not recook 3809/3810; Phase 48 stays `next_open=None` | Master Roadmapper |
| D27 | Journal **both** docs and code successful `ok=true` packs; session-scoped; dies with session | Systems Architect — one ring, one intercept |
| D28 | Distinct from `evolve`, `roam(since=H(S))`, `empty_delta_pack`, `docs_hs_registry` / `remember_docs_h_s` | Out-of-the-Box — do not overload existing since |

**Change control:** altering any D19–D28 item requires a new ticket. \(r\) is the only numeric hole: it is **UNMEASURED** until the 3901 script commits `SYMBODOC-3901-span-ratio.json`.

---

## 3. Measurement method for \(r\) (DoD of this ticket)

Script (to land in this ticket, run-only — no daemon behavior change):

`docs/project-files/17-symbodoc/scripts/measure_span_ratio.py` (or a Rust `#[test]` that writes the JSON).

For each extracted claim in `samples/symbodoc/{openapi-only,md-only,mixed-conflict}`:

- \(c=\) `ApproxCl100kTokenizer.count(claim.pred)`
- \(e=\) `ApproxCl100kTokenizer.count(cite_bytes)` (unmasked)
- skip \(c=0\)

Emit `{n, p50, p95, p100, r_ceil_p95, rows[]}`. Pin `CLAMP_RATIO_R` to `r_ceil_p95`. A test re-runs the quantile and asserts `CLAMP_RATIO_R >= ceil(p95)` (pin may be rounded **up** only).

**Held-out rule:** reserve at least one fixture file (or 20% of claims, documented) that does **not** enter the p95 fit. 3902 kill: unclamped recall on that holdout \(\ge 0.95\).

**Target:** script exits 0; JSON committed; \(r\) written into 3902 as a named constant. Wall-clock of the script is not a gate (no inventing timers).

---

## 4. Change sites (located; not edited this ticket)

| Symbol | Path | Role |
|--------|------|------|
| `pack_docs_cite` | `crates/symbotree-daemon/src/symbodoc.rs` | D clamp (3902). Located: `node_id=6139`, \(H_{node}\)=`b81a4651d1727d9a4c74e7b51d9d2f656c79ed9a8464a9114cd205ab49a44807` |
| `cite_bytes` / `Claim.pred` | `crates/symbotree-decoder/src/symbodoc/claim.rs` | \(c\) and evidence bytes. `cite_bytes` \(H_{node}\)=`5a8bdaeb78fc5b09f777a8ab73bf18a520ad0930653db69d0194c38e52c22629` |
| `secret_guard` | `crates/symbotree-daemon/src/platform.rs` | Must stay last on cite |
| `pack_context` / `dispatch_tool_inner` | `crates/symbotree-daemon/src/platform.rs` | C intercept (3903) |
| `tool_refuse` / `ClientRefuseCode` | `crates/symbotree-daemon/src/structured_refuse.rs` | `docs_span_unrecoverable`, `turn_journal_miss` |
| `mcp.rs` | `crates/symbotree-daemon/src/mcp.rs` | Assert 17 tools; no schema widen |

---

## 5. Honesty field contracts (reply JSON; not tool schema)

**Cite success**

| Field | Type | Meaning |
|-------|------|---------|
| `span_clamped` | bool | truncation applied |
| `claim_bound` | int | \(B=r c\) |
| `code_tokens_returned` | int | tokens after clamp (pre-mask count of returned bytes) |
| `code_tokens_available` | int | tokens of full cite |
| `clamp_ratio_r` | int | pinned \(r\) |

**Cite refuse** (`ok=false`)

| Field | Value |
|-------|-------|
| `refuse_code` | `docs_span_unrecoverable` |
| `recovery_hint` | narrow the cite (`node_id` / smaller evidence) or raise \(c\) by citing a more specific claim — **do not** retry the same hash |
| heal | **not** enqueued |

**Rewind**

| Field | Meaning |
|-------|---------|
| `turn_seq` | requested \(N\) |
| `stale` | live \(H(S)\neq\) `stored_H_S` |
| `stored_H_S` / `live_H_S` | hex |
| `schema_ref` | stored ref (never prefix) |
| miss | `ok=false`, `refuse_code=turn_journal_miss` |

---

## 6. Complexity (this ticket)

- Measurement: \(O(\sum_i |source_i|)\) tokenize + extract. One-shot offline.
- No runtime change. Gate: JSON present; \(r\) finite and \(\ge 1\).

---

## 7. Metrics / acceptance

| Metric | Target | Status |
|--------|-------:|--------|
| D19–D28 written | 10/10 | this file |
| \(r\) measured + pinned | JSON + constant | **r=17** (`SYMBODOC-3901-span-ratio.json`; constant lands in 3902) |
| Daemon / MCP / allowlist / STREAM prefix | empty diff | required |
| 3809 / 3810 JSON | byte-stable | required |
| `next_open(49)` | SYMBODOC-3902 after accept | catalog |

## Falsifiers

Invented \(r\); daemon rewrite in this ticket; new tool/mode; 3809 recook; treating comprehend docs as the clamp site.

## Catalog

`agents/tickets.yaml` phase 49: 3901=`pending` until the measurement JSON lands; then `accepted`.
