# OPT-ringbuf-drain-observe

## Status

**live_proven_post_redeploy** (process-local drain-path p95 + drop-counter honesty).
After private-plane redeploy of PR #256 (origin/main tip `6ad3c8f`), live empty
`drain_probe_telemetry` stamps `drain_latency_ns` / `drain_latency_p95_ns` /
`drain_observe_samples` / `claim_bound` / `ticket` / `mcp_tools_new=0` (drained=0 /
pending=0 / dropped=0 — valid observation). Rolling window advanced 1→2 on a
second call.

## Claim bound

`drain_path_p95_process_local_instrumented_mpsc_wait_free_emit_drop_counter_backpressure`

## What shipped

- Process-local Instant drain latency rolling window \(W=256\) with nearest-rank p95.
- `drain_probe_telemetry` / draining `list_telemetry_events` stamp:
  `drain_latency_ns`, `drain_latency_p95_ns`, `drain_observe_samples`,
  top-level `emitted` / `dropped` / `pending` / `capacity`,
  `claim_bound` / `ticket` / `mcp_tools_new=0` / `observe_scope=process_local_instant`.
- Contention harness `observe_drain_under_contention` (LOAD=0 relative gates).
- No new MCP tool / pack_context mode; ring algorithm unchanged.

## Council design (condensed)

### Algorithmic Master — ring complexities

- \(T_{\text{try\_push}}\): amortized \(O(1)\) CAS claim; on full ring \(O(1)\) drop
  (`dropped++`, return false — never parks). Per-slot sequence spin terminates when
  consumer advances the slot to the claimed index (bounded by consumer progress;
  wait-free w.r.t. locks, not wait-free w.r.t. a stalled consumer).
- \(T_{\text{try\_pop}}\): \(O(1)\) single-consumer sequence check + release store.
- \(T_{\text{drain}}(m)\): \(O(\min(m, pending))\) pops + ≤128 empty spins on publish races.
- Observe record: \(O(W\log W)\) sort for p95, \(O(W)\) space — drain path only.

### Applied Mathematician — drops + p95 sample size

Under Poisson arrivals \(\lambda\), drain service \(\mu\), capacity \(C=2^k\), the
finite-buffer loss system \(\mathrm{M/M/1/C}\) has
\[\pi_C=\frac{(1-\rho)\rho^{C}}{1-\rho^{C+1}}\quad(\rho=\lambda/\mu\neq 1),\]
so \(\Pr(\text{drop})=\pi_C\) and \(\mathbb{E}[\text{drops}]=\lambda\pi_C\,T\) over
horizon \(T\). Closed-form wall-clock drain latency under OS scheduling is
intractable → substitute LOAD=0 Instant sampling.

Nearest-rank p95: sorted \(X_{(i)}\), index \(\lceil 0.95\,n\rceil\). For absolute
coverage error \(\varepsilon\) on \(F(q_{0.95})\), binomial rule of thumb
\(n\gtrsim (1.96)^2\cdot 0.95\cdot 0.05/\varepsilon^2\) (e.g. \(\varepsilon=0.05\)
⇒ \(n\gtrsim 73\)). Harness targets \(n\ge 20\) post warm-up for relative gates;
contention integration uses \(n\ge 80\) when producers are heavy.

### Cognitive Neuroscientist / Systems Architect — scarce attention

Map "attention as scarce resource" → CPU/response budget: emit must not steal cycles
waiting on drain. Mechanism borrowed: **homeostatic backpressure via drop counter**
(full ring → count + discard), not producer blocking. This is the engineering
analogue of capacity-limited working memory with overflow discard — not "brain-like"
flavor text.

### QA matrix (acceptance)

| Case | Gate |
|------|------|
| Empty ring | fields present; drained=0; p95 defined |
| Full ring | dropped increments; emit <20ms for 1k overflows |
| Concurrent producers + single drain | accounting `emitted+dropped=produced`; p95 ∈ [min,max] |
| Loaded drain (platform) | drained=N; mcp_tools_new=0; claim_bound string |
| Flakiness | no absolute wall-clock SLO in CI; relative + accounting only |

### Simpler-outperforms (Assumption 6)

Exposing only `dropped`/`pending`/`emitted` without latency histograms would close a
*counter honesty* gap but **not** the ranked residual (explicitly **p95 not
instrumented**). Counters alone are insufficient; p95 fields are the ship.

### Stress-test / limits

- Process-local Instant ≠ fleet SLO; multi-host p95 remains unlock-gated / out of scope.
- Rolling window mixes empty and loaded drains — agents must read `drained` with p95.
- Under extreme producer storms with tiny \(C\), drop rate dominates; redesign of \(C\)
  is a separate capacity ticket, not this observe closeout.
- Simpler absolute timer (single `drain_latency_ns` without window) is cheaper but
  loses p95 claim; window earns keep for the residual wording.

## Non-claims

No multi-host / unlock 3523 / L5 / `promote_ready` / edge widen /
`SYMBOTREE_ALLOW_TOOLS=all` / maturity mute / new MCP tool or mode /
fleet-wide latency SLO / ring algorithm redesign.

## Phase roadmap

| Phase | Build | Metric / gate |
|-------|-------|---------------|
| 0 | OPT clamp live stamp + empty drain baseline | recovery_hint on budget=20; drain ok 0/0/0 |
| 1 | p95 + honesty fields (this PR) | unit + contention gates; claim_bound string |
| 2 | live_proven_post_redeploy | live drain reply carries p95 fields on tip |
| Falsifier end-state | Evidence that goal held | See evidence JSON `falsifiers` |

## Local CI

Full CircleCI-equivalent under `LOAD=0` / `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0` (fmt,
clippy `-D warnings`, `cargo test --workspace`, bootstrap×2, differential SAST,
ruff, pytest). CircleCI remote may be red with `free-plan-no-credits-available`.

## Local CI (this PR)

Full CircleCI-equivalent under `LOAD=0` / `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`:

- `cargo fmt --all -- --check` · `clippy --workspace --all-targets -D warnings` · `test --workspace` · bootstrap ×2 · differential SAST (0 findings) · ruff · pytest unit (**580 passed**, 18 integration deselected) — **green**
- Maturity pin bit-identity held: sha256 `5e29a6ec…` / content_hash `57319b31…`
- CircleCI remote may be red with `free-plan-no-credits-available` — not a code failure.

## Live redeploy measure (tip `6ad3c8f`)

Empty `drain_probe_telemetry` ×2:

| i | drain_latency_ns | p95 | samples | dropped | mcp_tools_new |
|---|------------------|-----|---------|---------|---------------|
| 1 | 661 | 661 | 1 | 0 | 0 |
| 2 | 962 | 962 | 2 | 0 | 0 |

`claim_bound=drain_path_p95_process_local_instrumented_mpsc_wait_free_emit_drop_counter_backpressure`
