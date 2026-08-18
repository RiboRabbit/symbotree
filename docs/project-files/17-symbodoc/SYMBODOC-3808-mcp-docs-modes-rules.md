# SYMBODOC-3808 | MCP docs modes + agent rules + private allowlist

**Type:** Ticket  
**Status:** Implemented  
**Priority:** 209  
**Depends on:** SYMBODOC-3804, SYMBODOC-3805  
**Epic:** SYMBODOC-3800  
**Gate to 3806:** met (MCP docs path green; `mcp_tools_new=0`; allowlist byte-stable). Prefer next_open=3806 (webhook-first freshness) before 3809 ρ.

## Intent

Delivery path with **schema-Δ discipline**: reuse `comprehend`/`edit` (D16). Do not add three mode names. Private allowlist only.

## Build

- `comprehend` + `focus=docs:<corpus_id>` (or paths to MD/OpenAPI)
- `edit` = cite: `hash=H_claim`, `node_id=claim_id` (1803 dual)
- Query neighborhood: **`roam`** uses 3804 `query_neighborhood` this turn
  (`ppr_wired=false` stub; Approx-PPR remains 3811). **Do not** call
  `land` / `quest` / `travel` for a docs task (LIVE-0004).
- Verify: `focus=docs:verify` (Hess quarantine stamp; no new enum)
- Fallback enum `docs`: **not taken** (focus parse enough; Δ≪80)
- Docs schema prefix `symbodoc-claim-schema-v1` (\(S=271\le 400\)); never STREAM 1941
- Docs agent rules \(473\le 500\) tokens
- Allowlist: private/`autonomy` only; `autonomy-edge` `git diff` empty

## Math claim

Tool schema is resent every request. Cap \(\Delta\le 80\). Measured focus-sentence
\(\Delta=26\) `approx_cl100k` vs main (strip-ADDED reconstruction). Mode enum
unchanged (9 values). Docs prefix \(S=271\le 400\) + body \(\sim 232\) ⇒ one-shot
\(N=1850\) prefers pack (Doc-R1b, derived).

## Metrics / acceptance (measured)

| Metric | Target | Result |
|--------|-------:|--------|
| Edge allowlist diff | empty | empty vs main |
| `mcp_tools_new` | \(0\) | catalog=17; mode enum=9 |
| Tool-schema token \(\Delta\) vs main | \(\le 80\) | **26** |
| Docs `schema_prefix` tokens | \(\le 400\) | **271** |
| Docs rules tokens | \(\le 500\) | **473** |
| Cite via `edit` ambiguity refuse | \(1.0\) | PASS (`cite_ambiguous`) |
| Warm \(\lvert C_q\rvert\le 80\) | \(\le 80\) | PASS (CI clock skip) |
| openapi-only MUST markers | \(\ge 1\) | PASS |
| land/quest/travel on docs | refuse | PASS (`docs_forbidden_primitive`) |
| prefer_raw / cascade echoed | present | PASS |

## Implementation (3808)

`crates/symbotree-daemon/src/symbodoc.rs` + dispatch hook in `platform::pack_context`.
No STREAM prefix edits. Cite ≠ surgery. Hess via `docs_pack_gated`.

## Gate to 3809

MCP smoke + rules merged + edge fingerprint unchanged. **next_open=3806** first
(3809 cannot honestly claim stale-MUST≤0.01 without webhooks).
