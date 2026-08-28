# WORLD-4003 | Quotient hot set + hippocampal replay into Evict_B

**Status:** Implemented  
**Epic:** WORLD-4000 / Phase 51  
**Depends on:** WORLD-4002 (site ledger `load_last`), WORLD-3305 (evolve / never_reland), COGARCH-3509 (E2 quotient atlas)  
**Evidence:** [`WORLD-4003-quotient-replay-evidence.json`](./WORLD-4003-quotient-replay-evidence.json)

Does **not** implement WORLD-4004 (PEG / τ / predictors), 4005 (team Fluency), 4006 (Hess/NLI), 4007 (K-agent eval), 4008 (fleet gate). Does **not** re-implement WORLD-4002.

## Intent

On `mode=evolve`, consolidate a bounded hot set of recent site engrams onto the live E2 quotient (\(m=8\) archetypes) as an extra \(\Delta\) source into the working set \(S\), then Evict\(_B\) so \(\|S\|_c+\|\Lambda_{\mathrm{hot}}\|_c\le B\), never re-land — so working memory holds compressed locus history instead of every hub trail or a chat log.

[Cognitive Neuroscientist]: mechanism = **sharp-wave-ripple / systems consolidation** (compressed replay of recent traces into a neocortex-analogue \(S\), then prune). Borrowed property: **working-memory capacity**. Engineering: keep \(m\cdot d\) STREAM summaries in the evolve patch; evict the rest to disk. Disk already has per-locus history (4002). **We did not implement a hippocampus.**

[Out-of-the-Box / ADR D3]: the constraint is the feature. Hub-complete hot set \(13\cdot 8\cdot 80=8320>B=8000\) fails. Quotient \(m=8\): \(8\cdot 8\cdot 80=5120\le B\). Disk may store more; Evict\(_B\) must not.

## Mapping \(H_{\mathrm{node}}\) / file → quotient archetype

Live E2 atlas already emitted by land (`role=arch|inst`, `aid`, `quotient.m`):

1. Post-land horizon loci become `QuotientInstance {path, h_node, body, …}`.
2. `quotient::archetype_key(h_node, body)` = structural STREAM signature prefix (COGARCH-3509). Exact \(H_{\mathrm{node}}\) equality is too sparse; buckets are by signature, \(H_{\mathrm{node}}\) is recorded for `load_last`.
3. `build_buckets` is \(O(|H|)\) expected. Take at most \(m=8\) buckets (largest class first — same order as land).
4. Representative locus = first member of each selected bucket (arch analogue). Instance hubs (`role=inst`) share that chain — they do **not** each occupy a \(\Lambda_{\mathrm{hot}}\) slot.
5. `load_last(world_id, H_node, node_id, d=8)` at that locus (4002; oldest-first).
6. Lean-floor omit at \(B=3600\), empty atlas, or a locus with no aid → **structured miss** + empty \(\Lambda\) contribution (not panic, not silent skip). `node_id` stays a path component so two sites sharing a structural hash do not collapse (4002 A12).

## Replay into evolve (WORLD-3305 path)

`pack_context_evolve`: after CACHE \(\Delta\) collection, before Evict\(_B\):

- Select \(\Lambda_{\mathrm{hot}}\) from the in-memory land horizon (no corpus rescan, no `mode=engram`).
- Inject STREAM summaries as `engram_replay` on the evolve payload (not as new horizon hubs — that would look like a re-land and would change \(H(S)\) on null \(\Delta\)).
- Reserve \(\|\Lambda_{\mathrm{hot}}\|_c\) from the Evict\(_B\) cap so \(\|S\|_c+\|\Lambda_{\mathrm{hot}}\|_c\le B\).
- `never_reland=true` always on this path. Replay **does not call land**. Replay **does not pack the whole repo**.
- If evolve is `clamped` or `context_loss`, those fields stay honest — no PackAvoid-rewrite into a fake success.

Homeostasis COGARCH-3511 replay ring is a **different** object (session overload replay). 4003 is site-engram replay via the 4002 ledger.

## Honesty (additive JSON; schema id unchanged)

Schema id stays `symbotree-world-commit-v1`. Additive evolve fields (old replies without them still parse via `serde default`):

`lambda_hot_tokens`, `lambda_hot_archetypes`, `lambda_hot_fits_B`, `hub_hot_tokens`, `hub_hot_fits_B`, `engrams_replayed`, `never_reland`, plus `lambda_hot_misses` / `lambda_hot_locus_refuses` when present.

`hub_hot_*` is a **counterfactual**. Selecting hub-hot as the working set is refused (`hub_hot_exceeds_B`); it is never used.

## Complexity

[Algorithmic Master]

| Op | Bound | vs theoretical |
|----|-------|----------------|
| select \(\Lambda_{\mathrm{hot}}\) | \(O(|H|)\) bucket build on land E2 atlas (\(n=13\), \(m=8\)) | not \(O(N)\) corpus; set-cover OPT is NP-hard — greedy is the same land cover |
| `load_last` per selected locus | \(O(d)\) after \(O(1)\) expected path resolve | 4002; matches lower bound to emit \(d\) records |
| replay inject | \(O(md)\) STREAM tokens into evolve \(\Delta\) | frozen \(m=d=8\) ⇒ \(O(1)\) |
| Evict\(_B\) | existing \(O(n\log n)\) | 3701 \(\ge\tfrac12\) OPT fractional if no item \(>B\); **no new eviction** |
| working-set RAM | \(O(md)=O(1)\) | disk remains \(O(E)\); `load_all` refused |
| vs hub-hot | \(13\cdot 8\cdot 80=8320>B\) | that design is illegal under \(B\) |

## Mathematical claim (B1 hot-set half)

[Applied Mathematician]

Closed form (tokenizer `approx_cl100k_offline`; \(e=80\) is the per-summary cap, not the fixture mean):

\[
\|\Lambda_{\mathrm{hot}}\|_c \le m\cdot d\cdot e = 8\cdot 8\cdot 80 = 5120 \le B=8000
\]

\[
|H|\cdot d\cdot e = 13\cdot 8\cdot 80 = 8320 > 8000
\]

\(\|S\|_c+\|\Lambda_{\mathrm{hot}}\|_c\le B\) is **not** closed-form for live \(S\) (variable). Measure `retained_tokens + lambda_hot_tokens` on the evolve envelope. Targets: `lambda_hot_fits_B=true`; `hub_hot_fits_B=false`; `never_reland=true`; `clamped=false` on the happy-path fixture.

4002 B2 / 4001 estimator tests stay green (non-regress). Gate (epic): replay does not re-land.

## Gates

| Gate | Claim | How measured |
|------|-------|----------------|
| A1 | fixture \(\ge m\) mapped loci with engrams: \(\|\Lambda_{\mathrm{hot}}\|_c\le 5120\le B\); `lambda_hot_fits_B` | unit |
| A2 | hub-hot \(13\cdot 8\cdot 80=8320>B\); selecting hub-hot refused / not used | unit |
| A3 | evolve + injected \(\varepsilon\) → `engrams_replayed≥1` ∧ `never_reland` ∧ land not invoked | unit (land then evolve) |
| A4 | evolve null-\(\Delta\) → `never_reland`; \(H(S)\) stable | unit |
| A5 | missing ledger / no archetype → empty \(\Lambda\) + structured miss; not panic | unit |
| A6 | corrupt JSON → locus refuse; evolve still `never_reland` | unit |
| A7 | \(d\)-cap: \(>8\) seqs contribute at most 8 | unit |
| A8 | RAM \(\le O(md)\); no `load_all` API | unit |
| A9 | old evolve / WorldCommit without `lambda_*` still parses | unit |
| A10 | cross-tenant: leakage \(=0\) (3605 `tenant_partition`) | unit |
| A11 | 4002 dry_run still does not append | unit |
| A12 | `node_id` two sites sharing hash do not collapse | unit |
| B1 | closed-form 5120≤B, 8320>B; clamp honesty preserved | unit + estimator |

## Live reconfirm (private-plane)

`world_id` / `session_id` = `world-4003-replay`. Fluency Job A: `query_ast_node(pack_context_evolve)` → `H=0810a01b…` `node_id=42126`; `query_ast_node(load_last)` → `H=7d291aa6…` `node_id=5268`. Greenfield inject for `engram_replay.rs` (not K_core). Plane MCP is the **checked-out daemon** (WORLD-4002 at `926d652`); evolve envelopes therefore **omit** `lambda_hot_*` until this PR is the running binary. Unit test `a3_evolve_injected_engrams_replayed_never_reland` proves the fields on the new binary. Do **not** claim a live 8-agent swarm.

| step | result |
|------|--------|
| land | ok; H(S)=`f87dd49f281f771916458f997f678f984fda9c03d076c8bcdf90f50c32099a7a`; world_commit_written=true; quotient m=8 n=13 ratio=0.996; LAND_base=1716 |
| roam | `crates/symbotree-daemon/src/world.rs` ok (not a cache miss); horizon_tokens=2474; H(S)=`76b62e720aff2fa9832c0ba56957c3828fe93ceedff472e462b50f04a39c4ff8` |
| evolve | ok; `guidance.never_reland=true`; added=0; H(S) unchanged vs roam; world_commit_written=true |
| LAND_tokens | 1712 |
| clamped / context_loss | false / false on land, roam, evolve |
| world_commit_written | true (land + evolve) |
| never_reland | true (evolve guidance + unit a3/a4) |
| lambda_hot_* | **absent** on plane daemon (pre-4003); present in unit a3 (`lambda_hot_fits_B=true`, `engrams_replayed=8`, `never_reland=true`) |
| mcp_tools_new | 0 |
| cal_gate | passed; expected=`57319b315ba20d4fe6f2178dae4e0cbab68f4ce60e3ae92dbd416dc23de5a740` |
| maturity sha256 | `5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2` unchanged |
| sticky e4_fs_stitch | `absent_single_host_poc` |
| new-file cache miss | roam used `world.rs` (plane-visible). `engram_replay.rs` was not required for the live roam. |

## Non-goals (honored)

New MCP tool / `pack_context` mode (`engram`, `replay`, `chat`, `mission`, …); schema fork; PEG / team compiler / Hess; whole-repo pack; L5 auto-merge; maturity overwrite; `SYMBOTREE_ALLOW_TOOLS=all` on a public endpoint; unbounded RAM ledger load; claiming biological SWR fidelity.

## Defect escape named

Evolve that re-lands because engram \(\Delta\) looks “large”; clamp treated as success; hub-hot silently used when quotient omit at \(B=3600\) lean floor.

## Falsifiers

- New MCP tool or `pack_context` mode
- Schema id forked; old evolve reply cannot parse
- Replay re-lands
- Hub-hot used as the working set (\(8320>B\) ignored)
- PEG / team compiler / Hess shipped
- Whole-repo pack or omniscience claim
- Fixture-only live swarm claim
- Unbounded RAM load of the ledger
- 4002 or 4001 tests red

## Stress-test (own design)

1. **Biological SWR is lossy and non-Merkle.** Cortex replay does not keep `context_loss` bits. Our replay **must** keep `clamped` / `context_loss` honesty and must not PackAvoid-rewrite. If we claimed “we implemented SWR,” that would be a lie; we borrowed working-memory capacity only.
2. **\(m=8\) archetypes hide a high-value instance hub** (quotient miss). A lease-critical instance that shares a STREAM signature with a popular class will not get its own \(\Lambda_{\mathrm{hot}}\) chain. `git log -L` / roam-focus on that one file outperforms replay. Named in A5 misses (`quotient_miss:…`).
3. **\(p\to 1\) surprise** (every site hot) makes \(\Lambda_{\mathrm{hot}}\) a FIFO of noise. A single Job A Fluency agent (\(\Gamma=8.64\)) beats replay. WORLD-3606 already said chaotic swarms lose; 4003 does not repeal it. PEG (4004) is the next filter.
4. **A 1-file repo does not need the quotient.** Land + `git log` already fit \(B\). BREF earns keep at restart, \(K\ge 2\), and monorepo \(T_{\mathrm{packed}}\gg B\).

## Roadmap (do not execute past 4003)

- **Phase 0:** WORLD-4001 charter + estimator (done).
- **Phase 1:** WORLD-4002 ledger (done).
- **Phase 2a (this ticket):** quotient replay into Evict\(_B\). Gate → 4004 PEG.
- **Phase 2b:** WORLD-4004 PEG.
- **Phase 3:** WORLD-4005 team Fluency.
- **End-state:** WORLD-4008 fleet gate — **not** this PR.

**End-state of 4003 achieved if:** \(\|\Lambda_{\mathrm{hot}}\|_c\le B\) on the fixture (measured); hub-hot without quotient fails (\(>B\)); evolve consolidates recent \(\varepsilon\) and keeps `never_reland`; working set is \(O(md)\); WorldCommit v1 still loads; `mcp_tools_new=0`; catalog 4003=`implemented` and `next_open=WORLD-4004`.

**Not achieved if:** any falsifier above fires.

## Next

**WORLD-4004** — Prediction-Error Gossip protocol (not chat).
