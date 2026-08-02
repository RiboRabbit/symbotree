# SELFOPT-1705 | Gate Evidence & Promote Discipline

**Type:** Cursor-agent prompt pack + structural gate/promote contracts  
**Status:** Implemented  
**Epic:** SELFOPT-1700  
**Depends on:** SELFOPT-1704 (one full Cursor self-heal iteration)  
**Owner role:** Principal Architect  

---

## 1. Verdict

After SELFOPT-1704 produces a sandbox heal PR candidate, operators capture
**CI/QA gate evidence** and follow a strict **promote discipline**:

```text
heal PR (sandbox) → CI evidence (fmt / clippy / test / SAST)
                  → optional OVERSEER compliance-hook artifact
                  → human merge only (never force-push main)
                  → rollback = close PR / revert sandbox branch
```

Private plane remains the mutation/heal surface. Public Cloud Run stays
**`autonomy-edge`** (inspection only). Prefer documented Cursor-agent prompt
pack + structural dry-run/validate (no live private host required).

| Surface | Role |
|---------|------|
| Heal PR + CI workflows | Evidence for `fmt` / `clippy` / `test` / `SAST` |
| Sandbox `CI_GATES.json` / `PR_METADATA.json` | Dress-rehearsal gate contract |
| Optional OVERSEER hook | `overseer/compliance-hook.json` (not OVERSEER-1401/1402) |
| `list_promote_status` | Confirms `main_untouched` / `force_push_main=false` |
| Public Cloud Run | Inspection only — never promote/merge surface |

Aligned with SELFOPT-1700 §5 (1705 acceptance), AUTONOMY-1506 promote path,
and CLOUD-1601 ADR D2/D6/D7.

---

## 2. Topology (gate evidence → promote)

```text
SELFOPT-1704 sandbox artifacts
  .symbotree/closed-loop-sandbox/branches/<branch>/
        ├── PR_METADATA.json      (base=main, ci_gates, force_push_main=false)
        └── CI_GATES.json         (fmt/clippy/test/sast results)
  .symbotree/closed-loop-sandbox/overseer/
        └── compliance-hook.json  (optional OVERSEER hook)

        │
        ▼
GitHub PR against main (human-opened from sandbox / agent PR)
        │
        ├─► .github/workflows/ci.yml          → fmt / clippy / test
        ├─► .github/workflows/sast-scan.yml   → SAST / SARIF
        └─► closed-loop-promote.yml (optional dress rehearsal)

        │
        ▼
Human merge only when gates green
Rollback = close PR / delete or revert sandbox branch
NEVER force-push main
```

**Invariant:** Never set `SYMBOTREE_ALLOW_TOOLS=all` on Cloud Run. Never
force-push `main`. Never store plaintext tokens in git/PR/chat. Do not
implement SELFOPT-1706 rc3 cut here.

---

## 3. CI evidence path (heal PR)

Required CI gate names (from AUTONOMY-1506 `REQUIRED_CI_GATES`):

| Gate | Workflow / surface | Evidence |
|------|--------------------|----------|
| `fmt` | `ci.yml` → `cargo fmt --all -- --check` | Job green |
| `clippy` | `ci.yml` → `cargo clippy --workspace --all-targets -- -D warnings` | Job green |
| `test` | `ci.yml` → `cargo test --workspace` | Job green |
| `sast` | `sast-scan.yml` → Symbotree SAST + SARIF upload | Job green / SARIF artifact |

Sandbox dress rehearsal also writes simulated results into
`CI_GATES.json` under the heal branch dir. Regression marks gates failed and
blocks merge (`merge_blocked_on_regression=true` in `PR_METADATA.json`).

### Operator evidence checklist

1. Open / ensure a PR targeting `main` from the heal sandbox branch (or
   agent-produced PR that carries the heal diff).
2. Confirm `ci.yml` Format / Clippy / Test jobs are green.
3. Confirm `sast-scan.yml` SAST job is green (SARIF uploaded).
4. Confirm `list_promote_status` (private plane) still reports
   `main_untouched=true` and `force_push_main=false` until human merge.
5. Capture optional OVERSEER artifact path if present:
   `.symbotree/closed-loop-sandbox/overseer/compliance-hook.json`.
6. Merge only when gates green; otherwise close PR or push a fix commit
   (never force-push `main`).

---

## 4. Optional OVERSEER compliance hook

Closed-loop may emit:

```text
.symbotree/closed-loop-sandbox/overseer/compliance-hook.json
```

Contract shape (AUTONOMY-1506; consumed later by OVERSEER-1401/1402):

```json
{
  "ticket": "AUTONOMY-1506",
  "kind": "OVERSEER_COMPLIANCE_HOOK",
  "consumes": [
    "architect_inventory",
    "sast_sarif",
    "heal_queue",
    "closed_loop_promote"
  ],
  "branch": "autonomy/heal-<item>",
  "ci_gates": ["fmt", "clippy", "test", "sast"],
  "promote_ok": true,
  "note": "Optional AUTONOMY-1506 hook for OVERSEER-1401/1402 consumers; does not replace OVERSEER audit tickets."
}
```

This ticket **documents and validates the artifact contract only**. It does
**not** implement OVERSEER-1401/1402.

---

## 5. Promote discipline & rollback

| Rule | Behavior |
|------|----------|
| Promote path | Sandbox PR → CI gates green → **human merge** to `main` |
| `force_push_main` | Always `false` (sandbox + `list_promote_status`) |
| `main_untouched` | Required until human merge |
| Rollback (pre-merge) | Close the PR and/or remove/revert the sandbox branch directory |
| Rollback (post-merge) | Revert via a normal revert PR — **never** force-push `main` |
| Public Cloud Run | Remains `autonomy-edge`; not a promote/merge surface |

Scripted regression rollback (AUTONOMY-1506 dress rehearsal) deletes the
sandbox branch dir and reports `rolled_back=true` while durable fixtures stay
byte-identical. That is the sandbox analogue of “close PR / abandon branch”.

---

## 6. Scripted path (no Cursor / no live private host required)

Structural CI / LangGraph path:

```bash
python3 scripts/smoke_gate_evidence_promote.py --dry-run
bash scripts/validate_gate_evidence_promote.sh
```

Optional closed-loop dress rehearsal (when a `symbotree` binary is available):

```bash
bash scripts/validate_closed_loop_pipeline.sh --skip-soak
# or:
bash scripts/validate_gate_evidence_promote.sh --with-closed-loop
```

Machine-readable contracts:
[`deploy/private-plane/gate-evidence-promote.manifest.json`](../../../deploy/private-plane/gate-evidence-promote.manifest.json)

Agent prompt pack (ready-to-copy):
[`SELFOPT-1705-agent-prompt-pack.md`](./SELFOPT-1705-agent-prompt-pack.md)

---

## 7. Cursor Web agent prompt pack (summary)

Ready-to-copy full prompt:
[`SELFOPT-1705-agent-prompt-pack.md`](./SELFOPT-1705-agent-prompt-pack.md)

Fragment:

```text
After SELFOPT-1704 sandbox heal artifacts exist:
1) Confirm PR_METADATA.json lists ci_gates [fmt, clippy, test, sast] and
   force_push_main=false; CI_GATES.json present under sandbox branch.
2) On the heal PR: require ci.yml (fmt/clippy/test) + sast-scan.yml green.
3) Optional: note overseer/compliance-hook.json path (do NOT implement
   OVERSEER-1401/1402).
4) MCP list_promote_status → main_untouched / force_push_main=false.
5) Merge only via human when gates green. Rollback = close PR / revert
   sandbox branch. NEVER force-push main. Public Cloud Run stays
   autonomy-edge. Out of scope: SELFOPT-1706 rc3 cut.
```

---

## 8. Validation (no live private host required)

```bash
# Structural dry-run (CI / LangGraph):
python3 scripts/smoke_gate_evidence_promote.py --dry-run
bash scripts/validate_gate_evidence_promote.sh

# Optional closed-loop pipeline (binary / CLI):
bash scripts/validate_gate_evidence_promote.sh --with-closed-loop
```

Dry-run asserts:

1. Gate-evidence runbook + agent prompt pack present
2. Manifest contracts for CI gates / OVERSEER hook / rollback / edge
3. Workflows `ci.yml` + `sast-scan.yml` expose fmt/clippy/test/SAST
4. Closed-loop source keeps `REQUIRED_CI_GATES`, `PR_METADATA`, `CI_GATES`,
   `compliance-hook.json`, `main_untouched`, `force_push_main=false`
5. Public Cloud Run `autonomy-edge` invariants unchanged
6. Secret hygiene (no plaintext tokens)

---

## 9. LangGraph

Async node `gate_evidence_promote` (ticket-gated `SELFOPT-1705`) fans
concurrent checks: gate-evidence docs / prompt pack, CI workflow contracts,
OVERSEER-hook + promote-status / rollback markers, and offline
validate/--dry-run — without requiring a live private host.

---

## 10. Secret hygiene

1. Never commit `rpc.token`, MCP/GCP/Docker secrets, or paste them into PRs/chat.
2. Cursor env holds `SYMBOTREE_RPC_TOKEN` only for the private MCP bridge.
3. Public edge continues Secret Manager `symbotree-mcp-rpc-token` (CLOUD-1604).
4. Gate-evidence scripts and manifests contain paths/contracts only — no tokens.

---

## 11. Out of scope

- SELFOPT-1706 `v0.0.1-rc3` cut
- Full OVERSEER-1401/1402 implementation
- Widening public Cloud Run to `all` or `autonomy`
- Force-push / silent mutate `main`
- Replacing AUTONOMY-1501 soak
- Changing CLOUD-1601 ADR decisions
- Disabling Z3/BMC/decoder gates
- Redoing SELFOPT-1704 full heal iteration
- Storing secrets in git

---

## 12. Acceptance (DoD)

- [x] CI/QA gate evidence path documented/scripted for heal PR
      (fmt / clippy / test / SAST)
- [x] Optional OVERSEER compliance hook artifact contract present
      (no full OVERSEER-1401/1402)
- [x] Rollback story documented without force-push `main`;
      `list_promote_status` / sandbox contracts remain `main_untouched`
- [x] Public Cloud Run `autonomy-edge` invariants unchanged
- [x] Structural dry-run / validate without live private host
- [x] LangGraph `gate_evidence_promote` async validation node

---

## 13. References

- Epic: [`SELFOPT-1700-cursor-platform-self-optimize.md`](./SELFOPT-1700-cursor-platform-self-optimize.md)
- Full iteration: [`SELFOPT-1704-one-full-cursor-self-heal-iteration.md`](./SELFOPT-1704-one-full-cursor-self-heal-iteration.md)
- Prompt pack: [`SELFOPT-1705-agent-prompt-pack.md`](./SELFOPT-1705-agent-prompt-pack.md)
- Closed-loop: [`../05-autonomy-ops/closed-loop-promote.md`](../05-autonomy-ops/closed-loop-promote.md)
- ADR: [`../06-cloud-hosted/CLOUD-1601-hosted-mcp-adr.md`](../06-cloud-hosted/CLOUD-1601-hosted-mcp-adr.md)
- Manifest: `deploy/private-plane/gate-evidence-promote.manifest.json`
- Smoke: `scripts/smoke_gate_evidence_promote.py`
- Validate: `scripts/validate_gate_evidence_promote.sh`
- CI: `.github/workflows/ci.yml`
- SAST: `.github/workflows/sast-scan.yml`
- Closed-loop promote workflow: `.github/workflows/closed-loop-promote.yml`
- Closed-loop impl: `crates/symbotree-bootstrap/src/closed_loop.rs`
- Allowlists: `crates/symbotree-daemon/src/allowlist.rs`
