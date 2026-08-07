# CLOUD-1611 R7 — durable dry-run → apply demo (session plane)

Session FS writes are allowlisted to `.symbotree/**` and `artifacts/**` only.
`samples/**` is always denied for apply on the session plane.

## Recipe

1. Stage this fixture into the session cache (via `workspace.fs.read` / bridge
   staging) under `.symbotree/fixtures/raw_sql.c`.
2. Dry-run: `execute_ast_surgery` with
   `{ "path": ".symbotree/fixtures/raw_sql.c", "dry_run": true }` —
   expect `applied=0`, `persisted=false`, `planned_replaced` / `planned_edited`
   carrying intent size, live `replaced`/`edited` zeroed.
3. Apply: same path with `apply=true` after staging — session returns
   `write_pending=true` (agent must flush pending apply); plane does not mutate
   soak-host `samples/**`.

Hard denies unchanged: no public edge allowlist widen; no `SYMBOTREE_ALLOW_TOOLS=all`.
