# WORLD-4006 | Engram summary meaning (Hess/NLI fail-closed)

**Status:** Implemented  
**Epic:** WORLD-4000 / Phase 51  
**Depends on:** WORLD-4002 (site engram ledger + STREAM summaries at \(H_{\mathrm{node}}\)); SYMBODOC-3805 (`entails`)  
**Soft predecessors (not re-litigated):** WORLD-4003 \(\Lambda_{\mathrm{hot}}\) + `never_reland`, WORLD-4004 PEG Hamming \(\tau=0\) + `peg_focus_hints`, WORLD-4005 team Fluency compiler, AGENT-3702 mission compiler  
**Evidence:** [`WORLD-4006-engram-meaning-evidence.json`](./WORLD-4006-engram-meaning-evidence.json)

Does **not** implement WORLD-4007 (live \(K\)-agent swarm wall-clock) or WORLD-4008 (fleet gate). Does **not** re-implement 4002 append law, 4003 replay, 4004 PEG emit law, or 4005 team compile. Does **not** register an MCP tool named `mission` (`mcp_tools_new=0`). Does **not** invent `pack_context` mode=`hess` / `nli` / `meaning` / `engram` / `mission`.

## Intent

Fail-closed Hess / NLI check on WORLD-4002 engram STREAM summaries so a hallucinated or off-locus \(\varepsilon\) cannot be treated as meaning; refuse (do not invent prose); Hamming / PEG emit law stays the bandwidth gate; still no new MCP tool.

[Cognitive Neuroscientist]: mechanism = **precision-weighted prediction error** vs the 4004 Hamming identity triple. Borrowed property: **refuse low-precision meaning**, not “understand the summary.” Engineering: a fail-closed score / NLI entailment check on \(\varepsilon\) against the locus STREAM / `git_sha` / \(H_{\mathrm{node}}\). **We did not implement cortex.**

[AI/ML]: NLI / Hess is an *inference* check, not training. No online fit. Fail-closed under `LOAD=0` / missing model / missing gold = `refuse_code` structured, applied/appended unchanged. 3805 default is exact hash / schema match; neural NLI remains opt-in and **unshipped**. Do not claim SOTA NLI or 3805 FPR/FNR/ECE.

[Out-of-the-Box]: the constraint is the feature. If we cannot score meaning, we keep the 80-token STREAM residue and the Hamming emit. Do not generate a nicer English paragraph to “help the team.”

## Assumptions (true at start)

1. WORLD-4005 is on `origin/main` as merge of PR #333 (`72e15e9`). WORLD-4004 is on main as merge of PR #332 / `2e88997`. This ticket branched from that tip so `team_fluency.rs`, `compile_team_missions`, and 4004 `peg.rs` exist.
2. SYMBODOC-3805 shipped OpenAPI / hash-equality Hess only. Neural NLI is **not** shipped. Reuse `entails(claim, evidence) -> {support, contradict, unknown, score}` and fail-closed unknown/contradict. Do not retune 3805 constants.
3. First live pass: Cursor Cloud MCP namespace `symbotree-private-plane` failed discovery (`namespaceStatus=error`); used local unix-socket `symbotreed` (`--socket /tmp/world-4006-hess.sock`). `--allow-tools all` is **local UDS only**, not a public endpoint. Follow-up pass: Cursor `symbotree-private-plane` **ready**; land/roam/evolve/query/edit-pack on that plane. Plane checkout is `origin/main` `72e15e9` (WORLD-4005) so `engram_meaning.rs` session-cache-misses — documented, no invented mode.
4. 4006 is optional lag in the epic: it must not block 4002–4005 already-green paths. If Hess/NLI runtime is unavailable, structured skip/refuse with honesty fields; PEG and team Fluency still work. PEG emit does **not** depend on Hess passing.

## Input / output

**Input:** an engram \(\varepsilon\) (STREAM summary at a locus, \(\|\varepsilon\|\le 80\) tokens) + locus identity \((H_{\mathrm{node}}, \mathrm{path}, \mathrm{git\_sha})\), optional locus STREAM body / frozen gold `compute_evidence_content_hash` / STREAM digest \(c\).

**Output:** additive honesty `{hess_ok, nli_ok, meaning_refused, refuse_code, score, hess_label, hess_backend, hess_tau, …}`. Fail-closed.

Library: `crates/symbotree-daemon/src/engram_meaning.rs` (`check_engram_meaning`, `append_engram_checked`). Python mirror: `python/symbotree_orchestrator/symbotree_orchestrator/engram_meaning.py`. Not an MCP tool.

## Decision rule \(\tau_{\mathrm{hess}}\)

Wraps `symbotree_decoder::symbodoc::hess::entails` (Md source kind, exact `compute_evidence_content_hash`).

\[
\mathrm{admitted}(\varepsilon) \iff \mathrm{label}=\mathrm{support} \land \mathrm{score}=1.0 \land \lnot\mathrm{nli\_required}
\]

\(\tau_{\mathrm{hess}}=\) **exact equality** of CACHE content-hash(`evidence`, \(\varepsilon\), \(\emptyset\)) vs gold (frozen fixture hash **or** hash of the locus STREAM body). Off-locus `ident[ path]` \(\ne\) locus path → `contradict` / `engram_off_locus`. Empty / malformed / over-cap / missing gold / disabled Hess / required NLI → refuse.

\(P(\mathrm{accept}\mid\mathrm{unavailable})=0\). Exact-hash FPR on constructed negatives \(=0\) by construction (mismatch never yields `support`; same as 3805). Soft 3805 thresholds are **not** retuned. Neural NLI p95 200 ms is **unshipped** and must not claim ENGINE-403 `HESS_SMT_ENVELOPE` (50 ms).

Hamming \(d\) (4004 identity triple \((H_{\mathrm{node}}, c, H(\varepsilon))\), \(\tau=0\)) is **not** this metric. Hamming is discrete identity; Hess/NLI is (approximate) meaning. 4004 already deferred meaning here.

## Hallucinated / off-locus refuse

Constructed \(\varepsilon\) that does not entail / is Hess-far from the locus STREAM (or frozen gold) → structured refuse; **do not append** a “fixed” summary; **do not chat it out**. Empty / malformed \(\varepsilon\) → refuse, not a generated filler. `append_engram_checked` refuses on meaning fail, then appends iff lease-admitted **and** the checked \(\varepsilon\) equals `summarize_surgery` output. `append_engram` itself is unchanged (optional lag).

## Non-regress PEG + ledger + team Fluency

- PEG emit: \(\mathrm{emit}(a,v)\iff d(H_v,\hat H_v)>\tau=0\) OR new \(\varepsilon\) landed. Quiet fixture `peg_emitted=0`. `dry_run` still does not append. `predict_all` refused. `never_reland`. Mean \(\|\varepsilon\|\le 80\) tokens (B3). 4006 does **not** inflate summaries.
- `consume_meaning` stamps JSON only; does **not** change `peg_emitted` / `peg_tau`.
- `compile_team_missions` still emits \(K\) tapes; Job A `locate_edit` \(\hat J=220\) `land_emitted=false`; `chat_used=false`; `mcp_tools_new=0`.

## Honesty fields (additive JSON; no schema fork)

Schema id still `symbotree-world-commit-v1`. Additive: `hess_ok` / `nli_ok` / `meaning_refused` / `mcp_tools_new=0` / `chat_used=false` on evolve (`attach_peg` defaults `meaning_refused=false`; `consume_meaning` overwrites), `MissionReply::to_json`, and `TeamCompileReply::to_json`. Old WorldCommit / evolve / `compile_mission` / team replies without these fields still parse (`serde` default; no `deny_unknown_fields`).

Did **not** grow `PegHonesty` / `EngramHonesty` structs (clippy `result_large_err` when `PegHonesty` grew). JSON attach is the additive surface.

## Complexity

[Algorithmic Master]

| Op | Bound | vs theoretical |
|----|-------|----------------|
| Hess hash check | \(O(\|\varepsilon\|+\|\mathrm{locus\_stream}\|)\) SHA-256 + linear STREAM-marker scan; \(\|\varepsilon\|\le 80\) tokens | not \(\Theta(N)\) corpus; hash equality inside 3805 SMT 50 ms envelope (256 hashes \(\ll\) 50 ms). Neural NLI opt-in p95 200 ms **unshipped** — do not claim 50 ms for it |
| PEG emit | \(O(1)\) after `HashMap` lookup; \(\|\mathrm{watch}\|\le 64\) | unchanged 4004 |
| Team compile | \(O(K\cdot\|P\|)\), \(\|P\|\le 32\) | unchanged 4005 |
| Chat (forbidden) | \(\Theta(K^2 m)\), \(m=400\) | \(K=8\): 22400 vs PEG expected 640 |

No closed-form proof that exact-hash \(\tau_{\mathrm{hess}}\) is information-theoretically optimal. Substitute: frozen fixtures (entailment true / contradiction / off-locus / empty) + 3805 pattern. [Applied Mathematician]

## Gates

| Gate | Claim | How measured |
|------|-------|----------------|
| A1 | Gold on-locus \(\varepsilon\) that 3805/Hess accepts → `meaning_ok`; append path unchanged if lease-admitted | unit |
| A2 | Hallucinated / contradiction / off-locus \(\varepsilon\) → structured refuse; no append; no generated replacement | unit |
| A3 | Empty / malformed \(\varepsilon\) → refuse | unit |
| A4 | Runtime unavailable / `LOAD=0` missing scorer → fail-closed skip/refuse honesty; PEG quiet fixture still `peg_emitted=0`; team compile still ok | unit |
| A5 | Additive parse: WorldCommit / evolve / `compile_mission` / team reply without `hess_*` still parse | unit |
| A6 | 4004: PEG \(\tau=0\) Hamming; `chat_used=false`; `predict_all` refused; `dry_run` no append | unit |
| A7 | 4002: `dry_run` does not append; \(\|\varepsilon\|\le 80\) | unit |
| A8 | 4003 `never_reland` | unit |
| A9 | 4005: \(K=2\) team compile; Job A \(\hat J=220\) `land_emitted=false`; `chat_used=false`; `mcp_tools_new=0` | unit |
| A10 | 3606 overlap refuse; 3702 mission MCP still unregistered | unit |
| A11 | \(p\to 1\) honesty unchanged: PEG \(K=8\) \(T=17.12>16.67\); meaning layer does not switch to chat | unit |

## Live reconfirm (Cursor private-plane MCP; plus earlier local-UDS pass)

`world_id` / `session_id` = `world-4006-hess`. Fluency: compile locally (`explore_unknown_crate` land → roam FILE; Job A `locate_edit` Ĵ=220). After each MCP reply, `--last-reply`. Land (`budget_tokens\ge 3600`) → roam plane-visible `crates/symbotree-daemon/src/engram_ledger.rs` → evolve `never_reland`. `mcp_tools_new=0`; no `mission` tool (compiler `mcp-refuse` = `mission_mcp_locked`). Local CI only. No GitHub Actions.

Hess/NLI proven on **unit fixtures**. Plane checkout is WORLD-4005 (`72e15e9`); `engram_meaning.rs` is not on `plane_checkout` and session-cache-misses (`allowlist=[.symbotree/**,artifacts/**]`). Fluency `named_miss` asked comprehend of that path; **do not invent a mode** and do not retry the same payload. Job A live smoke used plane-visible `allowlist.rs::from_names`. Quiet evolve on this plane has **no** `meaning_refused` key — additive parse (gate A5): pre-4006 JSON still loads. Do **not** claim live neural NLI or `live_K_agent_cursor_swarm`.

### Pass B — Cursor `symbotree-private-plane` (namespace ready)

| Field | Value |
|---|---|
| Cursor MCP `symbotree-private-plane` | **ready** |
| bytes_source | `plane_checkout` |
| plane / origin/main tip | `72e15e9` (WORLD-4005); lag_kind=`none` vs origin/main; **4006 not on plane** |
| LAND_tokens | 592 |
| clamped | false |
| context_loss | false |
| world_commit_written | true (land + evolve) |
| never_reland | true |
| roam path | `crates/symbotree-daemon/src/engram_ledger.rs` (indexed hub) |
| roam horizon_tokens | 3 |
| H(S) land → roam → evolve | `68ebdf19…bc55` unchanged |
| evolve added | 0 |
| peg_emitted / peg_tau | 0 / 0 (quiet); `peg_watch_len=1`, cap 64 |
| meaning_refused on plane evolve | **absent** (plane is pre-4006; additive) |
| query `engram_meaning.rs::check_engram_meaning` | session-cache-miss; documented |
| Job A `from_names` | node_id=599, hash=`86f1ab79…5f92`, `hash_match_count=1`; edit-pack ok; `land_emitted=false` |
| team compile K=2 (local compiler) | follow-rate 1.0; Job A `land_emitted=false`; explore teammate lands; `chat_used=false`; `mcp_tools_new=0` |
| mcp_tools_new | 0 |
| mission in MCP list | false |
| pack_context modes invented | false |
| cal_gate | passed (`57319b31…e740`) |
| maturity sha256 | `5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2` (unchanged) |
| sticky e4_fs_stitch | `absent_single_host_poc` |
| live_K_agent_cursor_swarm | **false** |
| neural NLI claimed | **false** |

### Pass A — local unix MCP (Cursor discovery failed; kept as prior honesty)

Workspace daemon at 4006 sources: LAND_tokens=1712, H(S) land `5f56941b…8af5` then roam/evolve `aa4689e5…227b`, `meaning_refused=false`, query `check_engram_meaning` node_id=2395. `--allow-tools all` was local UDS only.

## Non-goals (honored)

New MCP tool / `pack_context` mode (`hess`, `nli`, `meaning`, `engram`, `team`, `fluency`, `peg`, `gossip`, `chat`, `mission`, …); schema fork; chat bus; replacing Hamming \(\tau\) with Hess as the PEG emit predicate; generating free-text summaries when Hess/NLI is unavailable; claiming biological fidelity or neural NLI FPR/FNR/ECE; live swarm wall-clock; L5 auto-merge; maturity overwrite; `SYMBOTREE_ALLOW_TOOLS=all` on a public endpoint; shipping 4007/4008 “while we’re here”; retuning B4 constants (\(p=0.25\), \(s=4\), \(e=80\), \(m=400\)) or `PEG_TAU=0`.

## Defect escape named

Hess required for PEG emit (would retune 4004); free-text generation when the scorer is absent; inventing `pack_context` mode=`hess`; registering `mission`; claiming neural FPR/FNR from hash fixtures; `live_K_agent_cursor_swarm` from this ticket; clamp treated as success; 4002–4005 tests red.

## Falsifiers

- New MCP tool or `pack_context` mode (including `mission`)
- Schema fork
- Chat bus / transcript next to Fluency
- PEG \(\tau\) retuned or Hess required for emit
- Free-text generation when scorer absent
- Live swarm wall-clock claimed
- Neural FPR/FNR/ECE claimed without labels
- 4007 / 4008 shipped “while we’re here”
- 4001–4005 tests red

## Stress-test (own design)

1. **Hess/NLI unavailable** → fail-closed skip/refuse; Hamming PEG still coordinates; do not invent English. Optional lag: 4002–4005 paths that never call `check_engram_meaning` stay green.
2. **Semantic disagreement not localized to \(H_{\mathrm{node}}\)** (UX copy, product intent) — meaning check has no gold; refuse, keep a human channel. Do not force stigmergy.
3. **A string-equal / schema-only check is simpler and will outperform Hess on exact STREAM fixtures.** 3805 already shipped hash equality; this ticket *is* that check wrapped onto \(\varepsilon\). Hess earns keep when a future opt-in neural NLI must accept a paraphrase of the same residue; until that ships, exact-hash **is** the product, not ceremony pretending to be NLI. Say so: neural NLI did **not** ship.
4. **Scoring every quiet evolve would add latency.** Bound checks to emitted \(\varepsilon\) only (\(\|\mathrm{watch}\|\le 64\), emit rare under \(p=0.25\)). Quiet evolve stamps `meaning_refused=false` without hashing the corpus.
5. **Where a simpler approach wins:** `==` on the surgery STREAM string vs gold — identical FPR=0 on these fixtures, fewer types. Keep the 3805 `entails` wrap so a later NLI backend can swap in without a second algebra; until then, do not market this as meaning-understanding.

## Roadmap (do not execute past 4006)

- **Phase 0:** WORLD-4001 charter + estimator (done).
- **Phase 1:** WORLD-4002 ledger (done).
- **Phase 2a:** WORLD-4003 quotient replay (done).
- **Phase 2b:** WORLD-4004 PEG (done).
- **Phase 3:** WORLD-4005 Team Fluency (done).
- **Phase 3b (this ticket):** optional meaning lag. Gate → 4007 eval (first allowed live-swarm claim).
- **End-state:** WORLD-4008 fleet gate — **not** this PR.

**End-state of 4006 achieved if:** fail-closed Hess/NLI on fixture \(\varepsilon\); hallucinated / off-locus / empty summaries refuse with no append and no generated replacement; Hamming/PEG/4005/3702 non-regress; additive parse; \(P(\mathrm{accept}\mid\mathrm{unavailable})=0\); neural NLI unclaimed; `mcp_tools_new=0`; mission MCP unregistered; catalog 4006=`implemented` and `next_open=WORLD-4007`; notes+evidence; local CI only.

**Not achieved if:** any falsifier above fires.
