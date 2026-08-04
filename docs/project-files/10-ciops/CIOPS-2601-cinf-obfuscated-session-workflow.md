# CIOPS-2601 | `cinf` obfuscated session workflow

**Type:** Implementation  
**Status:** Pending (infra file present on `cinf`; Symbotree catalog + mirror +
contract docs land in this ticket; `ci-ops` tool wiring is CIOPS-2602/2603)  
**Epic:** CIOPS-2600  
**Depends on:** CIOPS-2600, TINF-2501  
**Owner role:** Principal Architect  

---

## 1. Deliverable

Canonical file (**`cinf` only**):

```text
.github/workflows/n1.yml
```

Obfuscated mirror (for review / re-apply): [`n1.yml`](./n1.yml) in this folder.
**Do not** copy it into the product repo’s `.github/workflows/`.

---

## 2. Contract (matches current `cinf` / TINF spine)

| Item | Rule |
|------|------|
| Contents of `cinf` | Only this workflow file |
| Trigger | `workflow_dispatch` |
| UI labels | Obfuscated (`.` / `p1`…`p4` / `j1` / `s*`) |
| Hold default | **360** minutes (6h); clamp 1..=360 |
| Job timeout | `timeout-minutes: 360` |
| Concurrency | Single-flight; cancel-in-progress |
| Network | Manual Tailscale login; publish TS IPv4 |
| MCP | Bearer-authenticated listen on `${TS_IP}:${port}` |
| Source build | Checkout configurable `owner/name` into `work/`; build daemon |

Today’s live `cinf` file still starts the daemon with `--allow-tools all`
(legacy copy of the ntg/tinf spine). **CIOPS-2603** switches that session to
the `ci-ops` allowlist once CIOPS-2602 lands the Actions tools.

---

## 3. Secrets / vars (names as used on `cinf` today)

| Kind | Name | Purpose |
|------|------|---------|
| Secret | `NTG_FETCH` | Token that can checkout the source `owner/name` |
| Secret | `NTG_AUTH` | MCP Bearer shared with Desktop |
| Variable (optional) | `NTG_SRC` | Default `owner/name` when input `p1` is empty |

CIOPS-2603 may add an Actions-scoped secret (name TBD in that ticket) for
dispatch/list/cancel; values never in git.

---

## 4. Operator dispatch

```bash
gh workflow run n1.yml --repo <cinf-owner>/<cinf-name>
# optional inputs p1/p2/p3/p4 (source / ref / hold / port)
```

Open the job log → complete Tailscale auth → note printed `URL=http://<TS_IP>:<port>`.

---

## 5. Desktop (after CIOPS-2603)

```json
{
  "mcpServers": {
    "symbotree-ci-ops": {
      "url": "http://<TS_IP>:<port>",
      "headers": {
        "Authorization": "Bearer <NTG_AUTH value>"
      }
    }
  }
}
```

Architect rule: use **`symbotree-ci-ops`** only for GitHub Actions; use
`symbotree-private-plane` (`tinf`) for code/AST/heal.

---

## 6. Invariants

- No product / org / repo names required in cleartext UI strings.
- `cinf` stays workflow-only.
- Public edge stays `autonomy-edge`.
