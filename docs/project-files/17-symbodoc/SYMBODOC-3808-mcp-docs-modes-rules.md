# SYMBODOC-3808 | MCP docs modes + agent rules + private allowlist

**Type:** Ticket  
**Status:** Open  
**Priority:** 209  
**Depends on:** SYMBODOC-3804, SYMBODOC-3805  
**Epic:** SYMBODOC-3800

## Intent

Delivery path: wire `docs_comprehend` / `docs_cite` / `docs_verify` into `pack_context`, agent rules dual of R1–R5, private allowlist only.

## Build

- Mode handlers in daemon dispatch; reuse response budget clamp
- Ambiguity refuse for `docs_cite` (echo candidates + require `claim_id`)
- Clamp-Aware Batch: max streams \(\lfloor(8000-S)/\mathrm{body}\rfloor\)
- Session working-set projection optional (TV cap \(0.15\))
- `.cursor/rules` addition or section: Doc-R1b, never raw-dump when docs pack available, cite for evidence
- Prompt pack: `SYMBODOC-3800-agent-prompt-pack.md`
- Allowlist: private/`autonomy` only; **prove** `autonomy-edge` byte-stable

## Complexity

- Dispatch overhead \(O(1)\) beyond pack  
- Schema prefix once per session (existing CTXPACK-1804 scoping)

## Math claim

With body \(1274\), \(S=1941\): max unclamped streams \(=\lfloor(8000-1941)/1274\rfloor=4\). Fifth stream must split or raise threshold.

## Metrics / acceptance

| Metric | Target |
|--------|-------:|
| Edge allowlist diff | empty |
| `mcp_tools_new` | \(0\) (modes only) |
| Cite ambiguity refuse | \(1.0\) |
| Warm p95 docs_comprehend | \(\le 200\,\mathrm{ms}\) |
| Smoke: private plane list+call | pass |

## Gate to 3809

MCP smoke green; rules + prompt pack merged; edge fingerprint unchanged.
