# KERNEL-4202 | bound_path_private

**Status:** implemented  
**Epic:** KERNEL-4200  
**Catechism name:** `bound_path_private` (Set 5 §496, §498; Set 4 §297–§301)  
**Priority:** 249  
**mcp_tools_new:** 0

---

## Aim

Apply-family tools never accept or construct filesystem path strings. `BoundPath` is constructible only in-kernel from the epoch path list. String conversion fails at compile time. MCP apply has **no** path field.

## Before / after

| Before | After |
|--------|-------|
| Apply-family tools accept or build path strings | `BoundPath` only from epoch list; string→path fails to compile; MCP apply has no path field |

## Council plan (MODE 1, settled)

Assumptions (not invented): charter + these notes are authoritative; KERNEL-4201 already ships `epoch_paths()` / `note_epoch_path()`; `mcp_tools_new=0`; STREAM math and maturity pin stay untouched; pack/query are **observe**, not apply.

| Surface | This ticket | Later (parking-lot red-grep / 4204) |
|---------|-------------|-------------------------------------|
| `execute_ast_surgery` | **Loses `path`/`paths`.** Address by `node_id` / `hash`. Hostile JSON → `apply_path_forbidden`. | — |
| `pack_context`, `query_ast_node` | Stay pathful (observe mints the epoch list). | — |
| `run_sast_scan`, probes, USDT `write`, heal ingest, `workspace.fs` | Stay pathful. | Pathful **apply** after BoundPath ships is the existing red-grep (parking lot §E). |
| Fluency `next_call.path` on planned surgery | Recovery hint only (not the wire). | KERNEL-4204 freeze of recovery vocabulary. |
| `root` on surgery | Kept (WorldCommit lease lookup, not the apply target). | — |

| Lens | Verdict |
|------|---------|
| Systems Architect | Privacy newtype + factory from `epoch_paths()` deletes the injection class. Observation mints the capability; apply spends it. |
| Senior Dev | Extend `parse_epoch.rs` + surgery request. No second path framework. `#[serde(skip)] bound_path` for in-process; dispatch refuses wire `path` before deserialize (never coerce). |
| Algorithmic Master | Resolve \(O(k)\) over noted paths (\(k \le 256\)) via cache `node_id`/`hash`. Multiple hits refuse (no guess). |
| QA* | Falsifiable: `From<String>` compile-fail; schema has no `path`; hostile JSON `ok=false` + `apply_path_forbidden`; missing epoch list → `bound_path_unresolved`; 4201 `parse_count` tests still green. |
| Security | No new MCP tool. Edge allowlist byte-stable. `/etc/passwd` / greenfield / media / workspace.fs **strings on apply JSON** refuse. dry_run and persist share the same mint. |

Mechanism: `BoundPath` newtype (private field, no `From<String>`) + `try_from_epoch` / `try_from_noted`. MCP schema delete of apply `path`. Hostile JSON refuse, not coerce.

Complexity: mint \(O(k)\) membership; schema check \(O(1)\); soak is one dispatch.

Phase 0 PoC → gate: factory unit + schema test + hostile JSON. Full ticket: catalog + evidence + in-process callers bind via `note_and_bind_for_apply` (factory after note, still not `From<String>`).

Stress-test / where it breaks: greenfield/media in-process still note-then-bind (file may not exist yet); MCP greenfield with a path string refuses; missing epoch list refuses; dry_run vs persist use the same BoundPath. Process-local epoch list (4201 ceiling) is the factory input.

Hang-off: **4204** freezes the 20 refuse ids (including these two 4202 codes). **4205** can replace in-process digest identity. **4203** ships last (plane `nm` / env cannot apply).

## Design notes

- Type-system ticket (strongest kind): privacy modifier closes an escape class.  
- Clients address work by `node_id` / `digest_id` / locus — paths stay daemon-side.  
- Complements pathless-apply reds in Set 4.

## Acceptance

1. Rustc: external crate cannot build `BoundPath` from `String`.  
2. MCP schema for apply/surgery: no `path` argument (node_id/hash only).  
3. Soak: hostile path string in JSON → structured refuse (not silent coerce).  
4. Allowlist / edge unchanged.

## Paths

`crates/symbotree-daemon/src/parse_epoch.rs`, `platform.rs`, `mcp.rs`, `structured_refuse.rs`, soak under `docs/project-files/19-kernel/`

## Depends on

KERNEL-4201 (epoch list is the BoundPath factory input)

## Ponytail (MODE 2)

Ceiling: Fluency planned `execute_ast_surgery` arguments may still echo `path` as a recovery hint; MCP dispatch refuses that field. Multi-file epoch + ambiguous `node_id` refuses rather than ranking. `note_and_bind_for_apply` is the in-process observe ladder for existing tests/greenfield — not a wire path.

Upgrade: KERNEL-4204 `error_id_table_20` freezes `apply_path_forbidden` / `bound_path_unresolved` into the 20-id table and rewrites Fluency recovery_hint; KERNEL-4205 `digest_id` durable identity.
