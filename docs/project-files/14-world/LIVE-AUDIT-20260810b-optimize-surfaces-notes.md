# LIVE-AUDIT-20260810b — Optimize surfaces re-rank + HEAL-refuse-clamp-passthrough

**Status:** `live_proven_post_redeploy` (HEAL-refuse-clamp-passthrough; PR #260 → tip `6d1f928`)  
**Workspace / plane tip:** `6d1f928…` (PR #260 merged; tip_lag none)  
**Evidence:** `docs/project-files/14-world/LIVE-AUDIT-20260810b-optimize-surfaces-evidence.json`  
**Non-goals held:** `mcp_tools_new=0`; no multi-host / COGARCH-3523 unlock / L5 / `promote_ready`; no edge widen; maturity pin bit-identity held.

## Assumptions

1. Primary ship = fresh live audit on tip lineage including HEAL-sast live_proven (`25150dd` / docs `a808ade`), then ship ranked #1 iff ≤surgical.
2. HEAL-sast / OPT-clamp / OPT-ringbuf / OPT-pagerank are closed hold-table non-regress only (do not re-litigate).
3. Unlock-gated / epic cards stay ranked, not shipped.
4. Plane tip lag vs workspace is docs-only (PR #259); LIVE-0014 field on plane reports `lag_kind=none` vs plane `origin/main`.
5. OPT PackAvoid reconfirm must use **comprehend** (or other oversized success), not `land` with tiny \(B\) — land under floor is LIVE-0004, not OPT.

## Council design (condensed)

### Systems Architect — honesty gaps vs capacity epics

After HEAL-sast closeout, the only ≤surgical honesty gap found live is: platform clamp PackAvoid-rewrites structured `ok=false`+`refuse_code` envelopes when \(|R|>B\). Capacity/epic work (τ retune, rust template, multi-host) is not a honesty bug.

### Algorithmic Master — clamp vs refuse precedence

Let \(R\) be a reply with \(ok=false \land refuse\_code\neq\emptyset\), \(C_B\) the PackAvoid clamp at budget \(B\).

\[
\forall B\ge 1:\quad C_B(R)=R.
\]

Check is \(O(1)\) field read before tokenization of success payloads. Oversized success replies still take the OPT path (\(O(|R|)\) tokenize + \(O(B)\) preview).

Live counterexample pre-ship: `land` \(B=20\) produced LIVE-0004 refuse (\(\approx 247\) tokens) then \(C_{20}\) rewrote it to OPT clamp with recovery_hint→edit (wrong next action; correct is raise budget to 3600).

### Applied Mathematician — OPT-pagerank-dense falsifiers

Target \(\bar{r}\ge 0.75\), \(\mathrm{context\_loss}=0\). Live STREAM-304 batch \(n=4\):

| path | \(r\) | context_loss |
|------|------:|:------------:|
| stream/lib.rs | 0.980 | false |
| sast/lib.rs | 0.987 | false |
| allowlist.rs | 0.981 | false |
| cache/lib.rs | 0.966 | false |

\[
\bar{r}=0.9708\ge 0.75.
\]

**Verdict:** OPT-pagerank-dense **green — document, do not ship.**

### QA Architect / Engineer / Specialist — live matrix

Land → roam file → travel/probe → LIVE-0004×3 → LIVE-0005 blank → LIVE-0011 refuses → LIVE-0013 empty sources → drain observe → PackAvoid comprehend B=20 → land B=20 (pre: OPT mask; post-ship target: floor) → cold/warm SAST → PageRank batch → path-only density → closed-loop analyze → evolve tip_lag → promote status.

### Master Roadmapper

| Phase | Build | Gate |
|-------|-------|------|
| 0 | Tip sync + hold table + HEAL-sast live reconfirm | tip known; holds green |
| 1 | Live matrix + ranked backlog | ≥8 candidates |
| 2 | Ship #1 HEAL-refuse-clamp-passthrough iff ≤surgical | unit B=20 land floor + success clamp non-regress |
| N | Falsifiable closeout | see evidence JSON |

## Hold table (non-regress)

| Surface | Result |
|---------|--------|
| HEAL-sast-first-parse-delta | cold `cold_cache=true` `content_change=false`; warm identical `changed=false` |
| OPT-platform-pack-clamp | comprehend `budget_tokens=20` → `clamped=true` + `recovery_hint` (not land) |
| OPT-ringbuf-drain-observe | empty drain ok; p95 fields present; `mcp_tools_new=0` |
| LIVE-0004 | land_budget_floor @ B=2000/500; roam_focus_not_file; world_id_blank |
| LIVE-0005 | query_name_blank |
| LIVE-0010 | language_unsupported_codegen |
| LIVE-0011 | roam_focus_absent / probe_binary_not_found / usdt_language_unsupported / surgery_target_not_found |
| LIVE-0012 | platform.rs named_decl_density=1.0; selector_absent |
| LIVE-0013 | probe_sources_absent |
| LIVE-0009 | ci_discovery_ok; promote_ready=false |
| LIVE-0014 | tip_lag field present; plane vs plane-origin none |
| maturity | content_hash `57319b31…` Cal passed |
| unlock | absent; e4 single-host PoC |
| mcp_tools_new | 0 |

## Ranked #1 shipped — HEAL-refuse-clamp-passthrough

**claim_bound:** `structured_refuse_ok_false_not_packavoid_clamped`  
**status:** `live_proven_post_redeploy` (PR #260 → tip `6d1f928`)

- `apply_response_budget_clamp`: early \(O(1)\) passthrough when `ok=false` ∧ non-empty `refuse_code`
- Unit: synthetic refuse under B=20 identity; dispatch land B=20 → `land_budget_floor`
- OPT comprehend B=20 non-regress held
- MCP pack_context description documents the heal
- **Live post-redeploy:** land \(B=20/50\) → `refuse_code=land_budget_floor` + `retry_land`; comprehend \(B=20\) still PackAvoid

## Local CI (LOAD=0)

Full CircleCI-equivalent under `LOAD=0` / `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`:

- `cargo fmt --all -- --check` · `clippy --workspace --all-targets -D warnings` · `test --workspace` · bootstrap ×2 · differential SAST on touched sources (0 findings) · ruff · pytest unit (**580 passed**, 18 integration deselected) — **green**
- CircleCI remote not claimed green (credits may be absent).

## Explicit non-claims

No multi-host / unlock invent; no L5 / `promote_ready`; no edge widen / `SYMBOTREE_ALLOW_TOOLS=all`; no maturity silent mutate; no new MCP tool/mode; OPT-pagerank-dense not re-implemented; CircleCI remote not claimed green — local LOAD=0 is the gate. Live `live_proven_post_redeploy` stamped after MCP redeploy of PR #260 tip `6d1f928` (land \(B=20\) → `land_budget_floor`).

## Stress-test

- **Breaks down:** If a buggy path stamps `refuse_code` on a huge success-shaped body, passthrough skips PackAvoid — refuse envelopes must stay compact by construction (LIVE refuse library).
- **Scales badly:** N/A — \(O(1)\) check; does not expand reply size.
- **Simpler outperforms:** Docs-only “don’t pass B=20 to land” is cheaper but does not stop automated agents that already do (OPT reconfirm historically used land B=20). Code passthrough is the honesty fix.
