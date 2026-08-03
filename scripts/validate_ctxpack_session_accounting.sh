#!/usr/bin/env bash
# CTXPACK-1802 — structural + offline session accounting validation.
#
# Checks local Cursor MCP config, agent rules / prompt pack, pack_context
# contract preservation, secret hygiene, edge invariants, then runs the
# STREAM-304-backed session harness (no GPU / live host / Cloud Run).
#
# Usage:
#   bash scripts/validate_ctxpack_session_accounting.sh
#   bash scripts/validate_ctxpack_session_accounting.sh --structural-only
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

STRUCTURAL_ONLY=0
for arg in "$@"; do
  case "${arg}" in
    --structural-only) STRUCTURAL_ONLY=1 ;;
    -h|--help)
      sed -n '1,12p' "$0"
      exit 0
      ;;
  esac
done

fail=0
note() { echo "==> $*"; }
ok() { echo "    ok: $*"; }
bad() { echo "    FAIL: $*" >&2; fail=1; }

note "local Cursor MCP config (.cursor/mcp.json)"
MCP=".cursor/mcp.json"
if [[ -f "${MCP}" ]] \
  && grep -q 'mcpServers' "${MCP}" \
  && grep -q 'cursor_remote_mcp.py' "${MCP}" \
  && grep -q '127.0.0.1:8741' "${MCP}" \
  && grep -q 'SYMBOTREE_RPC_TOKEN' "${MCP}" \
  && ! grep -q 'symbotreed-mcp-54204228771.us-central1.run.app' "${MCP}"; then
  ok "${MCP} → local stdio bridge (not public Cloud Run)"
else
  bad "missing or unsafe ${MCP}"
fi

note "agent rules + prompt pack + task list"
for f in \
  ".cursor/rules/ctxpack-pack-context.mdc" \
  "docs/project-files/08-ctxpack/CTXPACK-1802-session-accounting.md" \
  "docs/project-files/08-ctxpack/CTXPACK-1802-agent-prompt-pack.md" \
  "docs/project-files/08-ctxpack/benchmark-task-list.md" \
  "docs/project-files/08-ctxpack/cursor-mcp-local.json.example" \
  "docs/project-files/08-ctxpack/cursor-dashboard-mcp.snippet.md"
do
  if [[ -f "${f}" ]]; then
    ok "${f}"
  else
    bad "missing ${f}"
  fi
done

note "comprehend-default / never-raw-cat / schema_ref markers"
RULES=".cursor/rules/ctxpack-pack-context.mdc"
PROMPT="docs/project-files/08-ctxpack/CTXPACK-1802-agent-prompt-pack.md"
if grep -qi 'comprehend' "${RULES}" \
  && grep -q 'H_node' "${RULES}" \
  && grep -qi 'raw-cat\|Never raw' "${RULES}" \
  && grep -q 'symbotree-stream-schema-v1' "${RULES}" \
  && grep -qi 'comprehend' "${PROMPT}"; then
  ok "agent rules + prompt pack contracts"
else
  bad "agent rules / prompt pack missing comprehend/edit/schema markers"
fi

note "pack_context contract unchanged (CTXPACK-1801)"
if grep -q 'name: "pack_context"' crates/symbotree-daemon/src/mcp.rs \
  && grep -q 'apply_response_budget_clamp' crates/symbotree-daemon/src/platform.rs \
  && grep -q 'DEFAULT_RESPONSE_BUDGET_TOKENS: usize = 8_000' crates/symbotree-daemon/src/platform.rs \
  && grep -q 'PACK_SCHEMA_PREFIX_REF' crates/symbotree-daemon/src/platform.rs \
  && grep -q 'pack_context' crates/symbotree-daemon/src/allowlist.rs; then
  ok "pack_context + budget clamp + schema prefix still present"
else
  bad "CTXPACK-1801 pack_context contract markers missing"
fi

note "public Cloud Run autonomy-edge unchanged"
ALLOW="crates/symbotree-daemon/src/allowlist.rs"
if python3 - <<'PY'
from pathlib import Path
text = Path("crates/symbotree-daemon/src/allowlist.rs").read_text()
block = text.split("pub const AUTONOMY_EDGE_TOOLS", 1)[1].split(";", 1)[0]
raise SystemExit(0 if "pack_context" not in block else 1)
PY
then
  ok "pack_context absent from AUTONOMY_EDGE_TOOLS"
else
  bad "pack_context leaked into AUTONOMY_EDGE_TOOLS"
fi

note "secret hygiene on CTXPACK-1802 surfaces"
if ! grep -RInE "SYMBOTREE_RPC_TOKEN[[:space:]]*=[[:space:]]*['\"][^'\"]{8,}" \
  .cursor/mcp.json docs/project-files/08-ctxpack scripts/session_token_account.py \
  scripts/smoke_ctxpack_session_accounting.py scripts/validate_ctxpack_session_accounting.sh \
  2>/dev/null; then
  ok "no plaintext RPC token assignments"
else
  bad "plaintext token assignment detected"
fi

note "structural smoke"
if python3 scripts/smoke_ctxpack_session_accounting.py >/tmp/ctxpack-1802-smoke.json; then
  if grep -q '"ok": true' /tmp/ctxpack-1802-smoke.json; then
    ok "structural smoke passed"
  else
    bad "structural smoke report not ok"
    cat /tmp/ctxpack-1802-smoke.json >&2 || true
  fi
else
  bad "structural smoke failed"
  cat /tmp/ctxpack-1802-smoke.json >&2 || true
fi

if [[ "${STRUCTURAL_ONLY}" -eq 0 ]]; then
  note "offline session accounting harness (STREAM-304 approx_cl100k)"
  if python3 scripts/session_token_account.py --json-out /tmp/ctxpack-1802-account.json \
    >/tmp/ctxpack-1802-account.stdout 2>/tmp/ctxpack-1802-account.err; then
    if python3 - <<'PY'
import json
from pathlib import Path
r = json.loads(Path("/tmp/ctxpack-1802-account.json").read_text())
assert r.get("ok") is True, r
assert r.get("session_reduction_ratio", 0) >= 0.40, r
assert r.get("file_body_reduction_ratio", 0) >= 0.75, r
assert r.get("context_loss") is False, r
assert r.get("task_count") == 10, r
assert r.get("tokenizer") == "approx_cl100k_offline", r
assert r.get("widens_public_cloud_run") is False, r
print(
    "session_reduction_ratio={:.4f} file_body={:.4f}".format(
        r["session_reduction_ratio"], r["file_body_reduction_ratio"]
    )
)
PY
    then
      ok "session accounting DoD met"
    else
      bad "session accounting DoD failed"
      cat /tmp/ctxpack-1802-account.json >&2 || true
    fi
  else
    bad "session_token_account.py failed"
    cat /tmp/ctxpack-1802-account.err >&2 || true
    cat /tmp/ctxpack-1802-account.stdout >&2 || true
  fi
else
  note "skipping session harness (--structural-only)"
fi

if [[ "${fail}" -ne 0 ]]; then
  echo "CTXPACK-1802 validation FAILED" >&2
  exit 1
fi
echo "CTXPACK-1802 validation OK"
