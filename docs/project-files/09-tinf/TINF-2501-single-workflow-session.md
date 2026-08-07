# TINF-2501 | Single workflow session (`n1.yml`)

**Type:** Implementation  
**Status:** Implemented (Symbotree catalog + mirror; infra apply landed on `tinf`)  
**Epic:** TINF-2500  
**Depends on:** TINF-2500  
**Owner role:** Principal Architect  

---

## 1. Deliverable

Canonical file (public infra repo only):

```text
.github/workflows/n1.yml
```

Mirror of the same bytes (for review / one-shot apply if the infra App grant
lags): [`n1.yml`](./n1.yml) in this docs folder. **Do not** copy it into the
product repo’s `.github/workflows/`.

---

## 2. Behavior

1. `workflow_dispatch` inputs: `source_repo` (optional `owner/name`), `ref`
   (default `main`), `hold_minutes` (default `360` / 6h; clamp 1..=360),
   `port` (default `8741`).
2. Resolve repo: input → else secret `DEFAULT_SOURCE_REPO` → else fail (never
   hardcode). UI description does not name the secret (avoids leaking it in the
   Run workflow dialog).
3. Require secrets `SOURCE_FETCH_TOKEN` + `MCP_BEARER_TOKEN`; fail fast if
   missing.
4. Checkout source into `work/` with the fetch secret (`submodules: recursive`
   for `third_party/bpftime` — **TINF-3101**).
5. **TINF-3101:** install bpftime build deps; cache `~/.bpftime` + cmake build
   tree; run `scripts/bootstrap_bpftime.sh` (`SYMBOTREE_BPFTIME_STRICT=1`); fail
   if CLI/agent artifacts missing.
6. Discover the workspace `*-daemon` package/bin via `cargo metadata` (no
   hardcoded product names); install Rust; cache cargo; `cargo build --release`;
   smoke `--help`.
7. Install Tailscale; ensure `/dev/net/tun`; start `tailscaled`; `tailscale up`
   (interactive / manual login); publish Tailscale IPv4.
8. **TINF-3102:** wire `SYMBOTREE_BPFTIME_HOME` + `PATH` (`GITHUB_PATH`); fail if
   `bpftime --help` boot smoke fails; start daemon with the same env.
9. Write bearer token file mode `0600`; start daemon on `${TS_IP}:${port}` with
   `--allow-tools all` (full private-plane catalog); `/health`; assert
   `/mcp/tools` non-empty and includes read + mutator markers
   (`query_ast_node`, `run_sast_scan`, `pack_context`, `execute_ast_surgery`,
   `attach_bpftime_probes`, `run_closed_loop`).
10. Print MCP base URL for the operator.
11. Hold with periodic `/health` until minutes elapse; always kill daemon and
    delete the token file (`trap` / `EXIT`).

Job: `timeout-minutes: 360`. Concurrency: `n1-ephemeral-session`
(`cancel-in-progress: true`).

---

## 3. Secrets & variables (names only)

| Kind | Name | Purpose |
|------|------|---------|
| Secret | `SOURCE_FETCH_TOKEN` | PAT / fine-grained token that can checkout the source `owner/name` |
| Secret | `MCP_BEARER_TOKEN` | Shared Bearer for the daemon and Cursor Desktop MCP client |
| Secret (optional) | `DEFAULT_SOURCE_REPO` | Default `owner/name` when the `source_repo` input is empty |

Set these on the **infra** repo (Actions secrets), not in git.

---

## 4. Dispatch

```bash
# Infra repo:
gh workflow run n1.yml \
  --repo <infra-owner>/<infra-name> \
  -f source_repo=<source-owner>/<source-name> \
  -f ref=main \
  -f hold_minutes=360 \
  -f port=8741
```

Open the job log → complete the Tailscale auth URL → note the printed
`MCP base URL` (`http://<TS_IP>:<port>`).

---

## 5. Connect Cursor Desktop over Tailscale

Desktop must be on the same tailnet. **Prefer the stdio bridge** (required when
CLOUD-1609 `SYMBOTREE_WORKSPACE_SESSION` is on — n1 prints the id). Bare HTTP
MCP cannot stage agent `/workspace` bytes into the daemon session mirror.

```bash
# Values printed by the n1 hold step:
export SYMBOTREE_PRIVATE_PLANE_URL=http://<TS_IP>:<port>
export SYMBOTREE_RPC_TOKEN=<MCP_BEARER_TOKEN value>
export SYMBOTREE_WORKSPACE_SESSION=n1-<GITHUB_RUN_ID>
```

```json
{
  "mcpServers": {
    "symbotree-private-plane": {
      "command": "python3",
      "args": [
        "${workspaceFolder}/scripts/cursor_remote_mcp.py",
        "--url",
        "${env:SYMBOTREE_PRIVATE_PLANE_URL}"
      ],
      "env": {
        "SYMBOTREE_RPC_TOKEN": "${env:SYMBOTREE_RPC_TOKEN}",
        "SYMBOTREE_WORKSPACE_SESSION": "${env:SYMBOTREE_WORKSPACE_SESSION}",
        "SYMBOTREE_AGENT_WORKSPACE": "${workspaceFolder}"
      }
    }
  }
}
```

Legacy bare HTTP (no session staging — expect `fs_identity=plane_split`):

```json
{
  "mcpServers": {
    "symbotree-private-plane": {
      "url": "http://<TS_IP>:<port>",
      "headers": {
        "Authorization": "Bearer <MCP_BEARER_TOKEN value>"
      }
    }
  }
}
```

Smoke: `GET /health` and authenticated `GET /mcp/tools` (or `tools/list`) show
the full private-plane catalog (including mutators such as
`execute_ast_surgery`). With session + bridge, `pack_context` stamps
`fs_identity=session` / `detection=workspace_session`.

---

## 6. Apply mirror → infra repo (operator)

When the Cursor GitHub App (or a PAT) can write the infra repo:

```bash
CONTENT_B64="$(base64 -w0 docs/project-files/09-tinf/n1.yml)"
gh api --method PUT "/repos/<infra-owner>/<infra-name>/contents/.github/workflows/n1.yml" \
  -f message='TINF-2501: add n1 ephemeral Tailscale MCP session workflow' \
  -f content="${CONTENT_B64}"
```

Infra repo must contain **only** that workflow file for this ticket.

---

## 7. Invariants

- No hardcoded product / org / repo names in the workflow YAML.
- Explicit `--allow-tools all` on this **private** Tailscale plane (full catalog).
- Public Cloud Run edge stay `autonomy-edge`; never `SYMBOTREE_ALLOW_TOOLS=all`
  on the public edge.
- No `act` packaging in this ticket.
- No product-repo CI changes.
