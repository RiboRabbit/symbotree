# KERNEL-4205 | digest_id_required

**Status:** implemented  
**Epic:** KERNEL-4200  
**Catechism name:** `digest_id_required` (Set 5 §496, §498; Set 3 §301–§304, §422; Set 4 schema-bump / `schema_mismatch`)  
**Priority:** 251  
**mcp_tools_new:** 0

---

## Aim

Every tool reply carries exactly one `digest_id` naming the observation. Session/control-plane fields are paid once via `get_session` (or equivalent). Schema bumps are detected at first mismatch — no silent equality across thresholds (Set 1 §112–§114).

## Before / after

| Before | After |
|--------|-------|
| Every reply repeats session fields | One `digest_id` per reply; `get_session` pays control plane once; schema mismatch fails closed |

## Council plan (MODE 1, settled)

Assumptions (not invented): charter + 4205 notes are authoritative; epoch id already includes session\|schema\|threshold (4201); 4204 froze twenty ids and `schema_mismatch`; `get_session` is a **field on existing replies**, not a new MCP tool (`mcp_tools_new=0`); missing/stripped digest and “duplicate session blob without id” refuse as **`schema_mismatch`**; wire alias `digest_id_missing` is declared on the 4204 table row — never ErrorId 21; STREAM math and maturity pin stay untouched; 4203 is hang-off only.

| Lens | Verdict |
|------|---------|
| Systems Architect | One observation identity per reply. Control plane (`get_session`: epoch, threshold, schema, budget, completeness, last_skip) is paid once; data plane is `digest_id`. Schema/threshold change is a new digest — fail closed. |
| Senior Dev | Stamp on the existing `stamp_parse_epoch` / pack-comprehend / surgery verify-gate path. Do not add a second identity framework or a `get_session` MCP tool. |
| Algorithmic Master | `digest_id = sha256(epoch ‖ contract ‖ source_digest ‖ omitted_horizon_sketch)` — O(1). Sketch is honesty fields (context_loss, reduction, pre/retained), not STREAM PageRank rewrite. |
| QA* | Same-contract two packs → same digest. Threshold change → different. Strip field → `schema_mismatch`. Two packs same contract with different digest_ids must go red. 4201 `parse_count==1`, 4202 pathless apply, 4204 enum=20 hold. |
| Security | No new tool surface. Hostile apply still `apply_path_forbidden`. Edge allowlist unchanged. Clients must not invent a missing digest. |

### Mechanism

- `observation_digest_id` in `parse_epoch.rs` hashes epoch (schema+threshold) + context kind (`pack:{mode}` / `query` / `surgery`) + masked source digest + omitted-horizon sketch.
- `stamp_digest_id` writes `digest_id` on every pack/query/surgery reply; first reply in a session also writes `get_session`.
- `require_digest_id` soak: missing/stripped id or session blob without id → `refuse_code=schema_mismatch`, `recovery_hint.next_call` is pack + `get_session: true`.
- Fluency `error_id_next_call(SchemaMismatch)` binds that recovery (not a new tool).

### Complexity + metrics

Hash is O(1) over fixed fields. Metrics: same-epoch same digest; threshold change ≠ digest; strip-digest soak `schema_mismatch`; catalog `next_open(52)=KERNEL-4203`; enum↔table still 20.

### Phase 0 → gate → full

PoC: digest fn + unit equality/inequality + constructed strip soak. Gate: pack/query/surgery stamp + get_session once + 4201/4202/4204 regress. Full: catalog `implemented`, evidence, Fluency get_session field on schema_mismatch.

### Falsifiable

**Success:** two packs same contract share `digest_id`; threshold 80 vs 40 differ; strip → `schema_mismatch`; `get_session` present on first reply only; `ErrorId::ALL.len()==20`.

**Failure:** two packs same contract with different `digest_id` → red; stripped digest accepted → red; a 21st ErrorId / table row → red.

### Stress-test

Same file/contract/epoch → same `digest_id`. Threshold change → different. Strip field → `schema_mismatch`. 4201 `parse_count==1` still holds. 4202 hostile path still `apply_path_forbidden`. 4204 enum still has exactly 20 rows.

### Hang-off

**KERNEL-4203** `public_bin_no_mutator` is plane-track last (`nm` / env cannot apply). Do not gold-plate compile-out in this ticket.

## Design notes

- Digest includes threshold, context kind, schema version, sketch of dropped-node honesty (horizon).  
- Enables save-skip / pack-reuse parking items later without new identity bugs.  
- Clients must not regenerate missing session fields from memory.

## Acceptance

1. Schema: `digest_id` required on pack/query/surgery replies.  
2. Two packs same epoch → same `digest_id` iff observation contract identical.  
3. Threshold change → different `digest_id`.  
4. Soak: strip `digest_id` → refuse `schema_mismatch`; duplicate session blob without id → refuse.

## Paths

`crates/symbotree-daemon/src/parse_epoch.rs`, `crates/symbotree-daemon/src/platform.rs`, `crates/symbotree-daemon/src/structured_refuse.rs`, this notes file + evidence.

## Depends on

KERNEL-4201 (epoch), KERNEL-4204 (refuse code for missing digest)

## Ponytail (MODE 2)

Ceiling: omitted-horizon sketch uses reply honesty fields (not a Merkle of dropped NodeHash values); multi-file comprehend digest uses the first path/digest; surgery digest uses path+contract+epoch (empty source digest slot). `get_session` is a reply field, not an MCP tool.

Upgrade: KERNEL-4203 `public_bin_no_mutator` (plane `nm` last).
