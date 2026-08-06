# PLATOPT-3203 | Live probe → telemetry → heal-queue feedback

**Type:** Ticket  
**Epic:** PLATOPT-3200  
**Status:** Implemented  
**Depends on:** PLATOPT-3201; TINF-3100 live bpftime; private plane `all`

## Intent

Close the runtime feedback loop: selective AST-hash probes produce telemetry that becomes heal-queue evidence (or attested idle honesty).

## MCP-strict steps

1. `list_probe_targets`  
2. `attach_bpftime_probes` (and/or USDT path) on selective hashes only  
3. Exercise target briefly  
4. `list_telemetry_events` / `drain_probe_telemetry`  
5. Map to `ingest_heal_queue` when actionable  
6. `detach_bpftime_probes`

## DoD

- [x] Attestation: `live=true` + `bpftime_available=true` **or** explicit honesty when unavailable  
- [x] No full-binary instrumentation  
- [x] Detach always runs in success and failure paths  

## Evidence

- `docs/project-files/13-platopt/PLATOPT-3203-probe-evidence.json`
- `docs/project-files/13-platopt/PLATOPT-3203-live-telemetry.jsonl`
- `docs/project-files/13-platopt/PLATOPT-3203-heal-queue-snapshot.json`

## Result (this run)

Private-plane MCP (`all` / TINF-live): multi-file selective attach (18 probes,
`full_binary_avoided=true`) → `trace_object_staleness` → drain 4 telemetry
events (`staleness_orphan` + `h_node_failure`) → ticket-scoped heal-queue ingest
(`.symbotree/platopt-3203-heal-queue.json`, did not clobber 3202) → detach 18.
No surgery, no closed-loop, no edge allowlist diff, no STREAM-302 reopen.
