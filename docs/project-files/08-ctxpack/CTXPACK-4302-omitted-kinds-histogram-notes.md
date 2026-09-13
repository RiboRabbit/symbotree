# CTXPACK-4302 | omitted_kinds_histogram

**Status:** implemented  
**Epic:** CTXPACK-4300  
**Catechism name:** `omitted_kinds_histogram` (Set 1 §469–§473)  
**Park id:** PARK-S1-1  
**mcp_tools_new:** 0

## Aim

Dropped nodes become visible as a **bounded** histogram: top-5 Tree-sitter **kinds** + `other_count` + cutoff/schema. Never CVE / smell / vulnerability names.

## Council plan (MODE 1, settled)

Assumptions: reuse 4301 session + 4205 digest; `omitted_horizon_sketch` stays digest-stable; histogram is kinds+counts; no security-name claims; public-edge stays inspect-only.

| Lens | Verdict |
|------|---------|
| Systems Architect | Honesty after keep-set. Do not reopen KERNEL-42 physics or fold histogram into the 4205 digest sketch. |
| Senior Dev | Extend `omitted_horizon_sketch` *comment* + pack-reply stamp. TLS sidecar on `rank_symbol_stream_with_asg` (same pattern as ingest reserve). No new histogram crate. |
| Algorithmic Master | Count omitted kinds O(n) over the already-built pre-retain vec; emit top-5 + `other_count`. Sort count desc, kind asc. |
| QA* | Bound ≤ 5 + other; empty-silent; inverted security-name slot goes red; unbounded map goes red. |
| Security | Kinds+counts only. No CVE/CWE/vulnerability/smell claims. No 21st ErrorId. No public-edge widen. |

## Mechanism

Count omitted Tree-sitter kinds after STREAM retain (no PageRank/threshold rewrite). Stamp `omitted_kinds_histogram` on the comprehend reply: `{kinds:[{kind,n}×≤5], other_count, cutoff, schema}`. Empty-silent when nothing was omitted.

## Soak

Unit: bound ≤ 5 + other; empty-silent; inverted “security name in kind slot” goes red.  
Hang-off: 4201 parse_count==1; 4202 pathless; 4203 nm==0; 4204 cap=20; 4205 digest / strip; 4301 shadow still does not refuse.

## Ponytail

Ceiling: in-memory kind map taken immediately after `serialize_ranked_cached`; reply is bounded. Sketch string unchanged so 4205 digest does not switch algorithm.  
Upgrade = CTXPACK-4303 session pack-reuse.

## Next

CTXPACK-4303 `session_pack_reuse` is implemented. Next: CTXPACK-4304 `would_have_raw_tokens` (chartered only).
