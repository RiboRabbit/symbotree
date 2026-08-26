# SYMBODOC-3904 | Edge suite + PoA close (Phase 49)

**Type:** Ticket  
**Status:** Implemented (`gate_pass=true`; `next_open(49)=None`)  
**Priority:** 216  
**Depends on:** SYMBODOC-3902, SYMBODOC-3903  
**Epic:** SYMBODOC-3900  
**Does not:** recook 3809/3810; implement parked B1/B3/preview; claim session \(\rho\).

## Intent

Falsifiable closeout of SYMBODOC-3900. Pattern after SYMBODOC-3810 / AGENT-3714: named tests + committed evidence JSON + catalog `next_open(49)=None`. Live MCP smokes are optional and are **not** a \(\rho\) number. Post-redeploy matrix: [`SYMBODOC-3904-live-mcp-evidence.json`](./SYMBODOC-3904-live-mcp-evidence.json) (`live_proven_post_redeploy`; tinf n1 `32938269248`).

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

## Live post-redeploy (2026-08-26T06:54:19Z)

PR #303 merged to `main` (`9c49c2d`). Private-plane MCP redeployed via tinf `n1` [run 32938269248](https://github.com/RiboRabbit/tinf/actions/runs/32938269248). Live `pack_context` against `symbotree-private-plane` (`fs_identity=session`, `bytes_source=plane_checkout`, `plane_tip_git_sha=9c49c2d`). Public Cloud Run `autonomy-edge` untouched. This is **not** Dual-Baseline \(\rho\).

| Case | Surface | Observed |
|------|---------|----------|
| Holdout cite | live MCP `edit` + `docs:mixed-conflict` `POST /items` | `span_clamped=false`, `returned=available=2`, `r=17`, `B=51`, `node_id=1` |
| md-only cite | live MCP `edit` `h1:Orders guide` | `e=65`, `B=68`, `span_clamped=false` (correct: \(e\le B\)) |
| land / quest / travel + docs | live MCP | `ok=false` `docs_forbidden_primitive`; no clamp fields; `*_invoked=false` |
| `since=turn:1` / `turn:2` / digit `1` | live MCP journal | `turn_journal_hit=true`; no `schema_prefix` key |
| `since=turn:999999` | live MCP journal | `ok=false` `turn_journal_miss`; `empty_delta=false` |
| 64-char hex `since` | live MCP roam / evolve | roam `ok=true`; evolve empty Δ `stream_tokens=0` `patch=[]` |
| mixed code→docs | live MCP | `iso_vocab=true`, `docs_prefix_s=0` |
| heal queue | `list_heal_queue` | `item_count=0` |

Constructed \(e>rc\) was **not** staged live (session FS cannot write a fixture without a 18th tool). Unit tests remain the constructed wide-cite proof. Do not invent `span_clamped=true` on live fixtures.
