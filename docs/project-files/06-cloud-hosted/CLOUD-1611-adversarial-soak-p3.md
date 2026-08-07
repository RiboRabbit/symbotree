# CLOUD-1611 | Adversarial post-deploy soak (P3 leftovers + new bugs)

**Type:** Live private-plane adversarial soak notes  
**Status:** Evidence recorded against live `symbotree-private-plane` (`fs_identity=session`)  
**Prior:** [CLOUD-1611-residual-n1-n6-soak.md](./CLOUD-1611-residual-n1-n6-soak.md)  
**Hard denies honored:** no edge allowlist widen; no `SYMBOTREE_ALLOW_TOOLS=all`; surgery/closed-loop prefer dry_run; no force-push main; no invented green KPIs

## Build verify (post R1/R2)

| Check | Result |
|-------|--------|
| **R1** security quest ranks sast first | **PASS** After land@8000, `quest context=security` → `loci[0]=crates/symbotree-sast/src/lib.rs` score `0.992` |
| **R2** closed-loop relative paths | **PARTIAL / REGRESSED** `status_path` is relative (`.symbotree/promote-status.json`); `detail`, `pr_artifact_path`, `sandbox_path`, `overseer_artifact`, heal `artifact_path` / `queue_path`, and promote-status nested paths still leak `/home/runner/work/tinf/tinf/work/...` |
| N1 travel `dest_hubs` | **PASS** travel sast→daemon → non-empty `dest_hubs` |
| N2 quest budget refuse | **PASS** (land floor messaging issues covered under new R8) |
| N3/N4/N5/N6 | Spot-checked green; not re-litigated |

---

## (A) Confirmed still-open known issues

| ID | Sev | Still present? | One-shot repro | Expected vs actual |
|----|-----|----------------|----------------|--------------------|
| **R3** | P3 UX | **Yes** | `execute_ast_surgery` `{path:"samples/intent/raw_sql.c"}` (default dry_run) | Expect dry-run counters scoped (`planned_*` only) or zeroed when `persisted=false`. Actual: `replaced=1`,`edited=1`,`planned=1`,`applied=0`,`persisted=false` |
| **R4** | P3 | **Yes (stronger)** | land `{budget_tokens:4000,world_id:"soak-adv-r4"}` then quest `{context:"security",budget_tokens:4000}` | Expect sast in loci or refuse/warn. Actual: continents rank sast `0.992`, but `loci` are only cli+parser (scores `-0.36`); `ok=true`, no warn |
| **R5** | P3 | **Yes** | `trace_object_staleness` ×2 on `samples/instrument/exception_leak.cpp`; `list_stale_objects` | Fresh `orphan_count=1` each trace; session list grows (`orphan_count` 2→3, `tracked_object_count` 1→3). Same `(object_id, alloc_hash)` repeats with new `heap_addr` |
| **R6** | P3 | **Yes** | `execute_ast_surgery` `{apply:true,path:".symbotree/does-not-exist-soak.c"}` | Expect path + allowlist + stage recipe. Actual opaque: `session cache miss (stage via workspace.fs.read)` |
| **R7** | P3 soft | **Yes** | `apply=true` on samples → allowlist refuse; apply under `.symbotree/` without prior `workspace.fs.read` → R6 miss | No durable surgery happy path on session plane without staging |

---

## (B) New bugs ranked by severity

### R8 — Nested clamp dual-signal (inner `clamped:false`, outer `clamped:true`) — **P1 honesty**

**Repro:** first land for a fresh world with `budget_tokens:3600` (schema will emit):

```json
{"mode":"land","budget_tokens":3600,"world_id":"soak-adv-b3600","session_id":"soak-adv-b3600"}
```

**Actual:** Outer envelope `clamped:true`, `original_tokens:3741`, truncated `preview`. Inner JSON in preview claims `"clamped":false`, `"ok":true`, `"schema_emitted":true`.  
**Expected:** Single honest `clamped` (or omit inner clamp flag when platform clamp wraps).  
**Class:** honesty / budget.  
**Note:** Same world re-land @3600 after schema already emitted returns full body with `clamped:false` — first-land + schema headroom is the trigger.

### R9 — CACHE-203 masking corrupts comprehend names + name lookup — **P1 integrity / ranking**

**Repro:**

```json
{"mode":"comprehend","path":"samples/secrets/payments_service.py","threshold":40}
{"name":"build_client","path":"samples/secrets/payments_service.py"}  // query_ast_node
{"name":"open_ledger","path":"samples/secrets/ledger_client.py"}
{"mode":"comprehend","path":"samples/secrets/ledger_client.py","threshold":40}
```

**Actual:**
- payments stream: `func  them costs` / `param ontext` (comment debris); `context_loss:false`
- ledger stream: `func ernal;Initi` (connection-string residue); `context_loss:true` even at threshold 40
- `query_ast_node` by real names → `match_count:0`, `ok:true` while source still contains `build_client` / `open_ledger`
- edit-by-hash/node_id still works and correctly masks (`AWS_ACCESS_KEY_ID = "#CRED_b64f99"`); neighborhood shows `func build_client`

**Expected:** Stream names match real identifiers (or `#CRED_` placeholders); name lookup finds functions; `context_loss` true when structure is unusable; never `ok=true` empty match for an existing symbol.  
**Class:** integrity / honesty / agent navigation break (R3 name→edit flow fails on secret fixtures).  
**Control:** `samples/secrets/clean_settings.py` packs cleanly (`func token_bucket`).

### R10 — Land floor / error copy lies at 3400–3500 — **P2 UX**

**Repro:**

| budget | Actual |
|--------|--------|
| 3399 | refuse: needs `>= 3400` |
| 3400 | refuse: “left no hubs… raise to at least **3400**” (already 3400) |
| 3401 / 3500 | same contradictory raise-to-3400 |
| 3600 | succeeds but may outer-clamp on first schema emit (R8) |
| 3800 | succeeds `clamped:false` |

**Expected:** Refuse with the **true** minimum that still fits ≥1 hub after schema headroom (or “raise above N”), never “raise to 3400” when caller already passed 3400.  
**Class:** UX / honesty (advertised floor ≠ operable floor under first-land schema).

### R11 — R2 absolute path leak incomplete — **P2 security/redaction**

**Repro:** `run_closed_loop` `{demo:true,dry_run:true}` then `list_promote_status`.

**Actual:** Absolute plane roots in `detail`, `pr_artifact_path`, `sandbox_path`, `overseer_artifact`, heal item `artifact_path`/`queue_path`, and promote-status `detail`/`pr_artifact_path`/`sandbox_path`. Only top-level `status_path` (and some stage queue details) are relative.  
**Expected:** Same redaction as `plane_root_redacted` / relative `.symbotree/...` everywhere in MCP replies.  
**Class:** security / redaction honesty (prior R2 “PASS” overstated).

### R12 — Quest honesty under R4 hub starvation — **P2 honesty** (deepens R4)

**Repro:** same as R4 (land@4000 → security quest).

**Actual:** `ok:true`, continents show sast#1 @0.992, loci omit sast entirely and lead with negative-σ explore hubs; no `hubs_missing_for_context` / refuse.  
**Expected:** Refuse, warn, or re-hydrate hubs under C before claiming a successful security quest.  
**Class:** honesty / ranking.

### R13 — `force_regression` dry-run dual-signal — **P3 honesty**

**Repro:** `run_closed_loop` `{demo:true,dry_run:true,force_regression:true}`.

**Actual:** Top `ok:false`, `rolled_back:false`; every `stages[].ok:true` including promote; detail says “dry-run failed” but still writes plan with absolute path.  
**Expected:** Stage that failed marked `ok:false`, or top-level documents which stage failed; rollback flag honest for dry_run.  
**Class:** honesty.

### R14 — Travel `reduction_ratio` ≈ 0.999 vs `dest_continent_stream` — **P3 KPI**

**Repro:** travel sast→daemon (fast or hunt).

**Actual:** `reduction_ratio:0.99935` with `Travel_tokens:109` vs `dest_continent_stream:168536` — compares path summary to full dest dump, not an apples-to-apples pack reduction.  
**Expected:** Don’t claim reduction KPI against an unsent dump, or label the metric distinctly.  
**Class:** performance / integrity KPI.

---

## (C) Recommended fix order

1. **R9 (P1)** — Masking/stream name extraction + `query_ast_node` name index on masked files (breaks agent R3 workflow on the actual secret fixtures).
2. **R8 (P1)** — Unify platform clamp vs land `budget_tokens` / inner `clamped` when schema prefix is billed.
3. **R11 (P2)** — Finish R2 redaction for all closed-loop / promote-status path fields.
4. **R10 (P2)** — Honest land minimum + error copy (stop “raise to 3400” when already ≥3400).
5. **R12 / R4 (P2)** — Re-hydrate hubs under quest C or refuse/warn when top continents for C have zero hubs.
6. **R3, R5, R6, R7, R13, R14 (P3)** — Counter scoping, stale dedupe, cache-miss copy, durable-apply recipe, regression stage flags, travel KPI labeling.

---

## (E) CLOUD-1611 math-fix-path gate table

Architecture: [CLOUD-1611-math-fix-path.md](./CLOUD-1611-math-fix-path.md).

### Local (pre-deploy)

Verified by `cargo test -p symbotree-daemon --lib cloud_1611_land_empty_hub` + R9 unit test + closed_loop / clamp / redaction unit tests.

| Gate | Before (soak) | After (local) |
|------|---------------|---------------|
| **G1** land first-emit outer==inner `clamped` | FAIL dual-signal | PASS — schema_emitted exempts prefix tokens |
| **G2** land @3400 empty-hub error | FAIL “raise to at least **3400**” | PASS — measured suggest `>3400` |
| **G3** `query_ast_node(name=build_client)` | FAIL `match_count=0` | PASS |
| **G4** comprehend `func build_client` | FAIL `them costs` | PASS |
| **G5** closed-loop `/home/runner/work/` | FAIL absolute leaks | PASS unit |
| **G6** land@4000 → security quest | FAIL explore loci @−0.36 | PASS rehydrate / refuse |
| **G7** surgery dry_run counters | FAIL live `replaced`/`edited` | PASS `planned_*` + zeros |
| **G8** 3× trace → list orphans | FAIL session grew | PASS dedupe |

### Live private-plane (post-redeploy of #175)

| Gate | Result | Evidence |
|------|--------|----------|
| **G1** | **PASS** | first land @3800: `schema_emitted=true`, `clamped=false` (full body; no outer clamp dual-signal). @3600 now empty-hub refuses honestly (body≈1371 under reply_cap race) — see G2 |
| **G2** | **PASS** | @3400 → `raise … to at least 3571` (measured; not stale 3400) |
| **G3** | **PASS** | `build_client` + `open_ledger` → `match_count=1` |
| **G4** | **PASS** | payments body: `func build_client` / `func dsn` |
| **G5** | **PASS** | closed-loop dry_run: zero `/home/runner/work/`; paths like `.symbotree/closed-loop-sandbox/plan.json` |
| **G6** | **PASS** | land@4000 → security quest: `loci[0]=crates/symbotree-sast/src/lib.rs` score `0.992` |
| **G7** | **PASS** | dry_run: `applied=0`, `replaced=0`, `edited=0`, `planned_replaced=1`, `planned_edited=1`, `persisted=false` |
| **G8** | **PASS** | 3× trace + list: `fresh_orphan_count=1`, `session_orphan_count=1`, `tracked_object_count=1` |

Also live: R6 structured miss (`path` + `allowlist` + `hint`); R14 travel has `travel_efficiency`/`eta`, no pack `reduction_ratio`.

### Residual floor + R7 (this PR; unit-verified pre-redeploy)

| Gate | Target |
|------|--------|
| **G1′** land first-emit @3600 | hubs≥1 after fit-preserving eviction **or** honest suggest >3600; never empty-hub cite of stale 3400 |
| **G2′** advertised floor | refuse \(B<3600\) citing 3600; success stamps `advertised_land_floor_tokens=3600` |
| **R7′** allowlisted apply | `plane_persisted=true`, `persisted=true` on `.symbotree/fixtures/**` with fallback; crates admitted = session-only |

### Live private-plane (post-redeploy of floor+R7)

| Gate | Result | Evidence |
|------|--------|----------|
| **G2′** | **PASS** | land@3400 → `needs budget_tokens >= 3600 (schema headroom 2200 + body 1400)` |
| **G1′** | **PASS** | land@3600 first-emit: `ok=true`, `hubs=1`, `clamped=false`, `advertised_land_floor_tokens=3600`, `measured_land_floor_tokens=3600`, `schema_emitted=true` |
| **G6** (smoke) | **PASS** | same world → security quest: `loci[0]=crates/symbotree-sast/src/lib.rs` score `0.992` |
| **R7′** dry_run | **PASS** | `.symbotree/fixtures/raw_sql.c`: `applied=0`, `persisted=false`, `replaced=0`/`edited=0`, `planned_replaced=1` |
| **R7′** apply | **PASS** | `plane_persisted=true`, `persisted=true`, `applied=1`, `replaced=1`, `write_pending=true`, `persist_reason=session+plane_os: allowlisted mirror write…` |

## Soft leftovers after #175 (status)

| Area | Why |
|------|-----|
| Durable apply happy path on session plane | **Fixed residual:** allowlisted session apply mirrors plane OS when fallback on (`.symbotree/fixtures/raw_sql.c`); `crates/**` stays session-pending; `samples/**` still denied |
| Land floor gap (adv 3400 vs operable ~3571–3800) | **Fixed residual:** \(M=1400\Rightarrow B_{\min}^{\mathrm{adv}}=3600\) + fit-preserving bank eviction; stamp measured floor |
| Live bpftime attach to real PID / binary | No compiled victim binary + PID in session; USDT inject `write=false` only |
| Public `autonomy-edge` allowlist contents | Hard deny — not probed beyond private plane |
| Concurrent multi-agent races on same world | Single agent session; only parallel drain/list race spot-check |

## Method notes

- Plane: live MCP `symbotree-private-plane`, `fs_identity=session`, `plane_root_redacted=…/tinf/work`
- Prefer `pack_context` for code reads; secret fixture raw reads only for non-code verification of on-disk identifiers
- Parallel `drain_probe_telemetry` + `list_telemetry_events(drain=true)` did not double-drain the same seq (N3 still holds under race)
