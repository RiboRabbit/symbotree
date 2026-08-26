# SYMBODOC-3900 | Cite-span honesty + pack-reply journal

**Type:** Epic (post–SYMBODOC-3800 / post–CTXPACK-1800)  
**Status:** Complete (`gate_pass=true`; \(r=17\); `next_open(49)=None`)  
**Owner role:** Principal Architect  
**Phase:** 49  
**Depends on:** SYMBODOC-3800 Complete (3810 `gate_pass=true`; `next_open(48)=None`); CTXPACK-1803 edit-ambiguity; CACHE-203 secret masking; WORLD-3305 `since=H(S)` evolve; SYMBODOC-3811 iso-vocab / land+docs refuse  
**Outcomes:** Docs cite evidence is **claim-bounded** (wide cites clamp or refuse honestly). Successful `pack_context` replies are **rewindable** for the last 8 turns without colliding with world/docs Merkle `since`. No new MCP tool. No new mode enum.

> **Scope sentinel:** This epic adds a **cite-path span-ratio cap** and a
> **session-local pack-reply ring**. It does **not** reopen SYMBODOC-3800 /
> recook 3809 or 3810 \(\rho\), does **not** change osmotic \(|C_q|\le 80\)
> claim-count caps, does **not** widen public Cloud Run `autonomy-edge`,
> does **not** set `SYMBOTREE_ALLOW_TOOLS=all`, does **not** add MCP tools
> or mode enum values, does **not** implement B1 auto-doc-patch, B3 Evict_B
> co-occurrence, LangGraph Vite preview, SMT, or Shannon-entropy \(H(S)\).
> \(H(S)\) remains the Merkle horizon digest.

> **Product authorization:** SYMBODOC-3810 close said “Do not start Phase 49
> **in this PR**.” Architect + product now authorize Phase 49 as a successor
> honesty ratchet. Phase 48 stays `next_open(48)=None`.

---

## 1. Assumptions (explicit)

1. Feature D (span-ratio cap) and feature C (ring of 8) are the **only** in-scope ships. Claude’s B1/B3 and the Lovable/preview loop stay parked.
2. Claude’s first D spec assumed `focus=docs:` comprehend expands claim → AST code span. **That is false.** Comprehend/roam/evolve docs pack **claim markers**; neighborhood cap is **claim count**. Raw evidence bytes leave the daemon only on `pack_docs_cite` (`mode=edit` + `focus=docs:` + `hash`=\(H_{claim}\)).
3. Current cite order is `cite_bytes` → `secret_guard`. Clamp must insert **between** those two so CACHE-203 stays last.
4. `land` / `quest` / `travel` + docs already refuse `docs_forbidden_primitive` in `dispatch_docs` **before** cite. Clamp must not run on that path.
5. World `since` is Merkle \(H(S)\) hex. Docs `since` is the docs working-set digest. A third cursor (`since=turn:N`) is required; reusing roam(`since=H(S)`) is a collision.
6. Tool-schema \(\Delta\le 80\) (D16 / I8) bills **tool schema**, not reply honesty fields. Adding JSON fields on a cite/rewind reply is allowed.
7. \(r\) is **unmeasured** until SYMBODOC-3901 runs the fixture script. Do not invent a magic ratio.

---

## 2. Verdict (architecture)

**[Systems Architect]** Two isolated controls on the existing `pack_context` surface. D is a **single-function clamp** in `pack_docs_cite`. C is a **session-scoped FIFO** keyed by `(session_id, turn_seq)` with a `since=turn:N` intercept **before** world roam in `pack_context`. Failure isolation: D cannot enqueue heal; C rewind is read-only and must not increment turn or feed Evict_B / surgery.

**[Senior Developer]** The 3am bug is silent collision: an agent passes `since=1` or a short hex and hits world roam instead of the ring. Intercept rule: `turn:<digits>` **or** an all-digit token whose integer value is \(\le 10^6\) (too short to be an \(H(S)\) hex). Out of window → `ok=false`, never a silent miss.

**[Out-of-the-Box]** The constraint (8-slot working set) **is** the feature. Do not persist the ring. Death-with-session is catastrophic-forgetting by design — that is what keeps it off ClaimCache / Merkle / Evict_B.

```text
pack_context
    │
    ├─ since=turn:N ? ──► ring lookup (C)
    │                      miss → ok=false turn_journal_miss
    │                      hit + live H(S)≠stored → stale=true
    │
    ├─ focus=docs: + land|quest|travel ──► docs_forbidden_primitive
    │
    ├─ focus=docs: + edit ──► pack_docs_cite
    │         cite_bytes → span_clamp(D) → secret_guard → reply
    │
    └─ else ──► existing comprehend/edit/land/roam/evolve/…
              on ok=true, journal body (not schema_prefix)
```

---

## 3. Mathematical claims (epic-level)

Let \(c=\mathrm{count}(\mathrm{pred})\) (claim tokens), \(e=\mathrm{count}(\mathrm{cite\_bytes})\) (available evidence tokens), \(a\) the token count of the **minimal UTF-8-safe anchor** (the evidence span, or one token if the span itself is empty). Tokenizer = `ApproxCl100kTokenizer`.

1. **Clamp budget.** \(B=r\cdot c\). Policy:
   - \(e\le B\) → return full cite, `span_clamped=false`.
   - \(a\le B<e\) → truncate to \(B\) tokens, **anchor-centered**, UTF-8 safe; `span_clamped=true`.
   - \(a>B\) → `ok=false`, `refuse_code=docs_span_unrecoverable`. Not heal-queued.

2. **Ratio pin.** \(r=\lceil Q_{0.95}(\{e_i/c_i:c_i>0\})\rceil\) on the frozen `samples/symbodoc/` corpus (openapi-only, md-only, mixed-conflict). A committed test re-derives \(Q_{0.95}\) and asserts the pinned constant \(\ge\) that quantile (never a silent tighten).

   **[Applied Mathematician]** \(Q_{0.95}\) is a **robustness** choice (tolerate a 5% tail of legitimately wide cites), not an information-theoretic optimum. No closed form for “best \(r\)” exists without a loss on false-clamp vs token waste. We substitute the empirical quantile with a **held-out kill**: legit full-span recall on fixtures not used to fit \(r\) must stay \(\ge 0.95\).

3. **Ring occupancy.** Capacity \(K=8\). After \(T\) successful (`ok=true`) packs, stored set is \(\{T-K+1,\ldots,T\}\) for \(T\ge K\), else \(\{1,\ldots,T\}\).  
   After \(T=9\): turn 1 **absent**, turns \(2..9\) **present**.  
   **[Algorithmic Master]** Deque push/pop \(O(1)\); lookup \(O(K)=O(1)\); space \(O(K\cdot B_{\mathrm{reply}})\). Worst case \(8\times 8000=64000\) approx_cl100k tokens of session RAM. Give up: infinite rewind, cross-session persistence, prefix caching of `schema_prefix` (forbidden — R4 / STREAM-304 immutability).

4. **Staleness.** Stored entry carries `stored_H_S`. On rewind, compare to live Merkle \(H(S)\). If unequal → `stale=true` (still return the body; do not pretend it is current). This is a **hash-equality** test, \(O(1)\) after hex decode — not a Poisson freshness model (that stays 3806).

5. **Working-memory mapping (mechanism, not flavor).**  
   **[Cognitive Neuroscientist]** Capacity limit \(\approx 7\pm 2\) (Miller) → pin \(K=8\). No consolidation: the ring is **not** written to ClaimCache / world Merkle (those are long-term).  
   **[AI/ML Specialist]** This is **not** a replay buffer and does **not** assign credit into Evict_B. Rewind is inference-only recall.

---

## 4. Ticket plan

| ID | Title | Priority | Status | Intent |
|----|--------|----------|--------|--------|
| **SYMBODOC-3901** | ADR + measure \(r\) + `since=turn:N` contract | 213 | Accepted | Freeze D19–D28; pin \(r=17\); **no daemon rewrite** |
| **SYMBODOC-3902** | Span-ratio clamp on `pack_docs_cite` | 214 | Implemented | Feature D; clamp then mask |
| **SYMBODOC-3903** | Pack-reply ring of 8 | 215 | Implemented | Feature C; `since=turn:N` intercept |
| **SYMBODOC-3904** | Edge suite + PoA close | 216 | Implemented | Cross-ticket falsifiers; `next_open(49)=None` |

**Dependency DAG**

```text
SYMBODOC-3800 Complete (next_open(48)=None)
        │
        ▼
Architect / product ask → open phase 49
        │
        ▼
SYMBODOC-3901 (ADR + measure r; no rewrite)
        │
        ├─► SYMBODOC-3902 (D clamp) ─┐
        │                            ├─► SYMBODOC-3904 (PoA)
        └─► SYMBODOC-3903 (C ring)  ─┘
              (3903 may start after 3901; must not land before
               3902’s refuse_code exists if rewind cites a clamped body)
```

3903 may be implemented after 3902 in the same PR series; catalog `depends_on` is `3901` for both, and 3904 depends on both.

---

## 5. Invariants (must remain intact)

1. **C1** `mcp_tools_new=0`; 17 tools; 9-value mode enum.
2. **C2** Public `autonomy-edge` / `allowlist.rs` byte-stable vs `origin/main`.
3. **C3** CACHE-203 `secret_guard` is the **last** transform on cite bytes.
4. **C4** `docs_cite` never writes source; `surgery=false`.
5. **C5** `land`/`quest`/`travel` + docs → `docs_forbidden_primitive` **before** clamp.
6. **C6** Mixed extra docs \(S=0\) (`mixed_code_then_docs_iso_vocab_extra_prefix_s_is_zero`).
7. **C7** 3809 JSON and 3810 PoA JSON are immutable.
8. **C8** `since=H(S)` world/docs evolve/roam semantics unchanged.
9. **C9** STREAM-304 `schema_prefix` is never stored in the ring.
10. **C10** Span-unrecoverable refuse is **not** ingested to the heal queue.

---

## 6. Out of scope (parked, not catalogued)

| Parked | Why not this epic |
|--------|-------------------|
| B1 auto-doc-patch | Writes docs; D12 / C4 forbid docs surgery |
| B3 Evict_B co-occurrence | Rank/evict math; needs its own before-state |
| LangGraph Vite preview | Product subgraph; greenfield is `emit_empty_module` today |
| Public-edge sim | Security epic; R7 |
| Shannon entropy as \(H(S)\) | \(H(S)\) is Merkle; do not overload the symbol |
| New MCP tools / modes | D16 / C1 |
| SMT / MiniLM NLI | P11 frozen |
| Reopening Cheeger/Ising | D10 / 3807 default OFF |

---

## 7. Success definition (falsifiable)

**Achieved** when SYMBODOC-3904 commits evidence with all of:

| Metric | Target | Method |
|--------|-------:|--------|
| \(r\) pinned | \(=\lceil Q_{0.95}\rceil\) on fit corpus | 3901 script + re-derive test |
| Held-out legit cite unclamped | recall \(\ge 0.95\) | 3902 / 3904 |
| Wide-cite `span_clamped` | \(=1.0\) on constructed \(e>r c\) | 3902 |
| Secret survives clamp | mask still present | 3902 (CACHE-203 after clamp) |
| Extra docs \(S\) | \(=0\) on mixed iso-vocab | existing 3811 test |
| land+docs refuse | before clamp (no honesty fields) | 3902 |
| Ring window after \(T=9\) | turn 1 miss; 2..9 hit | 3903 |
| Out-of-window | `ok=false`, not silent | 3903 |
| Stale rewind | `stale=true` iff live \(H(S)\neq\) stored | 3903 |
| `mcp_tools_new` | \(0\) | `mcp.rs` 17 / 9-value |
| Tool-schema \(\Delta\) | \(\le 80\) | existing vs-main test |
| 3809 / 3810 JSON | byte-stable | diff gate |
| `next_open(49)` | `None` | catalog |
| `next_open(48)` | `None` | catalog |

**Not achieved** if \(\rho\) is recooked, if clamp runs before `secret_guard`, if `since=turn:N` falls through to world roam, if `schema_prefix` is journaled, or if a new MCP tool/mode appears.

---

## 8. Stress-test (epic)

1. **Analogy break:** Miller \(7\pm 2\) does not prove \(K=8\). If a 20-turn debug session needs turn 1, the ring **correctly** refuses. A simpler “keep last body only” (\(K=1\)) would beat \(K=8\) on RAM and still catch the “what did I just pack?” case; we keep \(K=8\) because the stated acceptance is the 1..=9 window.
2. **Scales badly:** Journaling 8000-token land replies \(\times 8\) on a multi-agent sticky host. Mitigate: store bodies already clamp-bounded; session-scoped; die with session. Do not put the ring on disk.
3. **Simpler wins:** A `budget_tokens` cap on cite (already have dispatch clamp at 8000) would stop mega-cites **without** \(r\). We still want \(r\cdot c\) because a 12-token claim citing a 7000-token file is “legal” under the 8000 clamp and still wastes the turn. D is the **claim-relative** cap; the platform clamp stays the **absolute** cap.

---

## 9. References

- Closed parent: `SYMBODOC-3800-documentation-claim-packing-epic.md`
- Cite site: `crates/symbotree-daemon/src/symbodoc.rs` `pack_docs_cite` (node `pack_docs_cite` / \(H_{node}\) `b81a4651…`)
- Claim IR: `crates/symbotree-decoder/src/symbodoc/claim.rs` `cite_bytes`, `Claim.pred`
- Dispatch clamp / secret: `crates/symbotree-daemon/src/platform.rs` `secret_guard`, `pack_context`
- Catalog: `agents/tickets.yaml` phase 49
