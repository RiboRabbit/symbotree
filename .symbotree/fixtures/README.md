# CLOUD-1611 R7 — durable dry-run → apply demo (session plane)

Session FS writes are allowlisted to `.symbotree/**` and `artifacts/**` only.
`samples/**` is always denied for apply on the session plane.

## Math / policy

Allowlisted session apply with plane fallback enabled mirrors to the plane OS:

\[
\mathrm{plane\_persisted} =
\mathbf{1}_{\mathrm{allowlist}(p)}\cdot\mathbf{1}_{\mathrm{fallback}}
\]

Then surgery honesty stamps `persisted := plane_persisted` (live counters
restored). Admitted `crates/**` surgery stays session-pending only
(\(\mathrm{plane\_persisted}=false\)) — never OS-mutate soak-host crates from MCP.

## Recipe

1. Fixture is already on the plane checkout at `.symbotree/fixtures/raw_sql.c`
   (no `workspace.fs.read` staging required when plane fallback is on).
2. Dry-run: `execute_ast_surgery` with
   `{ "path": ".symbotree/fixtures/raw_sql.c", "dry_run": true }` —
   expect `applied=0`, `persisted=false`, `planned_replaced` / `planned_edited`
   carrying intent size, live `replaced`/`edited` zeroed.
3. Apply: same path with `apply=true` — expect
   `plane_persisted=true`, `persisted=true`, `write_pending=true`
   (agent flush still queued), live counters restored from `planned_*`.

## LIVE-0008 — USDT JIT allowlisted fixture

JIT/GC USDT inject+attach happy path under session allowlist:

1. Fixture: `.symbotree/fixtures/gc_heavy_app.js` (javascript; plane-checkout readable).
2. Dry inject: `inject_usdt_markers` with
   `{ "path": ".symbotree/fixtures/gc_heavy_app.js", "write": false }` —
   expect `ok=true`, `marker_count≥1`, `wrote=false`.
3. Attach: `attach_usdt_probes` with the same path (`inject=true`) —
   expect `ok=true`, `attach_mode=usdt_marker`, `attachment_count≥1`.
4. Non-JIT non-regress: `.symbotree/fixtures/raw_sql.c` still returns
   `refuse_code=usdt_language_unsupported` (LIVE-0011).
5. Missing JIT under allowlist returns structured `usdt_source_not_found`
   (not opaque MCP `-32000` session-cache-miss).

`samples/**` remains deny-for-write on the session plane (falsifier unchanged).

## LIVE-0007 — bpftime allowlisted debug binary

`attach_bpftime_probes` happy path under session allowlist (not `/usr/bin/true`):

1. Binary: `.symbotree/fixtures/bpftime_attach_victim` (ELF64 x86-64, `gcc -O0 -g`).
2. Source: `.symbotree/fixtures/raw_sql.c` (high-risk AST probe sites).
3. Call: `attach_bpftime_probes` with
   `{ "binary": ".symbotree/fixtures/bpftime_attach_victim", "path": ".symbotree/fixtures/raw_sql.c" }` —
   expect `ok=true`, `attachment_count≥1`, honest probe fields (`rootless`, `attachments[].binary`).
4. Missing binary still returns `refuse_code=probe_binary_not_found` (LIVE-0011);
   recovery_hint points at the allowlisted ELF above.

Rebuild (optional; committed ELF is the live plane fixture):

```bash
gcc -O0 -g -Wall -o .symbotree/fixtures/bpftime_attach_victim \
  .symbotree/fixtures/bpftime_attach_victim.c
```

Provenance: source + ELF committed under `.symbotree/fixtures/` (session allowlist).
`artifacts/` is gitignored — do not rely on it for plane-checkout tip catch-up.
`/usr/bin/true` remains a prior partial smoke only; it does **not** close LIVE-0007.

Hard denies unchanged: no public edge allowlist widen; no `SYMBOTREE_ALLOW_TOOLS=all`.

## ANDOM-DEMO — attention-budget mood ledger

Build-demo app (Symbotree loop: land → locate → surgery → verify):

1. Sources: `.symbotree/fixtures/andom/` (mirrors `samples/andom/`).
2. Vulnerable baseline: `andom_vuln.c` (`RawSQLExecution` via `snprintf` concat).
3. Healed target: `andom.c` (`execute_sql_bound` / `?` placeholder).
4. Live surgery proof in the demo session used tipped `.symbotree/fixtures/raw_sql.c`
   (isomorphic Replace intent); after this tree is on `origin/main`, Andom fixtures
   are plane-readable without `workspace.fs.read` staging.
5. Evidence: `samples/andom/evidence/ANDOM-demo-evidence.json`.
