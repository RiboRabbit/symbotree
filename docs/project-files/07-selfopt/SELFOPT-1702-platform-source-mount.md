# SELFOPT-1702 | Platform Source Mount & Fixture Pack

**Type:** Ops runbook + private-plane fixture pack  
**Status:** Implemented  
**Epic:** SELFOPT-1700  
**Depends on:** SELFOPT-1701 (private Cursor MCP control plane)  
**Owner role:** Principal Architect  

---

## 1. Verdict

The private Cursor MCP control plane (SELFOPT-1701) must see **real** repo
paths so MCP `query_ast_node` / `run_sast_scan` (and later closed-loop) can
analyze heal fixtures and first-party crates. Public Cloud Run stays a slim
`autonomy-edge` image with only `/work/samples/hello/hello.py` — **no**
requirement to ship `crates/` or the heal/bootstrap pack on the public edge.

| Surface | Source layout | Role |
|---------|---------------|------|
| Public Cloud Run edge | `/work/samples/hello/hello.py` only | Inspection dress rehearsal (CLOUD-1606) |
| Private control plane | Full checkout (or documented subset) | Self-opt / heal analyze paths |

Aligned with CLOUD-1601 ADR **D2/D3** (edge vs soak) and SELFOPT-1700 §2.2
(source-mount gap). Reuses SELFOPT-1701 start/smoke plane + existing
`samples/heal-queue/` + `samples/bootstrap/` fixtures.

---

## 2. Mount layout (path contracts)

All paths below are relative to the private-plane **workspace root**
(`SYMBOTREE_WORKSPACE`, default: repo checkout root).

### Required directories

| Path | Purpose |
|------|---------|
| `samples/heal-queue/` | Heal-queue inject fixtures (known bug, SAST JSON, …) |
| `samples/bootstrap/` | Bootstrap / self-host sample sources |
| `crates/` | First-party platform crates (or documented subset) |

### Canonical probe paths (DoD)

| Kind | Relative path | MCP tools |
|------|---------------|-----------|
| Heal fixture | `samples/heal-queue/known_bug.rs` | `query_ast_node`, `run_sast_scan` |
| Platform crate | `crates/symbotree-daemon/src/allowlist.rs` | `query_ast_node`, `run_sast_scan` |

Additional heal/bootstrap members (present under the dirs above, not all
required for the smoke DoD):

- `samples/heal-queue/poisoned_bug.c`, `sast_findings.json`, …
- `samples/bootstrap/inefficient_sort_parser.cpp`, `self_host_multipass.cpp`

Machine-readable manifest:
[`deploy/private-plane/source-mount.manifest.json`](../../../deploy/private-plane/source-mount.manifest.json)

---

## 3. Host profiles

### A. Local laptop

1. Checkout symbotree (workspace root = clone root).
2. `bash scripts/prepare_private_plane_source_mount.sh`
3. `bash scripts/start_private_mcp_plane.sh` (SELFOPT-1701)
4. Smoke (structural without daemon; live when plane up):

```bash
python3 scripts/smoke_source_mount.py --dry-run
# Live (private plane only — never paste tokens):
export SYMBOTREE_REMOTE_URL="http://127.0.0.1:8741"
export SYMBOTREE_RPC_TOKEN="…"   # from artifacts/private-plane/rpc.token
python3 scripts/smoke_source_mount.py
```

Daemon cwd / path args should resolve under the workspace root so MCP
`path` arguments match the relative contracts above (absolute paths under
the same root are also fine).

### B. GCE (recommended private host)

1. Provision VM; clone/checkout to e.g. `/opt/symbotree` (or `$HOME/symbotree`).
2. Export workspace:

```bash
export SYMBOTREE_WORKSPACE=/opt/symbotree
bash scripts/prepare_private_plane_source_mount.sh --workspace "$SYMBOTREE_WORKSPACE"
```

3. Start private plane from that checkout (cwd = workspace):

```bash
cd "$SYMBOTREE_WORKSPACE"
bash scripts/start_private_mcp_plane.sh --listen 127.0.0.1:8741
```

4. SSH tunnel per SELFOPT-1701 / `deploy/private-plane/ssh_tunnel.example.sh`.
5. Cursor bridge `--url http://127.0.0.1:8741` + env token; MCP paths use
   workspace-relative contracts (or absolute under `/opt/symbotree/...`).

Optional bind-mount when the checkout lives elsewhere:

```bash
# Example: host path → container/VM workdir used by the daemon
# -v /data/symbotree:/work/symbotree
export SYMBOTREE_WORKSPACE=/work/symbotree
```

### C. Soak / Actions runner (optional)

AUTONOMY-1501 soak already checks out the repo. Point
`SYMBOTREE_WORKSPACE` at the Actions workspace (or soak artifact tree that
includes `samples/heal-queue`, `samples/bootstrap`, and `crates/`), run
`prepare_private_plane_source_mount.sh`, then attach Cursor via the
SELFOPT-1701 listen/tunnel path. Does **not** replace the 5h soak contract.

---

## 4. Fixture pack (what gets mounted)

The pack is **not** a separate tarball in-repo — it is the checked-in
fixture directories plus a first-party crate path, verified by:

| Script | Role |
|--------|------|
| `scripts/prepare_private_plane_source_mount.sh` | Assert dirs/files; write `source-mount.json` under artifact dir |
| `scripts/smoke_source_mount.py` | Dry-run mock + optional live `query_ast_node` / `run_sast_scan` |
| `scripts/validate_source_mount.sh` | Docs + manifest + Dockerfile slim edge + dry-run |

`prepare` writes (under `--artifact-dir`, default
`artifacts/private-plane`):

| File | Purpose |
|------|---------|
| `source-mount.json` | Workspace root, required paths, probe paths, edge-slim note |
| `source-mount.env` | `SYMBOTREE_WORKSPACE=…` for operator sourcing (no secrets) |

---

## 5. Public Cloud Run invariant (unchanged)

Dockerfile runtime stage continues to ship **only**:

```text
/work/samples/hello/hello.py
```

Do **not** `COPY` full `crates/` or `samples/heal-queue/` into the public
Cloud Run image for this ticket. Edge dress rehearsal (CLOUD-1606) stays on
the hello fixture. Private plane mounts the full tree on the soak host.

Allowlist remains `autonomy-edge`. Never set `SYMBOTREE_ALLOW_TOOLS=all` on
Cloud Run.

Public edge URL (inspection only; do not widen):

`https://symbotreed-mcp-54204228771.us-central1.run.app`

Secret id (name only): `symbotree-mcp-rpc-token` → `SYMBOTREE_RPC_TOKEN`.

---

## 6. Validation surfaces (no private host required)

| Surface | What it proves |
|---------|----------------|
| `scripts/smoke_source_mount.py --dry-run` | Local fixture/crate presence + mock MCP query/SAST on both probe paths; Dockerfile stays slim |
| `scripts/validate_source_mount.sh` | Docs + manifest + prepare + dry-run + secret hygiene + edge slim |
| LangGraph `source_mount` node | Concurrent structural checks (no live private host) |
| Optional live | `SYMBOTREE_REMOTE_URL` + `SYMBOTREE_RPC_TOKEN` → private plane |

```bash
# Structural (CI / agents without private host):
python3 scripts/smoke_source_mount.py --dry-run
bash scripts/validate_source_mount.sh

# Operator live (private plane with workspace mounted):
export SYMBOTREE_REMOTE_URL="http://127.0.0.1:8741"
export SYMBOTREE_RPC_TOKEN="…"
python3 scripts/smoke_source_mount.py
# or:
bash scripts/validate_source_mount.sh --live
```

Live asserts:

1. `tools/list` includes `query_ast_node` + `run_sast_scan`
2. Both tools succeed on ≥1 heal fixture path and ≥1 crate path
3. Report marks `source_mount_smoke` (not Cloud Run edge dress rehearsal)

---

## 7. Secret hygiene

1. Never commit `rpc.token`, MCP/GCP/Docker secrets, or paste them into PRs/chat.
2. `source-mount.json` / `source-mount.env` contain paths only — no tokens.
3. Public edge continues to inject via Secret Manager (`symbotree-mcp-rpc-token`).

---

## 8. Out of scope

- SELFOPT-1703 MCP gap tools (architect-inventory / self-optimize / host-parse)
- SELFOPT-1704 full heal iteration
- SELFOPT-1705 / 1706 gates / rc3
- Widening public Cloud Run to `all` or shipping full `crates/` on the edge image
- Replacing AUTONOMY-1501 soak
- Changing CLOUD-1601 ADR decisions
- Storing secrets in git

---

## 9. Acceptance (DoD)

- [x] Documented/scripted platform source mount + fixture pack on private plane
- [x] `query_ast_node` / `run_sast_scan` proven on ≥1 heal fixture + ≥1 crate path
      (structural dry-run OK without host; optional live when env present)
- [x] Public Cloud Run autonomy-edge invariants unchanged (no full-tree image bloat)
- [x] LangGraph `source_mount` async validation node (mount docs, fixture presence, path contracts)

---

## 10. References

- Epic: [`SELFOPT-1700-cursor-platform-self-optimize.md`](./SELFOPT-1700-cursor-platform-self-optimize.md)
- Private plane: [`SELFOPT-1701-private-cursor-mcp-plane.md`](./SELFOPT-1701-private-cursor-mcp-plane.md)
- Edge dress rehearsal: [`../06-cloud-hosted/CLOUD-1606-live-dress-rehearsal.md`](../06-cloud-hosted/CLOUD-1606-live-dress-rehearsal.md)
- ADR: [`../06-cloud-hosted/CLOUD-1601-hosted-mcp-adr.md`](../06-cloud-hosted/CLOUD-1601-hosted-mcp-adr.md)
- Heal fixtures: `samples/heal-queue/`
- Bootstrap fixtures: `samples/bootstrap/`
- Manifest: `deploy/private-plane/source-mount.manifest.json`
- Prepare: `scripts/prepare_private_plane_source_mount.sh`
- Smoke: `scripts/smoke_source_mount.py`
- Validate: `scripts/validate_source_mount.sh`
