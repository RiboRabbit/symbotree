# CTXPACK-2503 | Install-planner freeze proof + epic close

**Type:** Ticket (epic CTXPACK-2500)
**Status:** Pending
**Depends on:** CTXPACK-2501, CTXPACK-2502

---

## Intent

Prove CTXPACK-2501 §3 freeze pins under the shipped multi-shape surgical
install planner and close the epic.

## Planned work

1. Prove freeze suites green under N× / LCA / Excise / Inject surgical paths.
2. Pin after-state currency (install / upsert / delete / Stage-4 / Replace control).
3. Flip LangGraph soft → hard (`ctxpack_2503_ok` / freeze hold).
4. Catalog: CTXPACK-2501..2503 `implemented`; epic CTXPACK-2500 **Complete**;
   `next_open(23)` → **None**.
5. Do **not** reopen pack_context / STREAM-302, widen allowlists, or invent
   CTXPACK-2600.

## Acceptance (landed in a later PR)

- [ ] Freeze pins green; evidence table filled
- [ ] `heal_path_install_planner` requires 2501+2502+freeze
- [ ] `catalog.next_open(23)` is `None`; epic Complete
- [ ] No MCP / allowlist / pack_context sneak-ins
