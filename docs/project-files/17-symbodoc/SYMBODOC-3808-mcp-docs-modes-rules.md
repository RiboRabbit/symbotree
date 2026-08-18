# SYMBODOC-3808 | MCP docs modes + agent rules + private allowlist

**Type:** Ticket  
**Status:** Open  
**Priority:** 209  
**Depends on:** SYMBODOC-3804, SYMBODOC-3805  
**Epic:** SYMBODOC-3800

## Intent

Delivery path with **schema-Δ discipline**: reuse `comprehend`/`edit` (D16). Do not add three mode names. Private allowlist only.

## Build

- `comprehend` + `focus=docs:<corpus_id>` (or paths to MD/OpenAPI)
- `edit` = cite: `hash=H_claim`, `node_id=claim_id` (1803 dual)
- Query neighborhood: **`roam`** (Approx-PPR, \(k=4..6\)). **Do not** call
  `land` / `quest` / `travel` for a docs task: those floors are 3600 / Travel\(B\le0.05\);
  docs \(B=240\) is refused or the wrong primitive (LIVE-0004).
- Verify: `focus=docs:verify` or a boolean that does **not** require a new enum
- Fallback: **one** enum value `docs` only if focus is ignored (schema-Δ still \(\le 80\))
- Docs schema prefix \(\le 400\) tokens (`symbodoc-claim-schema-v1`); never emit STREAM-304 1941 for docs
- Docs agent rules \(\le 500\) tokens
- Clamp-Aware Batch using **measured** body
- Session working-set \(\delta\le 0.20\)
- Allowlist: private/`autonomy` only; **prove** `autonomy-edge` byte-stable
- Prompt pack + ratchet note

## Math claim

Tool schema is sent every request. Measured packed billed 245992 over 24 requests. \(\Delta=180\) tokens ⇒ \(+4320\) billed **even on code-only sessions**. Cap \(\Delta\le 80\) (\(\le 1920\) billed) or 0 new enums.

Docs prefix \(S\le 400\) + body \(\sim 232\) ⇒ one-shot \(N=1850\) prefers pack (derived).

## Metrics / acceptance

| Metric | Target |
|--------|-------:|
| Edge allowlist diff | empty |
| `mcp_tools_new` | \(0\) |
| Tool-schema token \(\Delta\) vs main | \(\le 80\) |
| Docs `schema_prefix` tokens | \(\le 400\) |
| Docs rules tokens | \(\le 500\) |
| Cite via `edit` ambiguity refuse | \(1.0\) |
| Warm p95 query \(\lvert C_q\rvert\le 80\) | \(\le 80\,\mathrm{ms}\) |
| Smoke: private plane | pass |

## Gate to 3809

MCP smoke green; rules + prompt pack merged; edge fingerprint unchanged.
