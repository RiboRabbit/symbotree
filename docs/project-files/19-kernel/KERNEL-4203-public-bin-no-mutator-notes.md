# KERNEL-4203 | public_bin_no_mutator

**Status:** implemented  
**Epic:** KERNEL-4200  
**Catechism name:** `public_bin_no_mutator` (Set 5 §486 plane track, §496, §498)  
**Priority:** 252 (ship last in release — plane track)  
**mcp_tools_new:** 0

---

## Aim

Public edge binary cannot apply mutations even under misconfiguration. Proof is physical: `nm` shows zero mutator symbols; `SYMBOTREE_ALLOW_TOOLS=all` (or equivalent) cannot enable apply on the public bin.

## Before / after

| Before | After |
|--------|-------|
| Public apply prevented by allowlist (misconfigurable) | `nm` zero mutator symbols; env override cannot apply |

## Council plan (MODE 1, settled)

Assumptions (not invented): charter + these notes are authoritative; KERNEL-4201/4202/4204/4205 stay hang-off only (do not regress `parse_count`, pathless apply, enum↔table=20, `digest_id` / strip-digest `schema_mismatch`); `mcp_tools_new=0`; STREAM math and maturity pin stay untouched; no 21st `ErrorId` (edge deny aliases `capability_denied`); USDT write / heal ingest stay parked (parking-lot §E).

| Surface | This ticket |
|---------|-------------|
| Public edge artifact | `symbotreed` built `--features public-edge` (Dockerfile / Cloud Run image). Same crate, feature/`cfg` compile-out — not a second linker framework. |
| Private plane | Default features (no `public-edge`). Local soak / `cargo test --workspace` keep `execute_ast_surgery`. |
| Mutator `nm` tokens | rustc text (`T`/`t`) last-path names: `execute_ast_surgery`, `execute_greenfield_inject`, `stamp_surgery_persist_honesty`. Rodata tool-name strings do not count. |
| Compile-out | Cargo feature `public-edge` + `#[cfg(not(feature = "public-edge"))]` on apply/persist/greenfield. Not link-time strip / LTO hope. |
| `SYMBOTREE_ALLOW_TOOLS=all` | On the public artifact, `ToolAllowlist::all()` / `parse("all")` collapse to `autonomy-edge`. CSV cannot smuggle `EDGE_MUTATOR_DENYLIST`. Dispatch still refuses apply if someone bypasses the allowlist. Runtime denylist is defense-in-depth, not the sole gate. |
| `AUTONOMY_EDGE_TOOLS` | Byte-stable (len=8). Only shrinks would be legal; this ticket does not shrink. |

| Lens | Verdict |
|------|---------|
| Systems Architect | Physics over policy: the public artifact has no apply function. Env cannot restore a symbol that was never linked. Private plane keeps the door. |
| Senior Dev | Feature/`cfg` around `allowlist.rs` + `dispatch_tool_inner` + existing helpers. Do not add a second bin crate or linker script. Reuse `capability_denied` / `tool_refuse`. |
| Algorithmic Master | Gate is \(O(1)\): cfg eliminates the apply body; allow-all remap is one preset; `nm` scan is \(O(\|syms\|)\) over a frozen 3-token set. |
| QA* | Falsifiable: `nm` T/t count == 0; allow-all dispatch → `capability_denied`; private pathless dry_run still `ok=true` (4202); 4201 `parse_count==1`; 4204 enum=20; 4205 strip-digest `schema_mismatch`. `nm` finding an apply token must go red. Public bin applying under `ALLOW_TOOLS=all` must go red. |
| Security | No public `autonomy-edge` widen. Never set `SYMBOTREE_ALLOW_TOOLS=all` on a public endpoint (existing treaty). This ticket proves that even if someone does, apply still cannot. No new MCP tool. |

### Mechanism

- Feature `public-edge` (default off).
- `execute_ast_surgery` + persist/greenfield helpers compiled out.
- Dispatch of `execute_ast_surgery` (after 4202 hostile-path check) returns `public_bin_apply_refused()` → `refuse_code=capability_denied`, ticket `KERNEL-4203`.
- `ToolAllowlist::all()` / `parse("all")` → `autonomy_edge()` under the feature.
- CI: `nm -C --defined-only` on the public-edge `symbotreed` (`scripts/audit_public_edge_mutator_symbols.sh`) plus lib soak.

### Complexity + metrics

Compile-out is \(O(1)\) cfg. Metrics: `nm` mutator count == 0 on edge; allow-all env still refuse apply; private bin still dry_run/apply; catalog `next_open(52)` empty; 4201–4205 soaks still green.

### Phase 0 → gate → full

PoC: feature + `all()` remap + dispatch refuse. Gate: `nm` == 0 + allow-all soak + private 4202 still green. Full: catalog `implemented`, evidence, Dockerfile public-edge, CircleCI step. No sixth Phase-52 child.

### Falsifiable

**Success:** public-edge `nm` T/t last-path ∩ `{execute_ast_surgery, execute_greenfield_inject, stamp_surgery_persist_honesty}` is empty; `parse("all")` does not allow `execute_ast_surgery`; dispatch apply → `capability_denied`; `ErrorId::ALL.len()==20`; `next_open(52)` is None.

**Failure:** `nm` finds an apply token → red; public bin applying under `ALLOW_TOOLS=all` → red; a 21st ErrorId / table row → red; `AUTONOMY_EDGE_TOOLS` widens → red.

### Stress-test

Edge `nm` == 0. Forced allow-all on public still `capability_denied`. Private plane apply still works pathless (4202). 4204 enum↔table=20. 4205 `digest_id` still required. 4201 `parse_count==1`. Hostile path still `apply_path_forbidden` (4202 check stays ahead of the 4203 refuse).

### Hang-off

Phase 52 five are shipped. Parking-lot items (histogram, pack-reuse, raw-refuse, USDT write / heal ingest pathful mutators) stay parked — no sixth ticket.

## Design notes

- Compile-out / link-out mutators from the edge artifact; private plane keeps them.
- Runtime denylist remains defense-in-depth, not the sole gate.
- Never set `SYMBOTREE_ALLOW_TOOLS=all` on public endpoints (existing treaty).

## Acceptance

1. CI job: `nm -C` (or rust-equivalent symbol audit) on edge binary → mutator symbol count == 0.
2. Integration: with allow-all env forced, public bin still refuses apply.
3. Private plane binary still runs dry_run/apply under unlock rules.
4. `AUTONOMY_EDGE` list byte-stable or only shrinks.

## Paths

`crates/symbotree-daemon/Cargo.toml` feature `public-edge`, `allowlist.rs`, `platform.rs` dispatch + apply cfg, `structured_refuse.rs` (`public_bin_apply_refused`), `scripts/audit_public_edge_mutator_symbols.sh`, Dockerfile, this notes file + evidence.

## Depends on

KERNEL-4202 (pathless apply reduces what must be linked); KERNEL-4204 (`capability_denied` reuse); KERNEL-4205 hang-off (do not regress `digest_id`).

## Ponytail (MODE 2)

Ceiling: compile-out is the apply door + persist/greenfield helpers, not every `EDGE_MUTATOR_DENYLIST` handler (`run_closed_loop` / probe attach / heal ingest stay linked but allow-all still cannot enable them on the public artifact). `nm` tokens are last-path rustc names, not rodata strings. Dockerfile public image is the edge artifact; private plane is default-features.

Upgrade: none in Phase 52. Parking-lot items stay parked (no sixth ticket).
