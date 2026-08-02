# SELFOPT-1706 — Agent Prompt Pack (Pre-Release Cut `v0.0.1-rc3`)

Ready-to-copy prompt for a Cursor Web / Desktop operator agent after
SELFOPT-1701..1705 merges. Focus is the **rc3 pre-release cut** via CI-1004 —
not another heal loop, and not post-rc3 feature work.

---

## Prerequisites (operator)

1. SELFOPT-1701..1705 merged on `main` (private plane, source mount, gap
   bridge, full heal iteration, gate evidence / promote discipline).
2. Structural dry-run preferred when live tag push / GHCR publish credentials
   are absent: `python3 scripts/smoke_rc3_cut.py --dry-run`.
3. Optional live cut: operator can `git tag` + `git push origin v0.0.1-rc3`
   (or `gh workflow run release.yml -f dry_run=true -f tag=v0.0.1-rc3`).
4. Public Cloud Run (`https://symbotreed-mcp-54204228771.us-central1.run.app`,
   `autonomy-edge`) remains inspection-only — never a mutation/heal surface.
5. Secret id for edge remains `symbotree-mcp-rpc-token` → `SYMBOTREE_RPC_TOKEN`
   (never paste token values).

---

## Prompt (copy below)

```text
You are executing SELFOPT-1706 Pre-Release Cut v0.0.1-rc3 for Symbotree.
Do NOT implement post-rc3 feature work. Do NOT re-run SELFOPT-1704/1705
unless cut evidence is missing. Do NOT call mutators on public Cloud Run.

Invariants (non-negotiable):
- Private plane = mutation/heal surface; public edge stays autonomy-edge.
- Never set SYMBOTREE_ALLOW_TOOLS=all on Cloud Run.
- Never force-push or silently mutate main.
- Never paste or commit plaintext tokens / secrets.
- Keep Z3/BMC/decoder gates enabled (do not disable).
- Release lineage: rc1 = initial runtime; rc2 = dress-rehearsal fixture;
  rc3 = first Cursor-driven heal iteration release.
- Catalog must mark SELFOPT-1700 complete with no pending SELFOPT tickets.
- Out of scope: post-rc3 features; widening Cloud Run; redoing 1704/1705;
  OVERSEER-1401/1402; replacing AUTONOMY-1501 soak.

Execute exactly this cut / validate loop:

0) Confirm SELFOPT-1701..1705 are implemented in agents/tickets.yaml and
   that this cut pack exists:
   - docs/project-files/07-selfopt/SELFOPT-1706-pre-release-cut-rc3.md
   - docs/project-files/07-selfopt/SELFOPT-1706-agent-prompt-pack.md
   - deploy/private-plane/rc3-cut.manifest.json

1) Structural dry-run (always; no live tag / private host required):
   - python3 scripts/smoke_rc3_cut.py --dry-run
   - bash scripts/validate_rc3_cut.sh
   Expect ok=true, tag=v0.0.1-rc3, public_edge_allow_tools=autonomy-edge,
   requires_live_tag_push=false, catalog_selfopt_pending_none=true.

2) CI-1004 release contract:
   - .github/workflows/release.yml accepts tag v0.0.1-rc3 (semver pre-release).
   - scripts/package_release.sh + scripts/validate_release_pipeline.sh present.
   - Pre-release omits :latest on GHCR/Hub (matches existing CI-1004 rule).

3) Live cut ONLY when operator credentials + intent are present:
   - git tag -a v0.0.1-rc3 -m "..." && git push origin v0.0.1-rc3
   - OR: gh workflow run release.yml -f dry_run=true -f tag=v0.0.1-rc3
   - If live tag push is absent, stop after structural dry-run and say so.
   - Never invent or commit secrets to force a publish.

4) Optional Cloud Run edge redeploy (still autonomy-edge):
   - IMAGE=ghcr.io/<owner>/symbotree:v0.0.1-rc3 \
       bash deploy/cloud-run/gcloud_deploy.sh --dry-run
   - Live redeploy is operator-owned; allowlist must remain autonomy-edge.
   - Secret id stays symbotree-mcp-rpc-token → SYMBOTREE_RPC_TOKEN.
   - Do NOT widen allowlist; do NOT set ALLOW_TOOLS=all.

5) Catalog closure:
   - Mark SELFOPT-1706 implemented in agents/tickets.yaml when DoD met.
   - Confirm no pending SELFOPT tickets remain; next-open advances to none
     for this epic (SELFOPT-1700 complete).

Report a short summary: structural dry-run result, whether live tag was
pushed or deferred, optional Cloud Run redeploy notes (autonomy-edge),
and catalog next-open / SELFOPT-1700 complete. Confirm public Cloud Run
remains autonomy-edge.
```

---

## Evidence cheat-sheet

| Step | Surface | Expect |
|------|---------|--------|
| Structural dry-run | `smoke_rc3_cut.py --dry-run` | `ok=true`, tag `v0.0.1-rc3` |
| Validate | `validate_rc3_cut.sh` | `SELFOPT-1706 validation OK` |
| Release workflow | `release.yml` | Tag pattern + dry_run dispatch |
| Package path | `package_release.sh` | Archive + SHA-256 |
| Optional package dry-run | `TAG=v0.0.1-rc3 validate_release_pipeline.sh` | No tag push |
| Optional edge redeploy | `gcloud_deploy.sh --dry-run` | `allow-tools=autonomy-edge` |
| Catalog | `agents/tickets.yaml` | 1706 implemented; no pending SELFOPT |

---

## Structural rehearsal (optional; no live tag)

```bash
python3 scripts/smoke_rc3_cut.py --dry-run
bash scripts/validate_rc3_cut.sh
```

Optional local packaging (still no live tag push):

```bash
bash scripts/validate_rc3_cut.sh --with-release
```

---

## Out of scope reminder

- Post-rc3 feature work / new SELFOPT tickets in this epic
- Widening public Cloud Run allowlist
- Setting `SYMBOTREE_ALLOW_TOOLS=all` on Cloud Run
- Force-push `main`
- Redoing SELFOPT-1704 / SELFOPT-1705 as feature work
- Full OVERSEER-1401/1402
- Replacing AUTONOMY-1501 soak
