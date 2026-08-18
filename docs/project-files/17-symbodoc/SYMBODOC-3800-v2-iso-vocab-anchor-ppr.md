# SYMBODOC v2 — In-tree mechanisms, novel composition, math ledger

**Status:** `live_proven_post_redeploy` (SYMBODOC-3811; N1, N3–N7 on the 3808 docs path; live matrix in `SYMBODOC-3811-live-mcp-evidence.json`)  
**Read method:** `pack_context` comprehend on live private-plane (this session)  
**Does not exist today:** docs packing. **Does exist:** STREAM rank, anchors, encode_dense, session accounting, roam PPR, evolve `H(S)`.  
**This note:** compose those into **new** SymboDoc controls with proofs. Not Context7, not RAG, not a second MCP tool.

---

## 0. What `pack_context` actually showed (MEASURED this session)

| Call | Paths | `raw_tokens` | `stream_tokens` | `reduction_ratio` | `context_loss` | Prefix |
|------|-------|-------------:|----------------:|------------------:|:--------------:|--------|
| 1 | core + encode + serialize + session_accounting | 18428 | 632 | **0.9657** | false | `schema_emitted: true` (1941-class STREAM prefix) |
| 2 | rank.rs + anchor.rs | 18921 | 447 | **0.9764** | false | `schema_ref: symbotree-stream-schema-v1` only |

Call 2 did **not** re-send the prefix (R4). That is the prompt-cache contract the schema text states: key = sha256(static_prefix); **mutating one cache line busts the cloud prefix cache**.

Packed structure that matters for SymboDoc:

- `Language::from_path` — no Markdown (docs still `Unknown`)
- `encode_dense` / `decode_dense` — **transport**; LLM sees compact text (`EX20`)
- `rank_symbol_stream` + `percentile_cutoff` + **`threshold_floor`** (tiny streams skip percentile)
- `SemanticAnchorSet` + test **`semantic_anchor_survives_99_percent_truncation`**
- `force_keep_ex05_control_flow` — keep control-flow under retained funcs
- PageRank damping **0.85** (STREAM-302 default in prefix `EX17`)
- `session_economics`: first-turn premium, short-session arm, **worst-case delivery channel** billing
- World stack (tool schema, not re-packed here): `roam` Approx-PPR, `evolve` patch + Merkle `H(S)`, `Evict_B`

v1 ratchet (tiny 400-token **docs** prefix, 12-token cards, δ=0.20) stays. v2 **does not replace** v1; it stops v1 from fighting the **already-paid** STREAM prefix and the **already-written** rank/anchor/evolve path.

---

## 1. Novel solutions (none shipped for docs)

### N1 — Adaptive iso-vocab prefix controller

**Idea (non-existent):** Do **not** always emit `symbodoc-claim-schema-v1`. If this `session_id` already emitted STREAM-304, map claims onto **existing** IntentOps (`func`/`param`/`anchor`/`decl`). If the session is docs-first, keep v1’s \(S\le 400\).

**Why not always iso-vocab:** 12-turn prefix cost with \(S=1941\) and 90% cache discount on later turns:

\[
C_{\mathrm{prefix}}(S,T)=S+(T-1)S(1-0.9)
\]

| Dialect | \(C_{\mathrm{prefix}}(S,12)\) |
|---------|-------------------------------:|
| v1 tiny \(S=280\) | **588** |
| Blind iso-vocab \(S=1941\) | **4076** (loses **3488**) |

Blind iso-vocab is **worse** for docs-only. Adaptive:

\[
S_{\mathrm{eff}}=\begin{cases}
S_{\mathrm{docs}} & \text{first emit in session is docs}\\
0 & \text{STREAM prefix already emitted (iso-vocab body)}
\end{cases}
\]

**Metric:** extra prefix tokens on mixed code→docs jobs = **0** (saves v1’s 280). Docs-only still 588 over 12 turns.  
**Proof sketch:** R4 already keys prefix on `session_id`. Controller is \(O(1)\) flag `schema_emitted`.  
**Cap:** iso-vocab mapping table frozen; **never edit STREAM prefix** (`CACHE_LINE_068`).

---

### N3 — MUST ≡ STREAM-303 Semantic Anchor

**Idea:** When claims pass through `rank_symbol_stream` (shared path), tag MUST as `anchor` so percentile **cannot** drop them.

**MEASURED in-tree:** `semantic_anchor_survives_99_percent_truncation`; prefix `EX15`: context_loss = missing anchors or total loss of func/control-flow.

**Worst-case without anchors:** if 18 MUST among 430 claims were i.i.d. in PageRank order, threshold 80 keeps the top 20%:

\[
\mathbb{E}[\mathrm{Recall}_{\mathrm{MUST}}]=(1-0.80)=0.20
\]

Osmotic pack (v0/v1) already keeps MUST first **if the packer is osmotic**. N3 is required **iff** docs reuse `rank_symbol_stream` (one code path — Systems Architect). Then:

\[
\Pr[\text{drop MUST}\mid \text{anchor},\ \mathrm{thr}\le 99]=0
\]

until they fail budget \(B\) → existing `context_loss` / refuse (C7).

**Metric:** MUST recall **1.0** at thr=80 and thr=99 on the shared rank path; suite analogue of the 99% truncation test.

---

### N4 — Query neighborhood = Approx-PPR (`roam`), not a new graph lib

**Idea:** \(C_q\) from **personalized PageRank** with restart \(\alpha=1-d=0.15\) (damping **0.85** measured default), focus = OpenAPI operation / heading node. World `roam` already does Approx-PPR under residual \(B\).

Mean walk length \(1/\alpha\approx 6.67\) hops — API “auth → header → error” chains fit without dumping the corpus.

**Complexity:** same class as roam (Approx-PPR); not UG-hard Cheeger as the default. Cheeger stays 3807 opt-in.

**Metric:** \(\lvert C_q\rvert\le 80\) with MUST-in-\(C_q\) recall \(\ge 0.95\) vs lexical top-k on the 3809 suite; p95 \(\le 80\,\mathrm{ms}\) (v1).

---

### N5 — Docs working set = `evolve` Merkle \(\Delta\), not a flat 20% resend

**Idea:** ClaimCache digest \(H(S_{\mathrm{docs}})\). Later turns pass `since=H(S)` like WORLD-3305: **patch only, never re-land**.

v1 later-turn tokens \(\delta\cdot\mathrm{body}=0.20\times 232=46.4\).  
If the claim set is unchanged, evolve \(\Delta=\emptyset\) ⇒ envelope only (\(\approx 40\)).

12-turn reply mass (seed 232 + 11× later + cites 12×4.8, prefix separate):

| | Later/turn | 12-turn bodies+cites (no prefix) |
|--|----------:|----------------------------------:|
| v1 δ=0.20 | 46.4 | 742 |
| N5 Δ=0 after seed | 40 | **672** |

**Metric:** `evolve_docs_bytes` / seed \(\le 0.20\); **0** changed claims ⇒ body ≤ envelope. Honesty: `H(S)` echoed.

---

### N6 — EX05 force-keep for claim *neighborhood*

**Idea:** `force_keep_ex05_control_flow` keeps `if`/`return` under retained `func`. Map: retained MUST operation keeps `param` (required fields) and `if` (error branches).

**Cost:** \(\sim 8\times 3\times 4=96\) extra tokens worst-case.  
**Gain:** neighborhood recall 1.0 for attached params without a second cite.

**Metric:** param-recall under retained MUST \(\ge 0.95\); extra tokens p95 \(\le 120\).

---

### N7 — Threshold floor on tiny claim streams (CTXPACK-2003)

**Idea:** A 16-symbol query pack at thr=80 would drop **80%** if percentile ran. Tiny-stream **floor skip** already exists for code snippets.

**Metric:** query packs with \(\lvert C_q\rvert\le 32\) never percentile-drop MUST; `threshold_floor_applied` honesty (same field family as code).

---

### N8 — Dense encode for ClaimCache / RPC only

**From encode.rs:** dense binary is **transport-only**; LLM accounting stays on compact text (`EX20`, `CACHE_LINE_038`).

**Metric:** disk/RPC bytes; **session \(\rho\) unchanged** (do not claim token wins). p95 load of 5e4 claims from SQLite \(\le 50\,\mathrm{ms}\) warm (target).

---

## 2. Stacked picture vs v1

| Area | v1 | v2 add-on | Real / derived metric |
|------|----|-----------|------------------------|
| Prefix | always ≤400 docs | **Adaptive** 400 XOR 0 | Docs-only 12-turn prefix **588**; mixed extra **0** |
| MUST vs rank | osmotic only | **Anchor + floor + EX05** | Shared-path drop prob **0** at thr≤99 |
| \(C_q\) | Top-k | **Approx-PPR roam** | \(\lvert C_q\rvert\le 80\), \(1/\alpha\approx 6.67\) hops |
| Deltas | 20% resend | **evolve \(H(S)\)** | Steady later **~40** vs 46.4; 0-Δ honesty |
| Transport | JSON cards | **encode_dense** cache | Not an LLM-token win |
| Tool schema | Δ≤80 | unchanged | Live enum still 9 modes; **0 new** |
| Attention / KV | — | **v3 P9–P10** | MUST +10 dominates simplex; 16 cites occupancy **0.0039** |
| MUST overflow | osmotic | **v3 van't Hoff \(\pi=Mt/B\)** | Split at \(M=22\); \(M_{\max}=30\) at \(B=240\) |
| World primitives | comprehend/edit | **forbid land/quest/travel** | land floor 3600 ≫ docs \(B=240\) |

Live pack on the ranker itself: **97.6%** file-body reduction — evidence the shared path is the one to reuse, not fork.

v3 ledger (MCP-verified formulas + calculated gates):
[`SYMBODOC-3800-engine-physics-chemistry-v3.md`](./SYMBODOC-3800-engine-physics-chemistry-v3.md).

---

## 3. Stress-test

1. Iso-vocab without adaptive **fails** docs-only (+\(3488\) prefix over 12 turns).  
2. MUST-as-anchor without budget still needs MUST-Split (EC1).  
3. PPR with bad personalization = same as lexical; measure 3809 or don’t ship as default.  
4. OpenAPI-only: skip PPR/NLI; table IR (v1 I7) still wins.

---

## 4. Ticket

**SYMBODOC-3811** implements N1,N3–N7 as flags on 3804/3808; N8 inside 3802. Depends on 3804+3808. PoA 3810 must include: adaptive prefix branch, 99% MUST-anchor test, floor on 16-card stream, evolve `since` empty-Δ.
