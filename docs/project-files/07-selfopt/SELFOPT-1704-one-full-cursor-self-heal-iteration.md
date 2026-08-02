# SELFOPT-1704 | One Full Cursor Self-Heal Iteration

**Type:** Cursor-agent prompt pack + structural iteration contracts  
**Status:** Implemented  
**Epic:** SELFOPT-1700  
**Depends on:** SELFOPT-1702 (source mount), SELFOPT-1703 (MCP gap bridge), AUTONOMY-1506 (closed-loop)  
**Owner role:** Principal Architect  

---

## 1. Verdict

Cursor Web drives **one** complete self-heal iteration against the **private**
Symbotree MCP control plane:

```text
ingest_heal_queue → run_closed_loop (dry-run) → run_closed_loop (apply sandbox)
                 → list_promote_status (main_untouched)
```

Sandbox artifacts land under `.symbotree/closed-loop-sandbox/`. Durable heal
fixtures stay byte-identical. Public Cloud Run remains **`autonomy-edge`**
(inspection only). Private plane stays the mutation/heal surface.

| Surface | Role |
|---------|------|
| Private MCP (`autonomy`) | Iteration mutators + promote status |
| Optional CLI bridge (SELFOPT-1703) | `architect-inventory` / `host-parse` / `self-optimize` adjuncts |
| Public Cloud Run | Inspection only — **denies** ingest / closed-loop apply |

Aligned with SELFOPT-1700 §5 (1704 acceptance), AUTONOMY-1506 promote path,
and CLOUD-1601 ADR D2/D6/D7. Prefer documented Cursor-agent prompt pack +
structural dry-run/validate (no live private host required).

---

## 2. Topology (one iteration)

```text
Cursor Web Agent
        │
        ├─► Public Cloud Run edge (autonomy-edge)     ← inspection only
        │     https://symbotreed-mcp-54204228771.us-central1.run.app
        │     query_ast_node / run_sast_scan / list_*
        │     NO ingest_heal_queue / NO run_closed_loop apply
        │
        └─► Private soak control plane (SELFOPT-1701)
              source mount (SELFOPT-1702) + optional CLI bridge (SELFOPT-1703)
              MCP:
                1) ingest_heal_queue   (known-bug / live findings)
                2) run_closed_loop     dry_run=true
                3) run_closed_loop     apply=true → sandbox
                4) list_promote_status main_untouched / sandbox branch
                    │
                    ▼
              .symbotree/closed-loop-sandbox/  (PR artifacts; never force-push main)
```

**Invariant:** Never set `SYMBOTREE_ALLOW_TOOLS=all` on Cloud Run. Never
force-push `main`. Never store plaintext tokens in git/PR/chat.

---

## 3. Iteration path (MCP private plane)

All MCP calls go through the SELFOPT-1701 Cursor stdio bridge
(`scripts/cursor_remote_mcp.py` + split `--url` argv + env
`SYMBOTREE_RPC_TOKEN`). Workspace paths follow SELFOPT-1702 mount contracts.

### Step 0 — Optional analyze (MCP + SELFOPT-1703 CLI)

1. Optional shell: `architect-inventory` / `host-parse` (SELFOPT-1703 playbook).
2. MCP private: `query_ast_node` / `run_sast_scan` on
   `samples/heal-queue/known_bug.rs` and/or a first-party crate path.
3. Public edge may be used **only** for hello.py inspection — never for
   ingest or closed-loop.

### Step 1 — Ingest (`ingest_heal_queue`)

Seed the durable heal queue from known-bug / sample findings (or live paths):

```json
{
  "root": ".",
  "ingest_samples": true,
  "inject_bug": true,
  "persist": true
}
```

Then `list_heal_queue` to confirm classified items. Public Cloud Run denies
`ingest_heal_queue` (`-32003`).

### Step 2 — Dry-run (`run_closed_loop`)

Plan only — no sandbox `branches/` materialization:

```json
{
  "demo": true,
  "dry_run": true,
  "apply": false
}
```

Expect `mode=dry-run`, `main_untouched=true`, `force_push_main=false`, and a
`plan.json` under the sandbox dir (no branch tree).

### Step 3 — Apply sandbox (`run_closed_loop`)

```json
{
  "demo": true,
  "apply": true,
  "dry_run": false
}
```

Expect sandbox branch under `.symbotree/closed-loop-sandbox/branches/`,
`PR_METADATA.json`, healed file **copies** (live durable fixtures untouched),
`main_untouched=true`, `force_push_main=false`.

### Step 4 — Promote status (`list_promote_status`)

```json
{}
```

Expect status showing sandbox branch / mode, `main_untouched=true`, and
`force_push_main=false`. Human merge via CI only (SELFOPT-1705 covers gate
evidence discipline — out of scope here).

### Durable fixtures (byte-identical)

These sources must remain unchanged after dry-run and apply:

| Path | Role |
|------|------|
| `samples/heal-queue/poisoned_bug.c` | AUTONOMY-1505/1506 poisoned fixture |
| `samples/heal-queue/known_bug.rs` | Known-bug heal fixture |

---

## 4. Scripted path (no Cursor / no live private host required)

Structural CI / LangGraph path:

```bash
python3 scripts/smoke_full_heal_iteration.py --dry-run
bash scripts/validate_full_heal_iteration.sh
```

Optional CLI dress rehearsal when a `symbotree` binary is available (still no
private MCP host):

```bash
bash scripts/run_full_heal_iteration.sh --with-cli
# or:
python3 scripts/smoke_full_heal_iteration.py --dry-run --with-cli
```

`run_full_heal_iteration.sh --with-cli` exercises the CLI equivalents:

1. `symbotree heal-queue --ingest-samples --inject-bug`
2. `symbotree closed-loop --demo --dry-run true`
3. `symbotree closed-loop --demo --apply`
4. Assert promote-status / report `main_untouched` + sandbox artifacts

Artifacts default under `artifacts/full-heal-iteration/` for the scripted
path (repo `.symbotree/closed-loop-sandbox/` remains the MCP/CLI default
contract). Durable fixtures stay byte-identical either way.

Machine-readable contracts:
[`deploy/private-plane/full-heal-iteration.manifest.json`](../../../deploy/private-plane/full-heal-iteration.manifest.json)

Agent prompt pack (ready-to-copy):
[`SELFOPT-1704-agent-prompt-pack.md`](./SELFOPT-1704-agent-prompt-pack.md)

---

## 5. Cursor Web agent prompt pack (summary)

Ready-to-copy full prompt:
[`SELFOPT-1704-agent-prompt-pack.md`](./SELFOPT-1704-agent-prompt-pack.md)

Fragment:

```text
On the private Symbotree MCP plane (stdio bridge → private host; NEVER public
Cloud Run for mutators):
1) Optional SELFOPT-1703 CLI: architect-inventory / host-parse (keep Z3/BMC/
   decoder gates enabled). MCP: query_ast_node + run_sast_scan on heal fixture.
2) MCP: ingest_heal_queue (ingest_samples/inject_bug) → list_heal_queue.
3) MCP: run_closed_loop {demo:true, dry_run:true, apply:false}.
4) MCP: run_closed_loop {demo:true, apply:true, dry_run:false} → sandbox under
   .symbotree/closed-loop-sandbox/; durable fixtures byte-identical.
5) MCP: list_promote_status → main_untouched / sandbox branch; force_push_main
   always false. Do not merge; do not force-push main; do not widen Cloud Run.
```

---

## 6. Validation (no live private host required)

```bash
# Structural dry-run (CI / LangGraph):
python3 scripts/smoke_full_heal_iteration.py --dry-run
bash scripts/validate_full_heal_iteration.sh

# Optional CLI iteration when binary on PATH:
bash scripts/run_full_heal_iteration.sh --with-cli
```

Dry-run asserts:

1. Iteration runbook + agent prompt pack present
2. Manifest contracts for MCP steps + sandbox path + durable fixtures
3. MCP catalog / allowlists expose ingest + closed-loop on `autonomy`; edge denies mutators
4. Closed-loop source keeps `main_untouched` / `force_push_main=false` /
   `.symbotree/closed-loop-sandbox`
5. Public Cloud Run `autonomy-edge` invariants unchanged
6. Secret hygiene (no plaintext tokens)

---

## 7. LangGraph

Async node `full_heal_iteration` (ticket-gated `SELFOPT-1704`) fans concurrent
checks: iteration docs / prompt pack, sandbox + promote-status contracts,
autonomy-edge invariants, and offline validate/--dry-run — without requiring
a live private host.

---

## 8. Secret hygiene

1. Never commit `rpc.token`, MCP/GCP/Docker secrets, or paste them into PRs/chat.
2. Cursor env holds `SYMBOTREE_RPC_TOKEN` only for the private MCP bridge.
3. Public edge continues Secret Manager `symbotree-mcp-rpc-token` (CLOUD-1604).
4. Iteration scripts and manifests contain paths/contracts only — no tokens.

---

## 9. Out of scope

- SELFOPT-1705 gate evidence / promote discipline (CI evidence pack)
- SELFOPT-1706 `v0.0.1-rc3` cut
- Widening public Cloud Run to `all` or `autonomy`
- Force-push / silent mutate `main`
- Replacing AUTONOMY-1501 soak
- Changing CLOUD-1601 ADR decisions
- Disabling Z3/BMC/decoder gates
- Redoing SELFOPT-1703 MCP gap bridge
- Storing secrets in git

---

## 10. Acceptance (DoD)

- [x] One Cursor-driven iteration path documented/scripted:
      `ingest_heal_queue` → `run_closed_loop` (dry-run then apply sandbox) →
      `list_promote_status` with `main_untouched`
- [x] Sandbox artifacts under `.symbotree/closed-loop-sandbox/`; durable
      fixtures byte-identical
- [x] Agent prompt pack for the iteration is present
- [x] Public Cloud Run `autonomy-edge` invariants unchanged
- [x] Structural dry-run / validate without live private host
- [x] LangGraph `full_heal_iteration` async validation node

---

## 11. References

- Epic: [`SELFOPT-1700-cursor-platform-self-optimize.md`](./SELFOPT-1700-cursor-platform-self-optimize.md)
- Private plane: [`SELFOPT-1701-private-cursor-mcp-plane.md`](./SELFOPT-1701-private-cursor-mcp-plane.md)
- Source mount: [`SELFOPT-1702-platform-source-mount.md`](./SELFOPT-1702-platform-source-mount.md)
- Gap bridge: [`SELFOPT-1703-mcp-gap-bridge.md`](./SELFOPT-1703-mcp-gap-bridge.md)
- Prompt pack: [`SELFOPT-1704-agent-prompt-pack.md`](./SELFOPT-1704-agent-prompt-pack.md)
- Closed-loop: [`../05-autonomy-ops/closed-loop-promote.md`](../05-autonomy-ops/closed-loop-promote.md)
- ADR: [`../06-cloud-hosted/CLOUD-1601-hosted-mcp-adr.md`](../06-cloud-hosted/CLOUD-1601-hosted-mcp-adr.md)
- Manifest: `deploy/private-plane/full-heal-iteration.manifest.json`
- Smoke: `scripts/smoke_full_heal_iteration.py`
- Validate: `scripts/validate_full_heal_iteration.sh`
- Scripted loop: `scripts/run_full_heal_iteration.sh`
- Closed-loop impl: `crates/symbotree-bootstrap/src/closed_loop.rs`
- Allowlists: `crates/symbotree-daemon/src/allowlist.rs`
