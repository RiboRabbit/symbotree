# SELFOPT-1706 | Pre-Release Cut `v0.0.1-rc3`

**Type:** Cursor-operator cut playbook + structural release contracts  
**Status:** Implemented  
**Epic:** SELFOPT-1700  
**Depends on:** SELFOPT-1705 (gate evidence & promote discipline)  
**Owner role:** Principal Architect  

---

## 1. Verdict

After SELFOPT-1701..1705 land on `main` via PR/CI, operators cut pre-release
**`v0.0.1-rc3`** through the existing CI-1004 `release.yml` path:

```text
SELFOPT-1701..1705 merges on main
        │
        ▼
git tag v0.0.1-rc3 → push tag
        │
        ▼
CI-1004 .github/workflows/release.yml
  → package archives + SHA-256
  → GitHub Release (prerelease)
  → GHCR image :v0.0.1-rc3 (no :latest for pre-release)
  → optional Docker Hub mirror (CLOUD-1602; continue-on-error)
        │
        ▼
Optional Cloud Run edge redeploy (still autonomy-edge)
        │
        ▼
Catalog: SELFOPT-1700 complete / next-open = none
```

Prefer a documented Cursor-operator cut pack + structural dry-run/validate
(no live private host / live tag push required when absent). Do **not**
implement post-rc3 feature work here.

| Surface | Role |
|---------|------|
| CI-1004 `release.yml` | Tag-triggered build / release / GHCR |
| `scripts/package_release.sh` | Archive + SHA-256 packaging |
| `scripts/validate_release_pipeline.sh` | Local dry-run when live tag absent |
| Optional Cloud Run redeploy | Mirror edge image; keep `autonomy-edge` |
| Catalog | Mark SELFOPT-1700 complete; no pending SELFOPT tickets |

Aligned with SELFOPT-1700 §5 (1706 acceptance), CI-1004, and CLOUD-1601 ADR
D2/D6/D7 (public edge remains inspection-only).

---

## 2. Release lineage notes

| Tag | Meaning |
|-----|---------|
| `v0.0.1-rc1` | Initial runtime / CI-1004 release path |
| `v0.0.1-rc2` | Dress-rehearsal fixture (CLOUD-1606 era) |
| `v0.0.1-rc3` | First Cursor-driven heal iteration release (SELFOPT-1700) |

`rc3` ships after the private-plane heal iteration path (1701..1705) is
documented, structurally validated, and merged — it does **not** require
re-running a live heal mutation on the cut agent itself when structural
evidence already exists.

---

## 3. Cut playbook (live tag when operator ready)

Prerequisites:

1. `main` contains merged SELFOPT-1701..1705 (and this cut pack).
2. Gate evidence from SELFOPT-1705 is green on the iteration PR(s).
3. Operator has permission to push tags / trigger `release.yml`.
4. No plaintext tokens in chat/PR; Secret Manager id remains
   `symbotree-mcp-rpc-token` → `SYMBOTREE_RPC_TOKEN` on Cloud Run.

Live cut:

```bash
# From a clean main tip that includes SELFOPT-1701..1706:
git checkout main
git pull origin main
git tag -a v0.0.1-rc3 -m "Symbotree v0.0.1-rc3: first Cursor-driven heal iteration"
git push origin v0.0.1-rc3
# release.yml runs on the tag; prerelease=true because tag contains '-'
```

Workflow-dispatch dry-run (no publish; useful when tag push is deferred):

```bash
gh workflow run release.yml -f dry_run=true -f tag=v0.0.1-rc3
```

Local structural / packaging dry-run (no live tag / no GHCR push):

```bash
TAG=v0.0.1-rc3 bash scripts/validate_release_pipeline.sh
# or structural-only SELFOPT-1706 pack:
python3 scripts/smoke_rc3_cut.py --dry-run
bash scripts/validate_rc3_cut.sh
```

**Invariant:** Never set `SYMBOTREE_ALLOW_TOOLS=all` on Cloud Run. Never
widen public Cloud Run beyond `autonomy-edge`. Never force-push `main`.
Never store plaintext tokens in git.

---

## 4. Optional Cloud Run edge mirror / redeploy

After GHCR publishes `ghcr.io/<owner>/symbotree:v0.0.1-rc3`, operators **may**
redeploy the public edge so Cursor HTTPS inspection tracks the rc3 image.
Allowlist remains **`autonomy-edge` only** — do not widen.

```bash
# Print deploy command only (no GCP credentials required):
IMAGE=ghcr.io/<owner>/symbotree:v0.0.1-rc3 \
  bash deploy/cloud-run/gcloud_deploy.sh --dry-run

# Live redeploy (operator; requires gcloud auth + project + secret):
GCP_PROJECT=<project> \
  IMAGE=ghcr.io/<owner>/symbotree:v0.0.1-rc3 \
  bash deploy/cloud-run/gcloud_deploy.sh
```

Public edge contract (unchanged):

| Item | Value |
|------|-------|
| URL | `https://symbotreed-mcp-54204228771.us-central1.run.app` |
| Allowlist | `autonomy-edge` (inspection only) |
| Secret id | `symbotree-mcp-rpc-token` → `SYMBOTREE_RPC_TOKEN` |
| Denied | mutators / `ingest_heal_queue` / `run_closed_loop` (`-32003`) |

Private plane remains the mutation/heal surface (SELFOPT-1701).

---

## 5. Catalog closure

When this ticket's DoD is met:

- `SELFOPT-1706` status → `implemented`
- SELFOPT-1700 epic complete (phase 8 tickets all implemented)
- `catalog.next_open()` advances to **none** (no remaining pending SELFOPT
  tickets; no post-1706 SELFOPT work in this epic)

Structural checks in `smoke_rc3_cut.py` / LangGraph `rc3_cut` assert the
catalog marks 1706 implemented and that no pending SELFOPT tickets remain.

---

## 6. Scripted path (no Cursor / no live tag / no private host)

```bash
python3 scripts/smoke_rc3_cut.py --dry-run
bash scripts/validate_rc3_cut.sh
```

Optional packaging path (builds release binaries locally; still no tag push):

```bash
bash scripts/validate_rc3_cut.sh --with-release
# equivalent:
TAG=v0.0.1-rc3 bash scripts/validate_release_pipeline.sh
```

Machine-readable contracts:
[`deploy/private-plane/rc3-cut.manifest.json`](../../../deploy/private-plane/rc3-cut.manifest.json)

Agent prompt pack (ready-to-copy):
[`SELFOPT-1706-agent-prompt-pack.md`](./SELFOPT-1706-agent-prompt-pack.md)

---

## 7. Cursor Web operator prompt pack (summary)

Ready-to-copy full prompt:
[`SELFOPT-1706-agent-prompt-pack.md`](./SELFOPT-1706-agent-prompt-pack.md)

Fragment:

```text
Cut Symbotree pre-release v0.0.1-rc3 via CI-1004 release.yml after
SELFOPT-1701..1705 merges. Prefer structural dry-run
(smoke_rc3_cut.py --dry-run / validate_rc3_cut.sh) when live tag push is
absent. Optional Cloud Run redeploy stays autonomy-edge (never all).
Catalog marks SELFOPT-1700 complete; no pending SELFOPT tickets remain.
Private plane = mutation surface; public edge = inspection only.
Out of scope: post-rc3 feature work, widening Cloud Run, force-push main.
```

---

## 8. Validation (no live tag / private host required)

```bash
# Structural dry-run (CI / LangGraph):
python3 scripts/smoke_rc3_cut.py --dry-run
bash scripts/validate_rc3_cut.sh

# Optional local package dry-run (cargo build; no tag push):
bash scripts/validate_rc3_cut.sh --with-release
```

Dry-run asserts:

1. RC3 cut runbook + agent prompt pack present
2. Manifest contracts for tag `v0.0.1-rc3`, release.yml, package/validate scripts
3. Release lineage notes (rc1 / rc2 / rc3 meanings)
4. Optional Cloud Run redeploy remains `autonomy-edge`
5. Catalog marks SELFOPT-1706 implemented; no pending SELFOPT tickets
6. Secret hygiene (no plaintext tokens)

---

## 9. LangGraph

Async node `rc3_cut` (ticket-gated `SELFOPT-1706`) fans concurrent checks:
rc3 cut docs / prompt pack, release.yml + package-validate contracts,
catalog-closure / next-open none, autonomy-edge redeploy notes, and offline
validate/--dry-run — without requiring a live tag or private host.

---

## 10. Secret hygiene

1. Never commit `rpc.token`, MCP/GCP/Docker secrets, or paste them into PRs/chat.
2. Live Cloud Run continues Secret Manager `symbotree-mcp-rpc-token` (CLOUD-1604).
3. Cut scripts and manifests contain paths/contracts only — no tokens.
4. Tag push / `gh workflow run` use operator credentials outside the repo.

---

## 11. Out of scope

- Post–SELFOPT-1706 / post-rc3 feature creep
- Widening public Cloud Run to `all` or `autonomy`
- Setting `SYMBOTREE_ALLOW_TOOLS=all` on Cloud Run
- Force-push / silent mutate `main`
- Replacing AUTONOMY-1501 soak
- Changing CLOUD-1601 ADR decisions
- Disabling Z3/BMC/decoder gates
- Redoing SELFOPT-1704 / SELFOPT-1705
- Full OVERSEER-1401/1402 implementation
- Storing secrets in git
- Requiring a live private host for structural validate

---

## 12. Acceptance (DoD)

- [x] `v0.0.1-rc3` cut path documented/scripted via CI-1004 `release.yml`
      (structural dry-run when live tag push absent)
- [x] Optional Cloud Run edge redeploy notes remain `autonomy-edge`
- [x] Catalog marks SELFOPT-1700 complete / next-open advances appropriately
      (no remaining pending SELFOPT tickets)
- [x] Public Cloud Run `autonomy-edge` invariants unchanged
- [x] Structural dry-run / validate without live private host / live tag
- [x] LangGraph `rc3_cut` async validation node

---

## 13. References

- Epic: [`SELFOPT-1700-cursor-platform-self-optimize.md`](./SELFOPT-1700-cursor-platform-self-optimize.md)
- Gate evidence: [`SELFOPT-1705-gate-evidence-promote.md`](./SELFOPT-1705-gate-evidence-promote.md)
- Prompt pack: [`SELFOPT-1706-agent-prompt-pack.md`](./SELFOPT-1706-agent-prompt-pack.md)
- Release workflow: `.github/workflows/release.yml`
- Package: `scripts/package_release.sh`
- Release validate: `scripts/validate_release_pipeline.sh`
- Cloud Run deploy: `deploy/cloud-run/gcloud_deploy.sh`
- Manifest: `deploy/private-plane/rc3-cut.manifest.json`
- Smoke: `scripts/smoke_rc3_cut.py`
- Validate: `scripts/validate_rc3_cut.sh`
- ADR: [`../06-cloud-hosted/CLOUD-1601-hosted-mcp-adr.md`](../06-cloud-hosted/CLOUD-1601-hosted-mcp-adr.md)
- Allowlists: `crates/symbotree-daemon/src/allowlist.rs`
