# CTXPACK-2403 | Surgical heal-path freeze proof + epic close

**Type:** Ticket (epic CTXPACK-2400)
**Status:** Pending
**Depends on:** CTXPACK-2402 (surgical commit implementation)

---

## Intent

Prove fidelity + merkle + rollback + MVCC suites under surgical commit; flip
LangGraph soft → hard; catalog close (`next_open(22)` → None). Ratify the
CTXPACK-2401 §3 freeze contract.

## Pins

- Fidelity `outside_identical` / span-local diffs (`strict_fidelity.rs`)
- `verify_merkle` green after surgical install
- DECODER-504 rollback ≤5ms, `cache_untouched` until commit
- MVCC CAS reject / distinct subtree publish
- After-state counters vs 2401 before-state (nodes deleted/inserted)
- No MCP / allowlist widen; do not open CTXPACK-2500; do not regenerate
  unrelated frozen pack reports

## Acceptance (summary)

- Freeze suites green under surgical commit
- LangGraph `heal_path_surgery_install` requires 2401+2402+freeze
- Epic CTXPACK-2400 Complete; phase 22 `next_open` → None
