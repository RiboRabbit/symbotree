# `.symbotree/sigma-outcomes/` — E1 outcome stage root

**WORLD-3401 / WORLD-3400.** Session- and local-plane writes for labeled
σ outcomes live here (CLOUD-1609 allowlist: `.symbotree/**`).

## Layout

| Path | Role |
|------|------|
| `docs/project-files/14-world/fixtures/sigma-outcomes/outcome.schema.json` | Canonical schema (committed) |
| `docs/project-files/14-world/fixtures/sigma-outcomes/seed-charter.jsonl` | Bootstrap corpus (committed) |
| `.symbotree/sigma-outcomes/*.jsonl` | Runtime / human / soak ingest (local; gitignored) |

## Bootstrap (ops)

```bash
mkdir -p .symbotree/sigma-outcomes
cp docs/project-files/14-world/fixtures/sigma-outcomes/seed-charter.jsonl \
   .symbotree/sigma-outcomes/seed-charter.jsonl
```

Do **not** train or load calibrated weights until WORLD-3402–3405 are unparked
by an explicit **“Implement E1 / open Phase 29”** ask. Default runtime remains
fixed WORLD-3304 \(w(C)\).
