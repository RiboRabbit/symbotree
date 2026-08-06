# CTXPACK-2401 | Heal-loop architecture + before-state counters

**Type:** Ticket (epic CTXPACK-2400)
**Status:** Implemented
**Severity of the defect it closes:** Heal commits rewrite the whole CACHE-201 file after a local AST splice — design + counters must land before any commit-path rewrite
**Depends on:** CTXPACK-2303 (dense PageRank closed), CTXPACK-2103 prepare hoist, DECODER-504, CACHE-204 `install_subtree`

---

## 1. The problem, measured

`SurgeryWorkspace::commit` (`crates/symbotree-decoder/src/rollback.rs`) on cache
write does:

```text
parse_source(modified) → cache.upsert_parse(&parsed)
```

`upsert_parse` deletes **all** nodes/edges/redactions/files row for the path and
reinserts the whole tree. That is correct but asymptotic overkill for a
single-target Replace/Excise/Inject when `AstCache::install_subtree` already
exists for CACHE-204 MVCC publish.

This ticket **does not rewrite the commit path**. It maps the end-to-end heal
loop, records before-state counters, drafts the surgical legality matrix, and
drafts the 2403 freeze contract — same honesty pattern as CTXPACK-2301.

### End-to-end map

```text
MCP execute_ast_surgery (platform.rs)
        │
        ▼
decode_with_rollback (decoder lib.rs)
        │  Stage-4 Deny? → rollback_after_stage4_deny (cache untouched)
        ▼
excise_with_stage4_guard (rollback.rs)
        │
        ├─ SurgeryWorkspace::begin  → parse + upsert_parse (baseline seed)
        ├─ speculate_surgery        → apply_surgery (splice + fidelity reparse)
        └─ commit(cache)            → parse_source + upsert_parse  ← DEFECT
                                              │
                                              ▼
                                    AstCache::upsert_parse
                                    DELETE nodes WHERE path=?  (whole file)
                                    + full reinsert

Contrast (already exists):
  SharedAstCache / AgentReplica CAS publish
        → AstCache::install_subtree(path, node_id, subtree, redactions)
        → delete old subtree ids only
        → insert new subtree (preserve ordinal)
        → recompute_ancestor_hashes (prepares hoisted in CTXPACK-2103)
```

### Before-state counters (acceptance currency)

Measured by `crates/symbotree-decoder/tests/ctxpack_2401_before_state.rs` via
`symbotree_cache::{CacheWriteChurnSnapshot, take_last_cache_write_churn}`.

| Fixture / path | Counter | Value |
|----------------|---------|-------|
| `samples/intent/raw_sql.c` Replace `RawSQLExecution` → heal commit | `full_upsert_count` | **1** |
| same | `install_subtree_count` | **0** |
| same | `nodes_deleted` (file) | **197** |
| same | `nodes_inserted` (post-surgery tree) | **183** |
| same | surgical candidate subtree nodes | **56** |
| same | waste ratio deleted/candidate | **≈3.52×** |
| raw_sql multi-intent (Replace + Inject) | full upserts on commit | **1** (still whole file) |
| `install_subtree` identity counterfactual on `RawSQLExecution` | deleted / inserted | **56 / 56** |
| same counterfactual | string-built `IN` DELETEs | **3** |
| same | `COUNT(*)` | **1** |
| same | `ancestor_recompute_calls` | **1** |
| Stage-4 Deny on `rollback_cascade.c` | commit upsert | **none** (`cache_untouched`) |
| Commit path | cache reparse for upsert | **1** (fidelity reparse in `apply_surgery` is separate + load-bearing) |

---

## 2. Surgical commit legality matrix (2402 contract)

### Prefer `install_subtree` (or narrowly scoped refresh) when **all** hold

| # | Condition |
|---|-----------|
| L1 | Approved commit (`TxnState` speculative → commit); not Stage-4 Deny |
| L2 | Every intent target resolves to a cached `node_id` under the durable path |
| L3 | Edits form one contiguous installable set: single target, **or** disjoint targets whose subtrees do not ancestor-overlap (then N× install), **or** a single LCA subtree that covers the batch |
| L4 | Parent ordinal for each replaced root is recoverable (today’s `install_subtree` already preserves ordinal) |
| L5 | Post-install merkle climb via `recompute_ancestor_hashes` (2103 prepares) keeps `verify_merkle` green |
| L6 | `files.source_hash` (and any other files-row fields install does not update today) are refreshed as part of the surgical commit helper — **gap to close in 2402** |

### Keep full `upsert_parse` when **any** hold

| # | Condition | Why |
|---|-----------|-----|
| F1 | Target missing / hash ambiguous after speculate | Cannot name `node_id` for install |
| F2 | Overlapping ancestor multi-edits that cannot be ordered into safe installs | Safer whole-file rewrite than partial ordinal corruption |
| F3 | Root-level file replacement where install-at-root is not ratified | `parent_node_id = None` path exists but source_hash / ASG policy must be explicit |
| F4 | ASG edges for the path must be fully rematerialized and surgical path cannot yet remap them | Today’s heal commit upsert also drops ASG via FK CASCADE without rematerializing — do not regress; if a caller needs ASG preserve, full rematerialize stays out of band |
| F5 | Redaction / CACHE-203 `#CRED_` refusal | Both paths already refuse non-mask tokens; keep that gate |
| F6 | Any install precondition fails (id mismatch, missing parent surrogate) | Fall back to upsert rather than abort an approved heal |

### Non-goals for 2402

- Changing SurgeryIntent Excise/Inject/Replace @ NodeHash
- Changing ENGINE-402/403 SMT admission or Stage-4 Deny → O(1) rollback
- Removing fidelity reparse inside `apply_surgery`
- MCP / allowlist changes
- Reopening pack_context / STREAM-302 work

---

## 3. Freeze equality contract (draft → ratify in CTXPACK-2403)

### Pins (must stay green under surgical commit)

| Pin | Source / suite |
|-----|----------------|
| Fidelity `outside_identical` + span-local diffs | `strict_fidelity.rs`, DECODER-502 |
| Merkle `verify_merkle` consistent after surgical install | cache merkle tests + post-commit check |
| DECODER-504 O(1) rollback ≤5ms; `cache_untouched` until commit; pointer reset | `ast_memory_rollback.rs` |
| MVCC CAS reject / distinct subtree commit | `mvcc_concurrency.rs` / `mvcc.rs` tests |
| Subtree surgery + topo DAG lock | `subtree_surgery.rs`, `topo_dag_lock.rs` |
| CTXPACK-2103 prepare hoist (4 prepares once) | no prepare-in-loop regression |
| No MCP / allowlist widen | epic scope sentinel |

### Acceptance currency (2403 after-state)

| Counter | Target |
|---------|--------|
| Legal single-target heal commit | `install_subtree_count ≥ 1`, `full_upsert_count = 0` |
| Nodes deleted on raw_sql Replace | ≈ surgical candidate (≤ before-state 197; expect ~subtree size) |
| Stage-4 Deny | still zero commit writes; ≤5ms |
| Fidelity / merkle / MVCC suites | green |

Wall-clock optional as supporting evidence only.

---

## 4. The fix (design + measurement only) — landed

1. Epic CTXPACK-2400 + phase **22** catalog opened.
2. End-to-end map documented (§1).
3. Before-state counters recorded on decoder fixtures (§1 table).
4. Legality matrix drafted (§2).
5. Freeze contract drafted (§3).
6. `CacheWriteChurnSnapshot` spy on `upsert_parse` / `install_subtree` (measurement only; **no** commit rewrite).
7. LangGraph `heal_path_surgery_install`: 2401 hard; 2402/2403 soft.
8. **No production rewrite of `SurgeryWorkspace::commit` in this ticket.**

---

## 5. Acceptance

- [x] Epic + ticket markdown under `docs/project-files/08-ctxpack/`
- [x] Phase 22 in `agents/tickets.yaml`; `next_open(22)` → CTXPACK-2402
- [x] Before-state counter table with measured numbers
- [x] Legality matrix (when surgical vs full upsert)
- [x] Freeze contract draft for 2403
- [x] LangGraph chunk hard for 2401 only
- [x] Commit path still uses `upsert_parse` (honesty pin)

## 6. Out of scope

Implementing surgical commit (2402); freeze proof closeout (2403); pack_context;
STREAM-302; MCP/allowlist; weakening DECODER-504.
