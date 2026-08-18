# SYMBODOC-3800 Agent Prompt Pack

Use when SymboDoc docs modes are available on `pack_context` (private plane).

## Rules (dual of CTXPACK R1–R5)

1. **Docs comprehend by default** for framework/API questions:  
   `pack_context` `mode=comprehend` with `focus=docs:<corpus>` (or OpenAPI/MD paths), `budget` default **240** for a task slice.
2. **Doc-R1b:** Prefer pack when \(N > S+\mathrm{body}\) using the **docs** prefix (target \(S\le 400\)), not the 1941 STREAM prefix.
3. **Never raw-dump** whole manuals / `llms-full.txt` when docs pack is available.
4. **Cite for evidence:** `mode=edit` with `hash=H_claim` **and** `node_id` (claim id).
5. **Verify drafts** (`focus=docs:verify`) before claiming an API contract is correct.
6. **Honour honesty fields:** `context_loss` / `prefer_raw` / `cascade=must_split` / `clamped` / `delta` / `reseed`.
7. **Freshness:** refuse low `trust_min` / stale pin.
8. **Keep cards tiny.** If a card is a paragraph, the packer is wrong — ask for compact markers.
9. **Public edge:** if docs pack is absent, say so once — do not invent SymboDoc.
10. **No new tools/modes.** `mcp_tools_new=0`. Never invent `docs_comprehend` / `docs_cite` / `docs_verify`. land/quest/travel are forbidden on docs tasks (LIVE-0004).

## Anti-patterns

- Packing a single tiny README for a one-shot question (pays schema tax)
- Dropping MUST cards to inflate reduction_ratio
- Using `docs_cite` as a write/surgery path
- Assuming public Cloud Run edge has docs modes

## Report at end of task

Paths/corpus ids packed, `reduction_ratio`, `must_recall`, `context_loss`, any cites, and whether Dual-Baseline \(\hat p\ge 2\) applies.
