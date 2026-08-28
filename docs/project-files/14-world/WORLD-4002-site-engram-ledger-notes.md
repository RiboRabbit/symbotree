# WORLD-4002 | Site engram ledger — implementation notes

**Status:** Implemented  
**Epic:** WORLD-4000 / Phase 51  
**Depends on:** WORLD-4001 (Accepted + estimator), WORLD-3602 (WorldCommit), WORLD-3605 (leases)  
**Evidence:** [`WORLD-4002-site-engram-ledger-evidence.json`](./WORLD-4002-site-engram-ledger-evidence.json)

Does **not** implement WORLD-4003 (quotient replay), 4004 (PEG), 4005 (team Fluency), 4006 (Hess/NLI), 4007, 4008.

## Intent

Persist an append-only, site-addressed Merkle trail of agent work at CACHE loci, bound to `git_sha`, with STREAM-304-shaped summaries \(\le 80\) `approx_cl100k_offline` tokens, written **only** on lease-admitted durable apply — so the next agent can read “what happened here” without packing the repo or reading a chat log.

[Cognitive Neuroscientist]: this is an **eligibility trace** at the locus (credit assignment), not a session diary. Mechanism borrowed: synaptic eligibility traces assign credit to the site that changed; we persist \(\varepsilon\) only when a write actually landed under a lease.

## Layout (one, not both)

```text
.symbotree/world/<world_id>/engrams/<H_node>/<node_id|na>/<seq>.json
.symbotree/world/<world_id>/engrams/<H_node>/<node_id|na>/HEAD.json
.symbotree/world/<world_id>/engrams/HEADS.json
```

**Why this over a single JSONL sidecar:** last-\(d\) lookup is \(O(d)\) after \(O(1)\) path resolve (directory key \(\equiv\) hash map). JSONL would be \(O(E)\) scan unless a second index existed (two formats). Crash-safe append is temp+rename per object (same as WORLD-3602). `node_id` is a path component so two sites sharing a structural hash do not share a chain (CTXPACK-1803).

**Stress-test (where this loses):** a repo with \(E\sim 10^6\) tiny engrams will blow inode counts; a 1-file homework repo is already served by `git log -L`. An unbounded in-RAM `Vec<Engram>` cache would violate working-set \(B\) — we never load the whole ledger into RAM (`load_last` is bounded by \(d\), default 8). Prefer JSONL only if inode pressure is measured; this ticket keeps the epic default because it matches the \(O(1)\) lookup claim.

## Record (no source bytes, no diffs)

\[
\varepsilon_{v,t}=\bigl(\mathrm{parent}(\varepsilon),\;H_v,\;\mathrm{node\_id}?,\;\mathrm{git\_sha},\;H(S_t),\;a,\;J,\;\sigma_{\mathrm{STREAM}}\bigr)
\]

\[
H(\varepsilon)=\mathrm{sha256}(\mathrm{parent}\|H_v\|\sigma\|\mathrm{git\_sha})
\]

`load_last` is **oldest-first** (seq ascending). Corrupt JSON / \(H(\varepsilon)\) mismatch → structured refuse of that record (not panic, not silent skip). Missing ledger dir → empty list + `engram_ledger_absent`.

## Write path (B2)

Append \(\varepsilon\) **iff** `execute_ast_surgery` or closed-loop apply is lease-admitted **and** durable bytes persist (`applied≥1` ∧ `persisted=true`).

Must **not** append: `dry_run`; `empty_lease_set` / out-of-lease / cross-tenant refuse; `applied=1` without bytes (honesty lie).

## WorldCommit schema (additive only)

Schema id stays `symbotree-world-commit-v1`. Optional `engrams_head` (rolling SHA-256 of locus heads). Pre-4002 `commit.json` without the field still loads (`serde default`). persist/land/evolve/lease rewrites preserve the field (same pattern as `created_paths`).

Honesty: `engrams_head` / `engrams_head_present` on `WorldCommitHonesty`; `engram_appended` on surgery replies. `mcp_tools_new=0`.

## Summary (4002 bar, not 4006)

STREAM-shaped text of the surgery intent (`op[ kind]`, `call[ target]`, `ident[ path]`). If the body would exceed 80 tokens, truncate with `truncated=true`; stored body still \(\le 80\). Tokenizer: **`approx_cl100k_offline`** (same STREAM-304 offline tokenizer CTXPACK uses). Hess/NLI is WORLD-4006 — not built.

Roam envelope: **skipped** (prefer refuse-new-mode over stuffing a clamp-risk envelope). Library `load_last` is the read path.

## Complexity

[Algorithmic Master]

| Op | Bound | vs theoretical |
|----|-------|----------------|
| append | \(O(1)\) amortized: one seq object + HEAD + rolling `engrams_head` | Optimal among per-key logs; not a balanced Merkle tree (rolling digest is a spine, collision resistance from SHA-256) |
| `load_last(d)` | \(O(d)\) after \(O(1)\) path resolve | Matches lower bound to emit \(d\) records |
| \(H(\varepsilon)\) | \(O(\|\sigma\|+\|parent\|+\|H_v\|+\|git\_sha\|)\) | SHA-256 linear in input |
| disk | \(O(E)\) engrams | No in-RAM history |
| vs `git log -L` | git is \(O(\)packfile / blame\()\); this is \(O(1)\) expected by \(H_{\mathrm{node}}\) | Cost: cannot reconstruct bytes (bytes stay in git) |

WorldCommit stamp of `engrams_head` is \(O(|commit.json|)\) and is **not** claimed as part of append \(O(1)\); it is skipped when no commit exists.

## Mathematical claim (B2)

[Applied Mathematician]

For the fixture of \(\ge 20\) lease-admitted durable applies:

\[
\#\{\text{lease-admitted durable applies}\}
=\#\{\varepsilon\text{ appended at that locus}\}
\quad\land\quad
\#\{\text{refused applies that appended}\}=0
\]

Targets: `append_rate_on_admitted = 1.0`; `append_rate_on_refuse = 0.0`; mean `summary_tokens` \(\le 80\) measured with `approx_cl100k_offline`; max stored `source_bytes` in an engram \(= 0\).

No closed-form proof that every possible summary is \(\le 80\); the generator emits three STREAM lines and `clamp_summary` is a hard cap. Measurement on the B2 fixture (\(n=20\), kind=`parameterized_query`, target=`RawSQLExecution`, path=`crates/fixture_{i}.rs`) with `approx_cl100k_offline`: mean \(=16.0\), min \(=16\), max \(=16\) (all \(\le 80\)).

WorldCommit load of pre-4002 artifacts: parse success \(= 100\%\) on a checked-in old `commit.json` (field stripped) and on persist-without-field (skip_serializing).

## Gates

| Gate | Claim | How measured |
|------|-------|----------------|
| A1 | append → `load_last(d=8)` bit-identical | unit |
| A2 | \(\varepsilon_2.parent=H(\varepsilon_1)\); mismatch refuses load | unit |
| A3 | dry_run → engram count unchanged | unit + surgery |
| A4 | empty_lease_set / out-of-lease → refuse ∧ count unchanged | unit + surgery |
| A5 | cross-tenant write → refuse ∧ leakage \(=0\) | unit |
| A6 | missing ledger dir → empty honesty, not panic | unit |
| A7 | corrupt JSON → structured refuse | unit |
| A8 | summary \(>80\) → `truncated`; stored \(\le 80\) | unit |
| A9 | old WorldCommit without `engrams_head` still loads | unit |
| A10 | two agents, disjoint loci → independent chains | unit |
| A11 | same \(H_{\mathrm{node}}\) two seqs → monotonic | unit |
| A12 | `node_id` disambiguation: shared structural hash ↛ shared chain | unit |
| B2 | admitted \(\Leftrightarrow\) one \(\varepsilon\); refuse \(\Rightarrow\) 0; mean tokens \(\le 80\) | fixture \(n=20\) |

## Live reconfirm (private-plane)

`world_id` / `session_id` = `world-4002-ledger`. Private-plane land (`budget_tokens=8000`) → roam a source FILE → evolve `never_reland`. Do **not** claim a live 8-agent swarm.

Recorded 2026-08-28T11:50:16Z (workspace tip `7c424510777f4c11e1ef060b09c53cb9ef44b180`):

| Step | Result |
|------|--------|
| land | `ok`; `LAND_tokens=1712`; `LAND_base=1716`; `clamped=false`; `context_loss=false`; `world_commit_written=true`; `H(S)=f87dd49f…99a7a` |
| roam | `ok` on `crates/symbotree-daemon/src/world_commit.rs` (ticket-allowed). `engram_ledger.rs` was a **session-cache miss** (`allowlist=[.symbotree/**,artifacts/**]`); not a new mode. `horizon_tokens=1376`; `clamped=false`; `context_loss=false`; `H(S)=046b1a11…a8af7` |
| evolve | `ok`; `never_reland=true`; `added=0`; `clamped=false`; `context_loss=false`; `world_commit_written=true`; `H(S)` unchanged |

Honesty: `mcp_tools_new=0`; `cal_gate.passed=true` (`expected_hash=57319b315ba20d4fe6f2178dae4e0cbab68f4ce60e3ae92dbd416dc23de5a740`); maturity sha256 `5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2` unchanged (`maturity_fs_mutated=false`); sticky `e4_fs_stitch=absent_single_host_poc`.

## Non-goals (honored)

New MCP tool / `pack_context` mode; schema fork; PEG / replay / team compiler; whole-repo pack; L5 auto-merge; maturity overwrite; `SYMBOTREE_ALLOW_TOOLS=all` on a public endpoint; roam engram envelope (skipped).

## Defect escape named

Apply path that sets `applied=1` without bytes — honesty already exists; we **do not append** on that lie (`engram_not_durable`).

## Falsifiers

- New MCP tool or `mode=engram`
- Schema id forked; old `commit.json` cannot load
- dry_run or lease-refuse still writes \(\varepsilon\)
- PEG / replay / team compiler shipped in this PR
- Whole-repo pack or omniscience claim
- Fixture-only live swarm claim
- 4001 estimator tests red
- mean `summary_tokens` \(>80\) on the fixture
- engram stores source bytes

## Roadmap (do not execute past 4002)

- **Phase 0 (this ticket):** ledger + B2 fixture. Gate → 4003.
- **Phase 1:** WORLD-4003 quotient hot-set replay into Evict\(_B\).
- **Phase 2:** WORLD-4004 PEG.
- **Phase 3:** WORLD-4005 team Fluency.
- **End-state:** WORLD-4008 fleet gate — **not** this PR.

**End-state of 4002 achieved if:** B2 fixture rates are 1.0 / 0.0; mean tokens \(\le 80\); source_bytes \(=0\); WorldCommit v1 still loads; `mcp_tools_new=0`; catalog 4002=implemented and 4003=`next_open`.

**Not achieved if:** any falsifier above fires.

## Next

**WORLD-4003** — Quotient hot set + hippocampal replay into Evict\(_B\).
