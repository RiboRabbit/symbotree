# CTXPACK-2603 | Root-child install freeze proof + epic close

**Type:** Ticket (epic CTXPACK-2600)
**Status:** Pending
**Depends on:** CTXPACK-2601, CTXPACK-2602

---

## Intent

Prove CTXPACK-2601 §3 freeze pins under shipped L3d/L3e and close epic
CTXPACK-2600.

## Planned work

1. Prove freeze suites green under L3d/L3e (+ 2503 shapes).
2. Pin after-state currency (R1/R2 surgical; R3 upsert/split; Stage-4).
3. Flip LangGraph soft → hard (`ctxpack_2603_ok` / freeze hold).
4. Catalog: CTXPACK-2601..2603 `implemented`; epic CTXPACK-2600 **Complete**;
   `next_open(24)` → **None**.
5. Do **not** reopen pack_context / STREAM-302, widen allowlists, invent
   CTXPACK-2700, or ratify naive whole-file root install as DoD.

## Acceptance (landed in a later PR)

- [ ] Freeze pins green; evidence table filled
- [ ] `heal_path_root_child_install` requires 2601+2602+freeze
- [ ] `catalog.next_open(24)` is `None`; epic Complete
- [ ] No MCP / allowlist / pack_context sneak-ins
