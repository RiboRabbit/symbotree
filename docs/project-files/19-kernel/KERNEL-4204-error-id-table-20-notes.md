# KERNEL-4204 | error_id_table_20

**Status:** implemented  
**Epic:** KERNEL-4200  
**Catechism name:** `error_id_table_20` (Set 5 §496, §498; Set 4 §101–§117, §341–§344)  
**Priority:** 250  
**mcp_tools_new:** 0

---

## Aim

Replace per-tool prose errors with a frozen table of **twenty** `refuse_code` identities. Each id has exactly one soak. CI fails if the Rust enum and the soak table diverge.

## Before / after

| Before | After |
|--------|-------|
| Per-tool prose errors with unmapped recovery | Twenty frozen ids, each with one soak; CI red if enum ≠ soak table |

## Council plan (MODE 1, settled)

Assumptions (not invented): Set 4 §108 is the frozen twenty; LIVE-* wire strings stay stable (LIVE-0010/0011 stress); 4202 `apply_path_forbidden` / `bound_path_unresolved` enter as **aliases**, not a 21st/22nd id; Fluency compiler-internal codes (`goal_blank`, `land_on_known_symbol`, `playbook_stub_not_yet`, …) stay **non-table**; PEG/engram/L5/docs-plane codes stay non-table; `mcp_tools_new=0`; STREAM math and maturity pin stay untouched; 4205/4203 are hang-off only.

### The 20 (Phase-52-owned)

Set 4 §108, exact tokens: `capability_denied`, `skip_matched`, `deadline_exceeded`, `rss_guard`, `node_limit`, `epoch_mismatch`, `context_loss`, `clamped`, `same_payload_retry`, `not_found`, `no_supported_match`, `stale_hash`, `verify_failed`, `gate_unavailable`, `apply_shed`, `schema_mismatch`, `session_reset`, `path_out_of_workspace`, `language_unsupported`, `build_mismatch`.

Machine table: [`KERNEL-4204-error-id-table-20.json`](./KERNEL-4204-error-id-table-20.json). Cap = 20; growth is a new ticket (§109 second-consumer).

### Aliases (wire stays; canonicalize via `canonical_error_id`)

| Wire (stable) | Canonical | Lens |
|---------------|-----------|------|
| `apply_path_forbidden` | `capability_denied` | Security / Systems: apply has no path capability (Set 4 §126–§127). Not `path_out_of_workspace` (observe/preflight home). |
| `bound_path_unresolved` | `epoch_mismatch` | Systems: BoundPath mint failed from epoch list. |
| `surgery_target_not_found`, `probe_binary_not_found`, `probe_sources_absent`, `roam_focus_absent`, `usdt_source_not_found` | `not_found` | Senior Dev: one miss verb; LIVE-0011 strings stay on the wire. |
| `language_unsupported_codegen`, `usdt_language_unsupported` | `language_unsupported` | QA*: LIVE-0010/0011 stay stable strings. |
| `land_budget_floor` | `node_limit` | Algorithmic Master: resource/budget family. |
| `world_id_blank`, `query_name_blank` | `schema_mismatch` | Senior Dev: blank required field. |
| `roam_focus_not_file` | `path_out_of_workspace` | Security: observe perimeter (Set 4 §125). |
| `same_payload_retry` | itself | Fluency already emits a table id. |

### Non-table strings (left out on purpose)

Fluency compiler face (`goal_blank`, `land_on_known_symbol`, `unknown_force_playbook`, `no_matching_playbook`, `playbook_stub_not_yet`, `mission_mcp_locked`), team-lease (`job_a_stolen`, `out_of_lease_next_calls`), PEG/engram (`cross_tenant`, `hub_hot_exceeds_B`, …), L5 (`l5_status_absent`), docs-plane (`turn_journal_miss`, `docs_forbidden_primitive`). Not a 21st id.

### Mechanism

One canonical JSON table + `ErrorId` enum bijection + `canonical_error_id(wire)`. Agents still key `refuse_code` (wire). Fluency binds `recovery_hint.next_call` for listed codes. Pathless apply: observe via `query_ast_node` (path legal); apply via `node_id`+`hash` — never `execute_ast_surgery.path`.

Recovery grammar (Set 4 §113): `wait | repack | narrow | recompile | never`. Soak `next_call` is a rendering of that verb (§115–§117).

### Complexity + metrics

Lookup \(O(1)\) over 20 rows (OnceLock table). Metrics: `enum.len==20`, `table.len==20`, soak count = 20, Fluency bind for listed codes, 4201 `parse_count` and 4202 pathless apply hold.

### Phase 0 → gate → full

PoC: enum + JSON + bijection test + one constructed soak. Gate: 20 soaks + alias canonicalization + Fluency bind. Full: catalog `implemented`, evidence, Fluency planned surgery drops `path`.

### Falsifiable

**Success:** enum↔table bijection green; 20 soaks each emit `ok=false` + `refuse_code` + `recovery_hint.next_call`; hostile apply still `apply_path_forbidden`; missing epoch still `bound_path_unresolved`; LIVE-0010/0011 strings unchanged.

**Failure:** extra/missing enum variant vs table → CI red; JSON `cap!=20` → CI red; Fluency surgery `next_call.path` present → CI red.

### Stress-test

Hostile apply path → `apply_path_forbidden` (alias of `capability_denied`). Missing epoch → `bound_path_unresolved` (alias of `epoch_mismatch`). Adding a 21st variant without a table row (or raising cap silently) fails the cap/bijection test.

### Hang-off

- **4205** `digest_id_required` reuses `schema_mismatch` for a missing/stripped digest — do **not** invent `digest_id_missing` as id 21.
- **4203** `public_bin_no_mutator` is plane-track last (`nm` / env cannot apply). No new error ids.

| Lens | Verdict |
|------|---------|
| Systems Architect | Catechism twenty is the kernel vocabulary; LIVE/4202 are aliases so the wire does not grow. |
| Senior Dev | Extend `structured_refuse.rs` + JSON fixture. No second error framework. |
| Algorithmic Master | Generated `next_call` from a 5-verb recovery enum. Strategy as data. |
| QA* | Bijection + 20 soaks + Fluency bind + 4201/4202 regress. Enum extra/missing must go red. |
| Security | Hostile path still refused; Fluency must not re-teach `apply.path`. Edge allowlist unchanged. |

---

## Design notes

- Agents key off `refuse_code`, never free text (`structured_refuse.rs` already teaches this).  
- Table is the vocabulary moat; engines are replaceable (Set 1 §486).  
- Recovery_hint may carry the next pack/query call; code stays stable.  
- Cap = 20 for this release; growth is a new ticket, not silent append.

## Acceptance

1. Canonical table doc + `enum` with exactly 20 Phase-52-owned ids (LIVE-* may map or alias — declare mapping).  
2. One soak fixture per id.  
3. CI: `enum` variants ↔ table rows bijection.  
4. Fluency continuation still binds `recovery_hint.next_call` for listed codes.

## Paths

`crates/symbotree-daemon/src/structured_refuse.rs`, `crates/symbotree-daemon/src/mission_compiler.rs`, this notes file + JSON table + evidence.

## Depends on

KERNEL-4201 (stable epoch for soak replay), KERNEL-4202 (freeze `apply_path_forbidden` / `bound_path_unresolved`)

## Ponytail (MODE 2)

Ceiling: constructed soaks for ids that are not yet live dispatch (rss/deadline/skip/…). LIVE constructors keep emitting alias wire strings. Fluency compiler-internal refuses stay non-table. Pack `context_loss` / `clamped` honesty fields are not rewritten into refuses.

Upgrade: KERNEL-4205 `digest_id_required` (reuse `schema_mismatch` for missing digest); KERNEL-4203 plane `nm` last.
