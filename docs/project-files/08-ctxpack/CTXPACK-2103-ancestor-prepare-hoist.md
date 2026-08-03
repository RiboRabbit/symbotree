# CTXPACK-2103 | Hoist SQL prepares in `recompute_ancestor_hashes`

**Type:** Ticket (epic CTXPACK-2100)
**Status:** Pending (lands after CTXPACK-2102)
**Severity of the defect it closes:** Low–medium SQL prepare churn on every ancestor climb during surgery/`install_subtree`
**Depends on:** CTXPACK-2102 (catalog order), CACHE-201 merkle rollup

---

## 1. The problem, measured

`recompute_ancestor_hashes` climbed to the root and, **inside the loop**,
`prepare`'d the child SELECT (and issued ad-hoc UPDATEs). Depth-D climbs paid
D prepares of the same statement text.

Merkle child order (`ORDER BY node_id ASC`) and formatting-only filtering were
already correct — only prepare placement was wrong.

---

## 2. The fix

Prepare once, before the `while`:

- parent `SELECT kind, parent_node_id …`
- child `SELECT kind, hash, content_hash … ORDER BY node_id ASC`
- node `UPDATE … hash, content_hash`
- files `UPDATE … root_hash, content_root_hash`

Reuse inside the loop. Collect `query_map` results before the next statement use
(rusqlite borrow rules).

**No** in-memory HashMap merkle rewrite in this ticket.

---

## 3. Acceptance

- [ ] Four statements prepared outside the ancestor loop
- [ ] Child order and formatting-only filter unchanged
- [ ] Existing merkle / install tests still pass
- [ ] No algorithm change to hash rollup

## 4. Out of scope

In-memory ancestor materialization, pack_context changes, STREAM-302.
