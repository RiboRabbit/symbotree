# TINF-3104 | Catalog and LangGraph live-bpftime evidence gate

**Type:** Validation / epic close  
**Status:** Implemented  
**Epic:** TINF-3100  
**Depends on:** TINF-3101, TINF-3102, TINF-3103  
**Owner role:** Principal Architect  
**Plane:** **tinf only**

---

## 1. Goal

Close **TINF-3100** once host install, env wiring, and live MCP attestation are
done:

1. Add LangGraph validation chunks for live-bpftime evidence (mirror the
   MCPOPS-3005 pattern; scope to phase 20 / TINF-310x).
2. Mark TINF-3104 implemented.
3. Advance `catalog.next_open(20)` → **None**.

Phase 19 / MCPOPS-3000 stays closed: its epic gate must continue to assert
MCPOPS ticket statuses and `catalog.next_open(19) is None` — **not** a global
empty catalog (successor epics are allowed).

## 2. Evidence gate (LangGraph)

`verify_livebpf(..., ticket_id="TINF-3104")` runs:

| Chunk | Proves |
|-------|--------|
| `host_bootstrap` | TINF-3101 n1.yml + infra notes reference bpftime install |
| `daemon_env_smoke` | TINF-3102 PATH / `SYMBOTREE_BPFTIME_HOME` wiring |
| `live_probe_attested` | TINF-3103 evidence: `live=true`, `bpftime_available=true` |
| `epic_closed` | TINF-3101..3104 done; `catalog.next_open(20)` is None |

Module: `python/symbotree_orchestrator/symbotree_orchestrator/livebpf_validate.py`  
Graph node: `livebpf_validate` (after `mcpops_validate`).

Upstream evidence: [`TINF-3103-tinf-evidence.json`](./TINF-3103-tinf-evidence.json)

## 3. Catalog outcome

| ID | Status |
|----|--------|
| TINF-3101 | implemented |
| TINF-3102 | implemented |
| TINF-3103 | implemented |
| TINF-3104 | implemented |

`catalog.next_open(20)` → **None**. Global `catalog.next_open()` may still
point at a later epic when one opens.

## 4. Invariants

- Do not reopen CIOPS / cinf.
- Do not regress MCPOPS-3004 honesty for CLI-absent hosts.
- Public `autonomy-edge` allowlist unchanged.

## 5. Definition of Done

- [x] LangGraph chunks cover bootstrap + env + live attestation + epic close
- [x] Epic TINF-3100 marked Complete
- [x] Catalog `next_open(20)` is None
