# SELFOPT-1705 — Agent Prompt Pack (Gate Evidence & Promote Discipline)

Ready-to-copy prompt for a Cursor Web / Desktop agent after a SELFOPT-1704
sandbox heal iteration. Focus is **CI evidence + promote discipline** — not
another heal loop, and not the SELFOPT-1706 rc3 cut.

---

## Prerequisites (operator)

1. SELFOPT-1704 iteration completed (sandbox under
   `.symbotree/closed-loop-sandbox/` with `PR_METADATA.json` / `CI_GATES.json`).
2. Private plane available for `list_promote_status` (SELFOPT-1701 stdio bridge)
   when checking promote status; not required for structural dry-run.
3. Heal PR opened (or ready to open) against `main` from the sandbox branch /
   agent PR path.
4. Public Cloud Run (`https://symbotreed-mcp-54204228771.us-central1.run.app`,
   `autonomy-edge`) remains inspection-only — never a promote/merge surface.

---

## Prompt (copy below)

```text
You are enforcing SELFOPT-1705 Gate Evidence & Promote Discipline for a
Symbotree heal PR produced by SELFOPT-1704. Do NOT cut v0.0.1-rc3
(SELFOPT-1706). Do NOT re-run a full heal iteration unless evidence is
missing. Do NOT call mutators on public Cloud Run.

Invariants (non-negotiable):
- Private plane = mutation/heal surface; public edge stays autonomy-edge.
- Never set SYMBOTREE_ALLOW_TOOLS=all on Cloud Run.
- Never force-push or silently mutate main.
- Never paste or commit plaintext tokens / secrets.
- Keep Z3/BMC/decoder gates enabled (do not disable).
- Rollback = close PR and/or revert/remove sandbox branch — never force-push main.
- list_promote_status / sandbox contracts must keep main_untouched until human merge.
- Optional OVERSEER compliance-hook.json is evidence only — do NOT implement
  OVERSEER-1401/1402.
- Out of scope: SELFOPT-1706 rc3 cut; widening Cloud Run; redoing SELFOPT-1704.

Execute exactly this evidence / promote discipline loop:

0) Locate sandbox artifacts under .symbotree/closed-loop-sandbox/ (or the
   documented rehearsal artifact root):
   - branches/<branch>/PR_METADATA.json
   - branches/<branch>/CI_GATES.json
   - optional overseer/compliance-hook.json

1) Assert PR_METADATA.json contracts:
   - base is main
   - ci_gates includes fmt, clippy, test, sast
   - force_push_main is false
   - merge_blocked_on_regression is true (or equivalent block-on-fail)

2) Assert CI_GATES.json lists the same four gates. On a real GitHub heal PR,
   require these workflows green:
   - .github/workflows/ci.yml → Format (fmt), Clippy, Test
   - .github/workflows/sast-scan.yml → SAST / SARIF
   Record pass/fail as gate evidence. Do not merge on red gates.

3) Optional OVERSEER hook:
   - If overseer/compliance-hook.json exists, confirm kind is
     OVERSEER_COMPLIANCE_HOOK and ci_gates are present.
   - Do not implement OVERSEER-1401/1402; artifact contract only.

4) Promote status (private MCP when available):
   - MCP list_promote_status {}
   - Expect main_untouched=true and force_push_main=false.
   - If private plane unreachable, rely on structural sandbox contracts and
     say so — do not fall back to public Cloud Run mutators.

5) Promote / rollback discipline:
   - Merge ONLY via human when all four gates are green.
   - Rollback = close the PR and/or revert/remove the sandbox branch.
   - NEVER force-push main. NEVER silent-mutate main from MCP/Cloud Run.

Report a short summary: gate evidence (fmt/clippy/test/sast), OVERSEER hook
present/absent, list_promote_status main_untouched, and rollback story
(close PR / revert sandbox; no force-push main). Confirm public Cloud Run
remains autonomy-edge.
```

---

## Evidence cheat-sheet

| Step | Surface | Expect |
|------|---------|--------|
| Sandbox PR meta | `PR_METADATA.json` | `ci_gates` = fmt/clippy/test/sast; `force_push_main=false` |
| Sandbox gates | `CI_GATES.json` | Same four gates; regression blocks merge |
| Live CI | `ci.yml` | Format / Clippy / Test green |
| Live SAST | `sast-scan.yml` | SAST green + SARIF |
| OVERSEER (optional) | `overseer/compliance-hook.json` | `OVERSEER_COMPLIANCE_HOOK` |
| Promote status | `list_promote_status` | `main_untouched=true`, `force_push_main=false` |
| Rollback | Close PR / revert sandbox branch | Never force-push `main` |

---

## Structural rehearsal (optional; no private MCP host)

```bash
python3 scripts/smoke_gate_evidence_promote.py --dry-run
bash scripts/validate_gate_evidence_promote.sh
```

Optional closed-loop dress rehearsal (exercises sandbox CI_GATES /
OVERSEER hook / rollback without touching public Cloud Run):

```bash
bash scripts/validate_gate_evidence_promote.sh --with-closed-loop
```

---

## Out of scope reminder

- SELFOPT-1706 `v0.0.1-rc3`
- Full OVERSEER-1401/1402
- Force-push `main`
- Widening public Cloud Run allowlist
- Redoing SELFOPT-1704 full heal iteration as feature work
