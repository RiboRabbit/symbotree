# TINF-3101 | Host deps and bpftime bootstrap on tinf

**Type:** Implementation  
**Status:** Implemented (product mirror + infra apply on `tinf`)  
**Epic:** TINF-3100  
**Depends on:** TINF-2501, SETUP-004  
**Owner role:** Principal Architect  
**Plane:** **tinf only**

---

## 1. Goal

Extend the infra session workflow (`n1.yml` mirror → apply to tinf) so the
ephemeral host builds and installs the bpftime CLI + agent **before** the
daemon starts.

Today the workflow builds only the workspace `*-daemon` release binary. That is
why MCPOPS-3004 measured `bpftime_available=false`.

## 2. Deliverable (landed in mirror)

Updated [`docs/project-files/09-tinf/n1.yml`](../09-tinf/n1.yml):

1. Checkout source with `submodules: recursive` + depth 1 (pulls
   `third_party/bpftime`).
2. Install runner apt packages aligned with SETUP-004 Dev Container deps
   (`cmake`, `clang`, `libelf-dev`, `libboost-all-dev`, `llvm`/`llvm-dev`, …).
3. Cache `${SYMBOTREE_BPFTIME_HOME}` (`/home/runner/.bpftime`) and
   `work/third_party/bpftime/build` keyed by submodule SHA / pinned ref.
4. Run `scripts/bootstrap_bpftime.sh` with `SYMBOTREE_BPFTIME_STRICT=1`.
5. Fail the job if `bpftime` / `libbpftime-agent.so` are missing or help smoke
   fails.

Job env: `SYMBOTREE_BPFTIME_HOME=/home/runner/.bpftime`,
`SYMBOTREE_BPFTIME_REF=v0.2.0`.

Do **not** add a product-repo GitHub Actions workflow for this.

## 3. Infra apply

Applied to the infra repo sole workflow via Contents API:

- Commit: https://github.com/RiboRabbit/tinf/commit/4517f146f370f677939681fa952db7ee26eac0b9
- SHA: `4517f146f370f677939681fa952db7ee26eac0b9`
- Path: `.github/workflows/n1.yml` (byte-identical to product mirror)

## 4. Invariants

- No hardcoded product/org/repo names in the workflow YAML.
- Product CI untouched.
- Public Cloud Run allowlist unchanged.
- Keep MCPOPS-3004 honesty path intact for non-tinf / CLI-absent hosts.
- Daemon `PATH` wiring for live MCP detection is **TINF-3102** (this ticket only
  installs artifacts + exports `SYMBOTREE_BPFTIME_HOME` to `GITHUB_ENV`).

## 5. Definition of Done

- [x] Mirror `n1.yml` installs bpftime artifacts under `SYMBOTREE_BPFTIME_HOME`
- [x] Infra apply landed on tinf (commit SHA in catalog notes)
- [x] Catalog marks TINF-3101 `implemented`; `next_open` → TINF-3102
