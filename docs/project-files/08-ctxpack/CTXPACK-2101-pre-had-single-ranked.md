# CTXPACK-2101 | `pre_had_*` on RankedSymbolStream + single ranked serialize

**Type:** Ticket (epic CTXPACK-2100)
**Status:** Implemented
**Severity of the defect it closes:** Medium latency on every `pack_context` comprehend — an *extra* stream walk with no unique information once ranking records pre-threshold probes
**Depends on:** CTXPACK-1801 (`pack_context` + `detect_context_loss`), CTXPACK-1904 (escalation ladder), CTXPACK-2003 (floor flag serde discipline)

---

## 1. The problem, measured

`pack_file_at_threshold` did this:

1. `serialize_cached` → scan ops for control-flow / `func`
2. `serialize_ranked_cached` → which **again** calls `serialize_cached`, then ranks

That is **two stream walks per threshold attempt**. CTXPACK-1904 recovery can run the function at cutoffs `[requested, 60, 40]`, so a lossy file paid up to **six** walks.

`benchmark_cached_file` correctly needs an unranked body for `unranked_stream_tokens` — that walk stays. Only the *platform* extra walk was waste.

Graph build (`StructuralGraph::from_cache`) is a separate pass and is **out of scope**.

---

## 2. The fix

In `rank_symbol_stream_with_asg`, **before** percentile `retain`:

```rust
let pre_had_control_flow = ranked.iter().any(|s| is_control_flow_op(s.symbol.op));
let pre_had_func = ranked.iter().any(|s| s.symbol.op == IntentOp::Func);
```

Fields on `RankedSymbolStream` (same serde discipline as `threshold_floor_applied`):

```rust
#[serde(default, skip_serializing_if = "std::ops::Not::not")]
pub pre_had_control_flow: bool,
#[serde(default, skip_serializing_if = "std::ops::Not::not")]
pub pre_had_func: bool,
```

Platform:

```rust
let context_loss = detect_context_loss(
    &ranked,
    ranked.pre_had_control_flow,
    ranked.pre_had_func,
);
```

`detect_context_loss` signature **unchanged**. Benchmark keeps `serialize_cached` for metrics; only its context_loss probes switch to `ranked.pre_had_*`.

---

## 3. Acceptance

- [x] `pack_file_at_threshold` does not call `serialize_cached`
- [x] `benchmark_cached_file` still calls `serialize_cached` (unranked tokens)
- [x] New fields serde-skip when false
- [x] `detect_context_loss` signature unchanged
- [x] Engine test fixtures / `localize_stream` propagate fields
- [x] STREAM-302 math / floor / escalation contracts unchanged

## 4. Out of scope

Graph-fuse, PageRank dense rewrite, warm skip (CTXPACK-2102), prepare hoist (CTXPACK-2103).
