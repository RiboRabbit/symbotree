#!/usr/bin/env bash
# CTXPACK-1802 — structural validation for Cursor default-on packing +
# session token accounting.
#
# Checks local mcp.json / example / dashboard snippet, agent rules + prompt
# pack + runbook, allowlist edge invariants (pack_context in autonomy, absent
# from autonomy-edge), secret hygiene, and the offline session accounting
# harness (session_reduction_ratio >= 0.40). Never requires a live daemon,
# private host, GPU, or Cloud Run call.
#
# Optional live gate (local plane only; never print token values):
#   SYMBOTREE_REMOTE_URL=http://127.0.0.1:8741 SYMBOTREE_RPC_TOKEN=… \
#     bash scripts/validate_session_accounting.sh --live
#
# Usage:
#   bash scripts/validate_session_accounting.sh
#   bash scripts/validate_session_accounting.sh --live
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

LIVE=0
for arg in "$@"; do
  case "${arg}" in
    --live) LIVE=1 ;;
    -h|--help)
      sed -n '2,20p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
  esac
done

fail=0
note() { echo "==> $*"; }
ok() { echo "    ok: $*"; }
bad() { echo "    FAIL: $*" >&2; fail=1; }

note "runbook + prompt pack (CTXPACK-1802)"
DOC="docs/project-files/08-ctxpack/CTXPACK-1802-cursor-default-on.md"
PACK="docs/project-files/08-ctxpack/CTXPACK-1802-agent-prompt-pack.md"
if [[ -f "${DOC}" ]] \
  && grep -q 'CTXPACK-1802' "${DOC}" \
  && grep -q 'pack_context' "${DOC}" \
  && grep -q 'comprehend' "${DOC}" \
  && grep -q 'session_reduction_ratio' "${DOC}" \
  && grep -q '0\.40\|>=40%\|≥40%' "${DOC}" \
  && grep -q 'autonomy-edge' "${DOC}" \
  && grep -q 'cursor_remote_mcp.py' "${DOC}" \
  && grep -q '127\.0\.0\.1:8741' "${DOC}" \
  && grep -q 'approx_cl100k' "${DOC}" \
  && grep -q 'samples/benchmark' "${DOC}"; then
  ok "${DOC}"
else
  bad "missing or incomplete ${DOC}"
fi
if [[ -f "${PACK}" ]] \
  && grep -q 'pack_context' "${PACK}" \
  && grep -q 'comprehend' "${PACK}" \
  && grep -q 'H_node' "${PACK}" \
  && grep -q 'schema_ref\|symbotree-stream-schema-v1' "${PACK}" \
  && grep -qi 'raw-cat\|Never raw' "${PACK}"; then
  ok "${PACK}"
else
  bad "missing or incomplete ${PACK}"
fi

note "agent rules (.cursor/rules)"
RULES=".cursor/rules/ctxpack-pack-context.mdc"
if [[ -f "${RULES}" ]] \
  && grep -q 'pack_context' "${RULES}" \
  && grep -q 'comprehend' "${RULES}" \
  && grep -q 'H_node' "${RULES}" \
  && grep -q 'schema_ref\|symbotree-stream-schema-v1' "${RULES}"; then
  ok "${RULES}"
else
  bad "missing or incomplete ${RULES}"
fi

note "Cursor local MCP config (split --url argv, no Cloud Run)"
check_mcp_json() {
  local path="$1"
  local key="${2:-symbotree-local-pack}"
  python3 - "${path}" "${key}" <<'PY'
import json, sys
path, key = sys.argv[1], sys.argv[2]
data = json.loads(open(path, encoding="utf-8").read())
if "mcpServers" in data:
    srv = (data.get("mcpServers") or {}).get(key) or {}
else:
    srv = data if data.get("command") else (data.get(key) or {})
args = srv.get("args") or []
env = srv.get("env") or {}
url = ""
if "--url" in args:
    i = args.index("--url")
    if i + 1 < len(args):
        url = str(args[i + 1])
ok = (
    srv.get("command") == "python3"
    and len(args) >= 3
    and any(isinstance(a, str) and a.endswith("scripts/cursor_remote_mcp.py") for a in args)
    and args.count("--url") == 1
    and not any(isinstance(a, str) and a.startswith("--url ") for a in args)
    and (url.startswith("http://127.0.0.1:") or url.startswith("http://localhost:"))
    and "run.app" not in url
    and "SYMBOTREE_RPC_TOKEN" in env
)
sys.exit(0 if ok else 1)
PY
}

EXAMPLE="docs/project-files/08-ctxpack/cursor-mcp-local-pack.json.example"
SNIPPET="docs/project-files/08-ctxpack/cursor-mcp-dashboard-local.snippet.json"
if [[ -f ".cursor/mcp.json" ]] && check_mcp_json ".cursor/mcp.json"; then
  ok ".cursor/mcp.json local pack + split --url"
else
  bad ".cursor/mcp.json missing local pack contract"
fi
if [[ -f "${EXAMPLE}" ]] && check_mcp_json "${EXAMPLE}"; then
  ok "${EXAMPLE}"
else
  bad "${EXAMPLE} missing split-args local contract"
fi
if [[ -f "${SNIPPET}" ]] && check_mcp_json "${SNIPPET}"; then
  ok "${SNIPPET}"
else
  bad "${SNIPPET} missing dashboard local contract"
fi

note "allowlist: pack_context in autonomy; absent from autonomy-edge"
ALLOW="crates/symbotree-daemon/src/allowlist.rs"
if [[ -f "${ALLOW}" ]] \
  && grep -q 'pack_context' "${ALLOW}" \
  && python3 - "${ALLOW}" <<'PY'
import sys
text = open(sys.argv[1], encoding="utf-8").read()
def block(marker):
    if marker not in text:
        return ""
    return text.split(marker, 1)[1].split("];", 1)[0]
edge = block("pub const AUTONOMY_EDGE_TOOLS")
auto = block("pub const AUTONOMY_READONLY_TOOLS")
expected = [
    "query_ast_node","run_sast_scan","list_probe_targets","list_stale_objects",
    "list_telemetry_events","drain_probe_telemetry","list_heal_queue","list_promote_status",
]
ok = (
    '"pack_context"' in auto
    and '"pack_context"' not in edge
    and all(f'"{t}"' in edge for t in expected)
    and edge.count('"') // 2 == len(expected)
)
sys.exit(0 if ok else 1)
PY
then
  ok "autonomy has pack_context; edge list unchanged"
else
  bad "allowlist edge/autonomy pack_context contract broken"
fi

note "secret hygiene (no plaintext tokens in ctxpack artifacts)"
if ! rg -n --hidden -g '!target/**' -g '!.git/**' \
  -e 'SYMBOTREE_RPC_TOKEN\s*=\s*['\''\"][^'\''\"]{8,}' \
  -e '-----BEGIN (RSA |EC )?PRIVATE KEY-----' \
  -e 'Bearer [A-Za-z0-9_\-]{16,}' \
  .cursor/mcp.json \
  .cursor/rules/ctxpack-pack-context.mdc \
  docs/project-files/08-ctxpack/ \
  scripts/session_token_accounting.py \
  scripts/smoke_session_accounting.py \
  scripts/validate_session_accounting.sh 2>/dev/null; then
  ok "no plaintext token / key patterns in CTXPACK-1802 artifacts"
else
  bad "secret-looking literals found in CTXPACK-1802 artifacts"
fi

note "session accounting harness (offline DoD)"
if python3 scripts/session_token_accounting.py --quiet > /tmp/ctxpack1802-accounting.json; then
  python3 - <<'PY'
import json, sys
r = json.load(open("/tmp/ctxpack1802-accounting.json", encoding="utf-8"))
ok = (
    r.get("ok") is True
    and r.get("session_reduction_ratio", 0) + 1e-12 >= 0.40
    and r.get("file_body_reduction_ratio", 0) + 1e-12 >= 0.75
    and r.get("context_loss") is False
    and r.get("tokenizer") == "approx_cl100k_offline"
)
print(f"    session_reduction_ratio={r.get('session_reduction_ratio'):.4f}")
print(f"    file_body_reduction_ratio={r.get('file_body_reduction_ratio'):.4f}")
print(f"    context_loss={r.get('context_loss')}")
sys.exit(0 if ok else 1)
PY
  ok "session accounting DoD met"
else
  bad "session_token_accounting.py failed DoD"
fi

note "smoke_session_accounting.py --dry-run"
SMOKE_ARGS=(--dry-run)
if [[ "${LIVE}" -eq 1 ]]; then
  SMOKE_ARGS=(--live)
fi
if python3 scripts/smoke_session_accounting.py "${SMOKE_ARGS[@]}" > /tmp/ctxpack1802-smoke.json; then
  python3 - <<'PY'
import json, sys
r = json.load(open("/tmp/ctxpack1802-smoke.json", encoding="utf-8"))
sys.exit(0 if r.get("ok") is True else 1)
PY
  ok "smoke ok (live=${LIVE})"
else
  bad "smoke_session_accounting.py failed"
fi

if [[ "${fail}" -ne 0 ]]; then
  echo "CTXPACK-1802 validate FAILED" >&2
  exit 1
fi
echo "CTXPACK-1802 validate PASSED"
exit 0
