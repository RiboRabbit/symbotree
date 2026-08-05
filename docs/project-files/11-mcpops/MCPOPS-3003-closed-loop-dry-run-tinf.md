# MCPOPS-3003 | Closed-loop dry_run → promote status on tinf

**Type:** Validation  
**Status:** Implemented  
**Epic:** MCPOPS-3000  
**Depends on:** TINF-2501  
**Owner role:** Principal Architect  
**Plane:** **tinf only** (`symbotree-private-plane`)

---

## 1. Goal

Prove the MCP-native closed loop on **tinf**:

1. Ingest heal-queue items (samples + known-bug fixture)
2. `run_closed_loop` with `dry_run=true`, `apply=false`, `persist_status=true`
3. Durable `list_promote_status` reports `mode=dry-run`, `main_untouched=true`

No cinf / `run_local_ci`. No public allowlist widen. No silent `main` mutations.

---

## 2. MCP attestation (measured)

Server: `symbotree-private-plane` (tinf). Workdir on host:
`/home/runner/work/tinf/tinf/work/` — pass `root: "."`.

| Step | Tool | Args (essentials) | Result |
|------|------|-------------------|--------|
| 1 | `ingest_heal_queue` | `ingest_samples=true`, `inject_bug=true`, `root=.` | ok; 9 items |
| 2 | `list_heal_queue` | `root=.` | ok; known bug `heal-b53af252e8e592d6` |
| 3 | `run_closed_loop` | `demo=true`, `dry_run=true`, `apply=false`, `persist_status=true` | ok; stages analyze→queue→heal→verify→promote |
| 4 | `list_promote_status` | `root=.` | ok; `mode=dry-run`, `main_untouched=true` |

Redacted evidence (no tokens):
[`MCPOPS-3003-tinf-evidence.json`](./MCPOPS-3003-tinf-evidence.json)

### Promote status (durable)

```json
{
  "ok": true,
  "mode": "dry-run",
  "main_untouched": true,
  "force_push_main": false,
  "rolled_back": false,
  "branch": "autonomy/heal-heal-b53af252e8e592d6"
}
```

Shadow heal on fixtures: healed=2, optimized=1, `durable_main_untouched=true`.
Plan only under `.symbotree/closed-loop-sandbox/plan.json` (no PR materialization).

---

## 3. Invariants

- Live plane is **tinf**; cinf / local act CI remains discontinued.
- `force_push_main=false`; `main_untouched=true`.
- Public `autonomy-edge` allowlist unchanged; never `SYMBOTREE_ALLOW_TOOLS=all` on public endpoints.
- Do not reopen CIOPS-2600..2900 or CTXPACK-2300/2400.

---

## 4. Definition of Done

- [x] Heal queue ingestible on tinf via MCP
- [x] `run_closed_loop` dry_run completes all five stages
- [x] `list_promote_status` returns durable dry-run status with `main_untouched`
- [x] Catalog marks MCPOPS-3003 implemented; `next_open` → MCPOPS-3004
