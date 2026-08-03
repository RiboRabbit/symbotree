# CTXPACK-1802 — Documented Benchmark Task List

Offline session-token accounting suite built on the STREAM-304
`samples/benchmark/` 10-repo fixtures (`MANIFEST.txt`). No GPU, no live
private host, no live Cloud Run call.

## Tasks

Each task is one Cursor-style code-comprehension turn. The **raw-read
baseline** answers by returning the full file body. The **packed run**
answers via `pack_context` `mode=comprehend` (thresholded symbol stream).
Both runs share the same system prompt, MCP tool-schema set, and user turns;
only tool replies differ. The packed run emits the static STREAM-304 schema
prefix on the **first** tool reply only (`schema_ref` afterwards).

| # | Task id | Fixture | User turn (comprehension) |
|---|---------|---------|---------------------------|
| 1 | `t00_payments` | `samples/benchmark/r00_payments_ledger/main.cpp` | Summarize structural intent of the payments ledger module. |
| 2 | `t01_risk` | `samples/benchmark/r01_risk_gateway/main.cpp` | Locate risk-check vs order-execute structure. |
| 3 | `t02_router` | `samples/benchmark/r02_order_router/main.cpp` | Rank the order-router control flow for navigation. |
| 4 | `t03_inventory` | `samples/benchmark/r03_inventory_svc/main.py` | Map inventory service functions without reading bodies. |
| 5 | `t04_auth` | `samples/benchmark/r04_auth_bff/main.js` | Identify auth BFF entrypoints and call sites. |
| 6 | `t05_settlement` | `samples/benchmark/r05_settlement_core/SettlementCore.java` | Outline SettlementCore type/method structure. |
| 7 | `t06_market` | `samples/benchmark/r06_market_data/main.rs` | Comprehend market-data module markers. |
| 8 | `t07_compliance` | `samples/benchmark/r07_compliance_rules/main.kt` | List compliance-rule functions from the packed stream. |
| 9 | `t08_etl` | `samples/benchmark/r08_reporting_etl/main.py` | Navigate reporting ETL stages structurally. |
| 10 | `t09_shm` | `samples/benchmark/r09_shared_memory_bridge/main.cpp` | Find shared-memory / alloc anchors without raw dump. |

## Accounting model

Per-session totals (STREAM-304 `approx_cl100k` tokenizer, no rework):

```text
session_tokens =
    system_prompt
  + MCP tool schemas          (resent each model request)
  + conversation history      (prior user turns + prior tool replies)
  + current user turn
  + current tool reply
```

Summed across all task turns for the packed run and the raw-read baseline.

```text
session_reduction_ratio = 1 - packed_session_tokens / raw_session_tokens
```

## DoD gates

| Metric | Gate |
|--------|------|
| `session_reduction_ratio` | ≥ 0.40 |
| `context_loss` | `false` for every fixture / task |
| Per-file STREAM-304 `reduction_ratio` | ≥ 0.75 |
| Offline | no GPU / live host / Cloud Run |
| Edge | `public_edge_allow_tools=autonomy-edge` unchanged |

## Harness

```bash
python3 scripts/session_token_account.py
# or:
bash scripts/validate_ctxpack_session_accounting.sh
```
