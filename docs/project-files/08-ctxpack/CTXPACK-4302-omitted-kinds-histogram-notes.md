# CTXPACK-4302 | omitted_kinds_histogram

**Status:** chartered (pending)  
**Epic:** CTXPACK-4300  
**Catechism name:** `omitted_kinds_histogram` (Set 1 §469–§473)  
**Park id:** PARK-S1-1  
**mcp_tools_new:** 0

## Aim

Dropped nodes become visible as a **bounded** histogram: top-5 Tree-sitter **kinds** + `other_count` + cutoff/schema. Never CVE / smell / vulnerability names.

## Mechanism (Council)

Count omitted kinds at STREAM threshold time; emit `[{kind, n} × 5, other_n]`. Bound the map. CI red if a security-name token appears.

## Soak (charter)

Unit: bound ≤ 5 + other; empty-silent; inverted “security name in kind slot” goes red.  
Hang-off: 4201 parse_count==1; no STREAM math rewrite.

## Next

Do not implement in the 4301 PR. Upgrade = Ponytail after 4301 fire-rate exists.
