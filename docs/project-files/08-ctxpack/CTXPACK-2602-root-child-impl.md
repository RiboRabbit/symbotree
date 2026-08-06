# CTXPACK-2602 | Implement root-child (L3d/L3e) surgical install

**Type:** Ticket (epic CTXPACK-2600)
**Status:** Implemented
**Depends on:** CTXPACK-2601 (architecture + before-state + L3d/L3e legality)
**Severity of the defect it closes:** Root-parent Excise/Inject and mixed
TU-sibling batches paid whole-file CACHE-201 rewrite (F3→F2 upsert)

---

## Intent

Extend `commit_cache_surgical` so root-parent Excise/Inject and depth-1 sibling
batches prefer surgical CACHE-201 install via L3d/L3e instead of F3→upsert.

## Constraints

- Keep F1–F6 upsert fallback; **never abort** an approved heal.
- Preserve L3a/L3b/L3c + nested Excise and 2503 after-state currency.
- Prefer root-*child* attach/detach; do **not** make whole-file root install DoD.
- Preserve CTXPACK-2103 prepare hoist; merkle/`source_hash` order.
- Do **not** remove fidelity reparse; do not weaken DECODER-504.
- No MCP / allowlist / pack_context / STREAM-302 / IN-COUNT changes.

## Landed shape (from CTXPACK-2601 §2)

| Path | When |
|------|------|
| **L3d detach** | Excise whose parent is file root → `AstCache::detach_subtree` |
| **L3d attach** | Inject whose parent is file root → `AstCache::attach_subtree` |
| **L3e N× depth-1** | Disjoint TU-child install roots (falls out of L3b ordering) |
| **Existing L3a–L3c** | Unchanged |
| **`upsert_parse` fallback** | F1–F6 / R3 non-containment overlap |

### R3 policy

Non-containment span overlap still refuses with F2
(`overlapping install roots without containment`) and falls back to
`upsert_parse`. No merge invent; sequential split left soft for later.

## After-state currency (`ctxpack_2602_after_state.rs`)

| Fixture / path | Counter | Value |
|----------------|---------|-------|
| R1 root Excise `execute_sql` (L3d detach) | install / upsert / deleted / inserted | **1 / 0 / 29 / 0** |
| R2 Replace+Inject TU siblings (L3e) | install / upsert / deleted / inserted | **2 / 0 / 56 / 76** |
| L3a Replace control | install / upsert / deleted / inserted | **1 / 0 / 56 / 42** |
| L3b N× disjoint Replace | install / upsert / deleted / inserted | **2 / 0 / 85 / 64** |
| Nested Excise / L3c | install / upsert | **≥1 / 0** |
| R3 partial overlap | | still F2 upsert refuse (documented) |
| Stage-4 Deny | commit | **none** (`cache_untouched` / ≤5ms) |

## Acceptance

- [x] R1 root Excise/Inject surgical (upsert=0)
- [x] R2 Replace+Inject TU siblings surgical
- [x] R3 still upsert or documented split
- [x] 2503 L3a/L3b/L3c/Stage-4 pins unchanged
- [x] LangGraph: harden `ctxpack_2602_ok`; leave 2603 soft
- [x] Catalog `next_open(24)` → CTXPACK-2603

## Out of scope

Freeze proof closeout (CTXPACK-2603); pack_context / STREAM-302; MCP/allowlist;
IN/`COUNT` hardening; weakening DECODER-504; naive whole-file root install as DoD.
