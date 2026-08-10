# Andom — Symbotree build demo

**Andom** is a tiny attention-budget mood ledger used to demonstrate how
Symbotree tackles a real coding problem end-to-end: navigate → comprehend →
locate → surgically heal → verify — without trusting an LLM to emit raw syntax.

## Illustrative scenario

Mara's corner café logs a customer's mood tag (`calm`, `buzz`, …) so baristas
know whether to lead with quiet or chatter. Capacity \(B = 8\) open tags
(working-memory analog). The first cut wrote the ledger via string-concat SQL
(`RawSQLExecution`) — an intentional injection surface.

## Layout

| Path | Role |
|------|------|
| `andom_vuln.c` | Phase-0 vulnerable starting point |
| `andom.c` | Healed source after parameterized_query surgery |
| `andom_test.c` | Capacity / reject / mean-energy tests |
| `Makefile` | `make test` / `make run` |
| `evidence/ANDOM-demo-evidence.json` | Live MCP metrics from this demo session |
| `.symbotree/fixtures/andom/` | Session-allowlisted mirror (plane tip catch-up) |

## Quick start

```bash
cd samples/andom
make test
make run
./andom calm 40
# Injection payload still admits as a *tag string*, but no longer concatenates
# into SQL text after surgery:
./andom "calm'); DROP TABLE mood_ledger;--" 40
```

## Symbotree loop exercised (this session)

1. **`pack_context` land** (`world_id=andom-demo-b7d1`) — continent atlas + hubs
2. **`pack_context` roam** → `.symbotree/fixtures/raw_sql.c` (Approx-PPR focus)
3. **`pack_context` comprehend** — samples/intent + vuln-patch streams (~90% reduction)
4. **`pack_context` quest** (`context=security`) — SAST continent rises to top
5. **`query_ast_node(name=RawSQLExecution)`** → `hash` + `node_id=43`
6. **`pack_context` edit** — verbatim bytes for that one H_node only
7. **`execute_ast_surgery` dry_run** — `parameterized_query` Replace, `llm_syntax_bypassed=true`
8. **Isomorphic transfer** to Andom INSERT shape (session plane tip lag: new
   files under `.symbotree/fixtures/andom/` are not yet on `plane_checkout`)
9. **`ingest_heal_queue` + `run_closed_loop` dry_run** — analyze→queue→heal→verify plan

## Complexity claims (measurable)

| Claim | Bound | How measured |
|-------|-------|----------------|
| Capacity admit/refuse | \(O(1)\) check, \(n \le B=8\) | `andom_test` overflow case |
| Mean energy | \(O(n)\) with \(n \le B\) | unit test `mean_two` |
| Stream packing | body ≪ raw; fixture raw_sql `reduction_ratio ≈ 0.88` | `pack_context` metrics |
| Surgery | Replace on one NodeHash; outside bytes identical | `fidelity.outside_identical=true` |
| Injection surface | concat SQL → bound param (attack string no longer in query text) | unified_diff from dry_run |

## Session-plane constraint (honest)

Private-plane MCP reads `bytes_source=plane_checkout` for allowlisted paths
already on the tip (`.symbotree/fixtures/raw_sql.c`). Brand-new agent files
need `workspace.fs.read` staging (or tip catch-up after merge). That is why the
**live** surgery proof ran on the plane fixture, and Andom received the
**same** Replace intent locally. After this PR lands on `main`,
`.symbotree/fixtures/andom/andom_vuln.c` becomes plane-readable without staging.
