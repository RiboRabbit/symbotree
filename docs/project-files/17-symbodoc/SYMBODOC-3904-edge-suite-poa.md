# SYMBODOC-3904 | Edge suite + PoA close (Phase 49)

**Type:** Ticket  
**Status:** Implemented (`gate_pass=true`; `next_open(49)=None`)  
**Priority:** 216  
**Depends on:** SYMBODOC-3902, SYMBODOC-3903  
**Epic:** SYMBODOC-3900  
**Does not:** recook 3809/3810; implement parked B1/B3/preview; claim session \(\rho\).

## Intent

Falsifiable closeout of SYMBODOC-3900. Pattern after SYMBODOC-3810 / AGENT-3714: named tests + committed evidence JSON + catalog `next_open(49)=None`. Live MCP smokes are optional and are **not** a \(\rho\) number.

## Build

- Cross-ticket suite (or extend `symbodoc_edge_cases.rs` + a new `pack_reply_journal.rs`) covering epic §7 table
- Evidence: `docs/project-files/17-symbodoc/SYMBODOC-3904-endstate-poa-evidence.json`
- Catalog: 3901=`accepted`, 3902..3904=`implemented`, epic 3900 Complete
- LangGraph: `next_open(49) is None`; `next_open(48) is None`

## QA matrix

| Layer | Coverage |
|-------|----------|
| Unit | \(r\) re-derive; UTF-8 truncate; ring FIFO occupancy; since-token parser |
| Integration | cite→clamp→mask; land+docs refuse first; mixed iso-vocab \(S=0\); hex `since` still roam |
| E2E | 9 successful packs then window assert |
| Chaos | rewind during concurrent evolve (\(H(S)\) flip → stale, not miss) |
| Adversarial | `since=000…` hex vs `since=1`; secret in clamped cite; heal queue empty on unrecoverable |

## Metrics / acceptance

Epic §7 table, all rows. `gate_pass=true` only if every row is cited to a committed test or diff.

## Falsifiers (close would fail)

\(\rho\) advertised; 3809/3810 JSON rewritten; public edge widened; new MCP tool/mode; clamp-before-mask; ring stores prefix; `next_open(48)` reopened.

## Catalog

On `gate_pass=true`: epic SYMBODOC-3900 Complete; `next_open(49)=None`. Do not start Phase 50 in the close PR unless a named product ask opens it.
