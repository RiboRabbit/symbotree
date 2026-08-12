# LIVE-AUDIT-20260810c — Optimize surfaces re-rank (no-anomaly stop)

**Status:** `green_document_not_ship`  
**Workspace tip:** `7ff46f0…` (PR #261 HEAL-refuse-clamp postdeploy docs)  
**Plane tip observed:** `6d1f928…` (PR #260 HEAL-refuse-clamp; LIVE-0014 `lag_kind=none` vs plane `origin/main`)  
**Evidence:** `docs/project-files/14-world/LIVE-AUDIT-20260810c-optimize-surfaces-evidence.json`  
**Non-goals held:** `mcp_tools_new=0`; no multi-host / COGARCH-3523 unlock / L5 / `promote_ready`; no edge widen; maturity pin bit-identity held; closed OPT/HEAL not re-opened as residual.

## Assumptions

1. Primary deliverable = fresh live audit after HEAL-refuse-clamp `live_proven_post_redeploy`, then ship ranked #1 **only if** ≤surgical honesty residual.
2. HEAL-sast / HEAL-refuse / OPT-clamp / OPT-ringbuf / OPT-pagerank are closed hold-table non-regress only.
3. Unlock-gated / epic cards stay ranked, not shipped.
4. Plane tip lag vs workspace `7ff46f0` is docs-only (PR #261); code honesty lives on plane `6d1f928`.
5. OPT PackAvoid reconfirm uses **comprehend** \(B=20\), not land tiny-\(B\) (land under floor is LIVE-0004).

## Council design (condensed)

### Systems Architect — honesty gaps vs capacity epics

After HEAL-refuse-clamp closeout, live matrix shows **no remaining ≤surgical honesty gap**. Capacity/epic work (τ retune, rust template, multi-host, prompt paths) is not a honesty bug. Sparse-file `named_decl_density` is page-fill vs fixed \(L\), not a refuse lie.

### Applied Mathematician — density vs recall

LIVE-0012 defines page-fill density

\[
\rho=\frac{n_{\mathrm{page}}}{L},\quad L=100.
\]

DoD is \(\rho\ge 0.8\) on `platform.rs` where \(N_{\mathrm{file}}\gg L\). Recall

\[
r=\frac{n_{\mathrm{page}}}{\max(N_{\mathrm{file}},1)}
\]

is separately recoverable from fields already on the reply. Live sparse files:

| path | \(N_{\mathrm{file}}\) | \(n_{\mathrm{page}}\) | \(\rho\) | \(r\) |
|------|----------------------:|----------------------:|---------:|------:|
| platform.rs | 165 | 100 | 1.00 | 0.61 |
| sast/lib.rs | 5 | 5 | 0.05 | 1.00 |
| stream/lib.rs | 12 | 12 | 0.12 | 1.00 |
| allowlist.rs | 47 | 47 | 0.47 | 1.00 |

**Verdict:** IMPROVE-lib-rs-path-only-density **green — document, do not ship.** Optional `named_decl_recall` would be enhance, not heal.

### Algorithmic Master — OPT-pagerank-dense

Target \(\bar{r}\ge 0.75\), \(\mathrm{context\_loss}=0\). Live STREAM-304 batch \(n=4\): \(\bar{r}=0.9708\). **green_document_not_ship.**

### Cognitive Neuroscientist — why keep \(\rho\) vs \(L\)

Fixed-\(L\) page-fill is the attention-capacity signal (working-memory budget over a fixed page). Changing the denominator to \(\min(L,N_{\mathrm{file}})\) would erase sparsity information agents use when deciding whether path-only is useful vs name→edit.

### QA Architect / Engineer / Specialist — live matrix

Land → roam file → travel/probe → LIVE-0004×(B=20/50/500/2000 + roam dir + blank world) → LIVE-0005 blank → LIVE-0010 rust codegen → LIVE-0011×4 → LIVE-0013 empty sources → drain observe → PackAvoid comprehend B=20 → HEAL-refuse land B=20/50 → cold/warm SAST → PageRank batch → path-only density×4 → closed-loop analyze → evolve tip_lag → promote status.

### Master Roadmapper

| Phase | Build | Gate |
|-------|-------|------|
| 0 | Tip sync + hold table | tip known; holds green |
| 1 | Live matrix + ranked backlog ≥8 | evidence JSON |
| 2 | No ≤surgical #1 → **green_document_not_ship** stop | no code ship |
| N | Falsifiable closeout | see evidence JSON |

## Hold table (non-regress)

| Surface | Result |
|---------|--------|
| HEAL-refuse-clamp-passthrough | land \(B=20/50\) → `land_budget_floor`; comprehend \(B=20\) PackAvoid |
| HEAL-sast-first-parse-delta | cold `cold_cache=true` `content_change=false`; warm `changed=false` |
| OPT-platform-pack-clamp | comprehend `budget_tokens=20` → `clamped=true` + `recovery_hint` |
| OPT-ringbuf-drain-observe | empty drain ok; p95 fields present; `mcp_tools_new=0` |
| LIVE-0004 | land_budget_floor @ B=20/50/500/2000; roam_focus_not_file; world_id_blank |
| LIVE-0005 | query_name_blank |
| LIVE-0010 | language_unsupported_codegen (allowlist.rs×parse) |
| LIVE-0011 | roam_focus_absent / probe_binary_not_found / usdt_language_unsupported / surgery_target_not_found |
| LIVE-0012 | platform.rs named_decl_density=1.0; selector_absent |
| LIVE-0013 | probe_sources_absent |
| LIVE-0009 | ci_discovery_ok; promote_ready=false |
| LIVE-0014 | tip_lag field present; plane vs plane-origin none |
| maturity | content_hash `57319b31…` Cal passed |
| unlock | absent; e4 single-host PoC |
| mcp_tools_new | 0 |

## Ranked #1 — no ship

**Top residual:** IMPROVE-lib-rs-path-only-density — **green_document_not_ship**  
**claim_bound:** `no_anomaly_ranked_backlog_no_surgical_honesty_ship`

No ≤surgical honesty residual after HEAL-refuse-clamp. Do not force an epic.

## Local CI (LOAD=0)

Full CircleCI-equivalent under `LOAD=0` / `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`:

- `cargo fmt --all -- --check` · `clippy --workspace --all-targets -D warnings` · `test --workspace` · bootstrap ×2 · differential SAST on touched sources (docs-only ⇒ 0 `.rs` / 0 findings) · ruff · pytest unit (**580 passed**, 18 integration deselected) — **green**
- CircleCI remote not claimed green (credits may be absent).

## Explicit non-claims

No multi-host / unlock invent; no L5 / `promote_ready`; no edge widen / `SYMBOTREE_ALLOW_TOOLS=all`; no maturity silent mutate; no new MCP tool/mode; OPT-pagerank-dense / IMPROVE density not code-shipped; closed HEAL/OPT not re-litigated as open residual; CircleCI remote not claimed green — local LOAD=0 is the gate. No `live_proven` for a new code ship (none shipped).

## Stress-test

- **Breaks down:** Agents that gate LIVE-0012 solely on \(\rho\) without \(N_{\mathrm{file}}\ge L\) will mis-flag sparse files — DoD stays scoped to platform.rs.
- **Scales badly:** Redefining \(\rho\) as recall would mute the page-capacity signal.
- **Simpler outperforms:** Docs-only clarification of page-fill vs recall outperforms a code change when no lie exists.
