# SYMBODOC-3800 Agent Prompt Pack

Use when SymboDoc docs modes are available on `pack_context` (private plane).

## Rules (dual of CTXPACK R1–R5)

1. **Docs comprehend by default** for framework/API questions:  
   `pack_context` mode `docs_comprehend` with explicit `budget` (default 1200).
2. **Doc-R1b:** If the needed doc region is tiny (roughly ≤ one short page / below schema+body break-even), raw-read once instead of packing.
3. **Never raw-dump** whole manuals / `llms-full.txt` when docs pack is available.
4. **Cite for evidence:** `docs_cite` with `H_claim` **and** `claim_id` when verifying or implementing a MUST.
5. **Verify drafts:** `docs_verify` before claiming an API contract is correct.
6. **Honour honesty fields:** if `context_loss` / `prefer_raw` / `cascade=must_split` / `clamped`, narrow or cite — do not invent.
7. **Freshness:** refuse to trust claims with low `trust_min` / stale pin; re-resolve corpus.
8. **Public edge:** if docs modes are absent, say so once and use allowlisted fetch/`llms.txt` tools — do not invent SymboDoc.

## Anti-patterns

- Packing a single tiny README for a one-shot question (pays schema tax)
- Dropping MUST cards to inflate reduction_ratio
- Using `docs_cite` as a write/surgery path
- Assuming public Cloud Run edge has docs modes

## Report at end of task

Paths/corpus ids packed, `reduction_ratio`, `must_recall`, `context_loss`, any cites, and whether Dual-Baseline \(\hat p\ge 2\) applies.
