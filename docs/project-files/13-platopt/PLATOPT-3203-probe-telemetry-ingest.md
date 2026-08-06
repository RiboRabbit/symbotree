# PLATOPT-3203 | Live probe → telemetry → heal-queue feedback

**Type:** Ticket  
**Epic:** PLATOPT-3200  
**Status:** Proposed  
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

- [ ] Attestation: `live=true` + `bpftime_available=true` **or** explicit honesty when unavailable  
- [ ] No full-binary instrumentation  
- [ ] Detach always runs in success and failure paths  
