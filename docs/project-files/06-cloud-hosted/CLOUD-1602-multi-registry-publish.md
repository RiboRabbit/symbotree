# CLOUD-1602 | Multi-Registry Publish (GHCR Primary + Docker Hub Private Mirror)

**Type:** CI / registry packaging  
**Status:** Implemented  
**Epic:** CLOUD-1600  
**Depends on:** CI-1004 (GHCR image / `release.yml`), CLOUD-1601 ADR  
**Owner role:** Principal Architect  

---

## 1. Verdict

CI-1004 already publishes the multi-arch runtime image to **GHCR** (`ghcr.io/<owner>/symbotree:{tag,latest}`). CLOUD-1602 adds an **optional** private Docker Hub mirror path that activates only when GitHub Actions secrets `DOCKERHUB_USERNAME` and `DOCKERHUB_TOKEN` are both present.

| Role | Registry | Image | Failure policy |
|------|----------|-------|----------------|
| **Primary** | `ghcr.io` | `ghcr.io/<owner>/symbotree:{tag,latest}` | Required for release success |
| **Optional mirror** | Docker Hub (private) | `docker.io/<DOCKERHUB_USERNAME>/symbotree:{tag,latest}` | Hub failure **must not** fail the GHCR release |

This matches CLOUD-1601 decision **D1** (GHCR primary; Hub optional pull mirror).

---

## 2. How it works

### Live semver tag push (`vX.Y.Z` / `vX.Y.Z-*`)

`.github/workflows/release.yml` job `docker`:

1. Build/push multi-arch image to GHCR (unchanged CI-1004 path).
2. Detect Hub secrets without printing values:
   - if `DOCKERHUB_USERNAME` **and** `DOCKERHUB_TOKEN` are non-empty → Hub mirror enabled
   - else → skip Hub steps; GHCR-only release still succeeds
3. When enabled: `docker/login-action` to `docker.io`, then mirror the already-published GHCR tags to Hub via `docker buildx imagetools create` (manifest copy; no second full build).
4. Hub login/mirror steps use `continue-on-error: true` so transient Hub outages or rate limits do not break the release job after GHCR succeeded.

`:latest` is mirrored only for non-pre-release tags (same rule as GHCR / CI-1004).

### Dry-run (no Hub publish)

```bash
# Local structural + tag-name validation (no docker login, no Hub push)
bash scripts/validate_release_pipeline.sh

# Optional local image build still GHCR-agnostic / no push
bash scripts/validate_release_pipeline.sh --with-docker

# Actions dry-run
gh workflow run release.yml -f dry_run=true -f tag=v0.0.1-rc1
```

Dry-run prints the Hub image names that a live release *would* mirror (using `DOCKERHUB_USERNAME` if set in the environment, otherwise the ADR example user `riborabbit` for naming checks only). It never calls `docker login` and never pushes to Hub.

---

## 3. Operator setup (human)

**Do not paste PATs into chat, tickets, or PR bodies.**

1. Revoke any Docker Hub PAT that was ever pasted into chat; create a least-privilege PAT (single private repo Read/Write/Delete).
2. Create a **private** Docker Hub repository `<user>/symbotree` (or let the first push create it under a private plan).
3. Store credentials only as GitHub Actions repository secrets:
   - `DOCKERHUB_USERNAME` — Hub username (also the image namespace)
   - `DOCKERHUB_TOKEN` — Hub access token / PAT
4. Re-run a live release (or wait for the next semver tag). Confirm GHCR tags first; Hub mirror is best-effort.
5. Agents must **not** run interactive `docker login` or write credentials into the workspace.

---

## 4. Secret hygiene (non-negotiable)

Aligned with CLOUD-1601 **D8**:

- Never commit `DOCKERHUB_TOKEN`, GCP keys, or MCP bearer tokens.
- Workflows may *reference* `${{ secrets.DOCKERHUB_* }}`; they must not echo secret values.
- Docs may name the secret **keys**; they must not contain secret **values**.
- Rotating a leaked Hub PAT is an operator action outside this ticket.

---

## 5. Validation surfaces

| Surface | What it proves |
|---------|----------------|
| `scripts/validate_release_pipeline.sh` | Workflow contains optional Hub mirror wiring; Hub tag/name patterns validate; GHCR path still present when Hub secrets absent |
| LangGraph `multi_registry` node | Concurrent dry-run checks: workflow Hub schema, tag names, secret hygiene, docs presence |
| Live `release.yml` | GHCR publish; optional Hub mirror when secrets exist |

---

## 6. Out of scope (later tickets)

- **CLOUD-1603** — Cloud Run service deploy / `$PORT` entrypoint
- **CLOUD-1604** — Secret Manager MCP token wiring
- **CLOUD-1605** — Cursor HTTPS pack
- **CLOUD-1606** — Live dress rehearsal
- Interactive `docker login` in agents
- Public unauthenticated MCP
- Replacing AUTONOMY-1501 soak

---

## 7. Acceptance (CLOUD-1602 DoD)

- [x] Optional Docker Hub mirror path in `release.yml` when both Hub Actions secrets exist
- [x] Dry-run validates Hub tags/names without publishing
- [x] GHCR remains primary; Hub failure does not break GHCR release (`continue-on-error` on Hub steps)
- [x] Docs under `docs/project-files/06-cloud-hosted/` aligned with CLOUD-1601 ADR
- [x] No plaintext tokens in repo; no interactive docker login required for agents
- [x] Catalog marks CLOUD-1602 implemented; next open advances to CLOUD-1603

---

## 8. References

- ADR: [`CLOUD-1601-hosted-mcp-adr.md`](./CLOUD-1601-hosted-mcp-adr.md) (D1 registry, D8 secrets)
- Epic: [`CLOUD-1600-dockerhub-cloud-run-cursor-mcp.md`](./CLOUD-1600-dockerhub-cloud-run-cursor-mcp.md)
- CI-1004: `.github/workflows/release.yml`, `Dockerfile`, `scripts/validate_release_pipeline.sh`
- Catalog: `agents/tickets.yaml` (phase 7 / CLOUD-1602)
