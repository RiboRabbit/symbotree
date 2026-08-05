# TINF-3101 | Host deps and bpftime bootstrap on tinf

**Type:** Implementation  
**Status:** Pending  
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

## 2. Deliverable

Update [`docs/project-files/09-tinf/n1.yml`](../09-tinf/n1.yml) (then apply the
same bytes to the infra repo sole workflow):

1. Checkout / init `third_party/bpftime` (submodule depth 1; nested submodules
   best-effort as in `scripts/bootstrap_bpftime.sh`).
2. Install runner apt packages required by SETUP-004 / upstream bpftime
   (at minimum: `cmake`, `g++`, `libelf-dev`, `libboost-all-dev`, plus LLVM/Clang
   as needed for the pinned `SYMBOTREE_BPFTIME_REF`).
3. Run `scripts/bootstrap_bpftime.sh` from the source `work/` tree with
   `SYMBOTREE_BPFTIME_HOME` set (default `$HOME/.bpftime`).
4. Cache strategy: cache `~/.bpftime` and the bpftime cmake build tree keyed by
   bpftime ref + runner OS — avoid full rebuild on every dispatch when possible.
5. Fail the job if artifacts are missing after bootstrap
   (`bpftime` executable + `libbpftime-agent.so`).

Do **not** add a product-repo GitHub Actions workflow for this.

## 3. Invariants

- No hardcoded product/org/repo names in the workflow YAML.
- Product CI untouched.
- Public Cloud Run allowlist unchanged.
- Keep MCPOPS-3004 honesty path intact for non-tinf / CLI-absent hosts.

## 4. Definition of Done

- [ ] Mirror `n1.yml` installs bpftime artifacts under `SYMBOTREE_BPFTIME_HOME`
- [ ] Infra apply landed on tinf (commit SHA recorded in catalog notes)
- [ ] Catalog marks TINF-3101 `implemented`; `next_open` → TINF-3102
