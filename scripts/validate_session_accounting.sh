#!/usr/bin/env bash
# CTXPACK-1802 — Cursor default-on integration + session token accounting.
#
# Structural validation of the delivery path (.cursor/mcp.json local stdio
# entry, local bridge, agent rules, prompt pack, docs) plus the offline
# session accounting harness: >=40% total-session reduction with
# context_loss=false, per-file STREAM-304 reduction still >=75%, the
# CTXPACK-1801 pack_context contract unchanged, and the public Cloud Run
# autonomy-edge tool list untouched.
#
# Never requires a live daemon, a private host, a GPU, or a Cloud Run call.
#
# Usage:
#   bash scripts/validate_session_accounting.sh              # structural + harness
#   bash scripts/validate_session_accounting.sh --structural # skip cargo run
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

STRUCTURAL_ONLY=0
for arg in "$@"; do
  case "${arg}" in
    --structural) STRUCTURAL_ONLY=1 ;;
    -h|--help)
      sed -n '2,17p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
  esac
done

fail=0
note() { echo "==> $*"; }
ok() { echo "    ok: $*"; }
bad() { echo "    FAIL: $*" >&2; fail=1; }

SESSION_TARGET="0.40"
FILE_TARGET="0.75"
REPORT="docs/project-files/08-ctxpack/CTXPACK-1802-session-report.json"

note "Cursor default-on config (.cursor/mcp.json local stdio entry)"
CONFIG=".cursor/mcp.json"
BRIDGE="scripts/cursor_local_mcp.py"
if [[ -f "${CONFIG}" ]] \
  && python3 - "${CONFIG}" <<'PY'
import json, sys
servers = (json.load(open(sys.argv[1], encoding="utf-8")).get("mcpServers") or {})
local = servers.get("symbotree-local") or {}
args = " ".join(local.get("args") or [])
env = local.get("env") or {}
ok = (
    bool(local)
    and local.get("command") in ("python3", "python")
    and "cursor_local_mcp.py" in args
    and "${workspaceFolder}" in args
    and "--url" not in args
    and "https://" not in args
    and "symbotree-cloud-run" in servers
    and all(not v or v.startswith("${") for v in env.values())
)
sys.exit(0 if ok else 1)
PY
then
  ok "${CONFIG} symbotree-local stdio entry (no tunnel, no plaintext token)"
else
  bad "${CONFIG} missing a valid symbotree-local stdio entry"
fi

if [[ -f "${BRIDGE}" && -x "${BRIDGE}" ]] \
  && grep -q 'open_unix_connection' "${BRIDGE}" \
  && grep -q 'symbotreed' "${BRIDGE}" \
  && grep -q 'tools/call' "${BRIDGE}" \
  && grep -q -- '--print-config' "${BRIDGE}" \
  && grep -q -- '--probe' "${BRIDGE}" \
  && grep -q 'probe_local_soak' "${BRIDGE}" \
  && grep -q 'scope_pack_session' "${BRIDGE}" \
  && grep -q 'default_session_id' "${BRIDGE}" \
  && ! grep -q 'asyncio.start_server' "${BRIDGE}"; then
  ok "${BRIDGE} bridges stdio MCP onto the workspace daemon socket"
else
  bad "${BRIDGE} missing or not a stdio→UNIX-socket bridge over symbotreed"
fi

note "agent rules + prompt pack"
RULES=".cursor/rules/symbotree-pack-context.mdc"
PACK="docs/project-files/08-ctxpack/CTXPACK-1802-agent-prompt-pack.md"
DOC="docs/project-files/08-ctxpack/CTXPACK-1802-cursor-default-on-session-accounting.md"
if [[ -f "${RULES}" ]] \
  && grep -qi 'alwaysApply: true' "${RULES}" \
  && grep -q 'comprehend' "${RULES}" \
  && grep -q 'H_node' "${RULES}" \
  && grep -q 'symbotree-stream-schema-v1' "${RULES}" \
  && grep -q 'clamped' "${RULES}" \
  && grep -q 'R1b' "${RULES}" \
  && grep -q 'break-even' "${RULES}" \
  && grep -q 'autonomy-edge' "${RULES}"; then
  ok "${RULES}"
else
  bad "missing or incomplete ${RULES}"
fi

if [[ -f "${PACK}" ]] \
  && grep -q 'NEVER RAW-READ' "${PACK}" \
  && grep -q 'EXACTLY ONE H_node' "${PACK}" \
  && grep -q 'R1b KNOW WHEN PACKING COSTS MORE' "${PACK}" \
  && grep -q 'symbotree-stream-schema-v1' "${PACK}" \
  && grep -q 'validate_session_accounting.sh' "${PACK}" \
  && grep -q 'smoke_cursor_default_on.py' "${PACK}" \
  && grep -q 'autonomy-edge' "${PACK}"; then
  ok "${PACK}"
else
  bad "missing or incomplete ${PACK}"
fi

if [[ -f "${DOC}" ]] \
  && grep -q 'session_reduction_ratio' "${DOC}" \
  && grep -q 'context_loss' "${DOC}" \
  && grep -q 'session-tasks.json' "${DOC}" \
  && grep -q 'approx_cl100k' "${DOC}" \
  && grep -q 'autonomy-edge' "${DOC}" \
  && grep -q '40%' "${DOC}" \
  && grep -q '75%' "${DOC}"; then
  ok "${DOC}"
else
  bad "missing or incomplete ${DOC}"
fi

note "benchmark task list covers the STREAM-304 suite"
if python3 - <<'PY'
import json, pathlib, sys
root = pathlib.Path(".")
tasks = json.loads((root / "samples/benchmark/session/session-tasks.json").read_text(encoding="utf-8"))
covered = {p for t in tasks.get("tasks", []) for p in t.get("paths", [])}
fixtures = [l.strip() for l in (root / "samples/benchmark/MANIFEST.txt").read_text(encoding="utf-8").splitlines() if l.strip()]
missing = [f for f in fixtures if f not in covered]
if missing or len(tasks.get("tasks", [])) < 10:
    print("uncovered fixtures:", missing, file=sys.stderr)
    sys.exit(1)
PY
then
  ok "samples/benchmark/session/session-tasks.json covers all 10 fixtures"
else
  bad "task list does not cover the STREAM-304 fixture suite"
fi

note "CTXPACK-1801 contract + public Cloud Run edge invariants unchanged"
ALLOW="crates/symbotree-daemon/src/allowlist.rs"
PLATFORM="crates/symbotree-daemon/src/platform.rs"
if [[ -f "${ALLOW}" && -f "${PLATFORM}" ]] \
  && grep -q 'AUTONOMY_EDGE_TOOLS' "${ALLOW}" \
  && grep -q 'fn pack_context_comprehend(' "${PLATFORM}" \
  && grep -q 'fn pack_context_edit(' "${PLATFORM}" \
  && grep -q 'fn apply_response_budget_clamp(' "${PLATFORM}" \
  && grep -q 'DEFAULT_RESPONSE_BUDGET_TOKENS' "${PLATFORM}" \
  && grep -q 'PACK_SCHEMA_PREFIX_REF' "${PLATFORM}" \
  && python3 - "${ALLOW}" <<'PY'
import re, sys
text = open(sys.argv[1], encoding="utf-8").read()
edge = re.search(r"AUTONOMY_EDGE_TOOLS[^=]*=\s*&\[(.*?)\];", text, re.DOTALL)
autonomy = re.search(r"AUTONOMY_READONLY_TOOLS[^=]*=\s*&\[(.*?)\];", text, re.DOTALL)
edge_tools = sorted(re.findall(r'"([a-z_]+)"', edge.group(1) if edge else ""))
expected = sorted([
    "query_ast_node", "run_sast_scan", "list_probe_targets", "list_stale_objects",
    "list_telemetry_events", "drain_probe_telemetry", "list_heal_queue",
    "list_promote_status",
])
ok = (
    edge_tools == expected
    and '"pack_context"' not in (edge.group(1) if edge else "")
    and '"pack_context"' in (autonomy.group(1) if autonomy else "")
)
sys.exit(0 if ok else 1)
PY
then
  ok "pack_context stays off autonomy-edge; edge tool list unchanged"
else
  bad "pack_context contract or public edge allowlist changed"
fi

note "structural default-on smoke"
SMOKE="scripts/smoke_cursor_default_on.py"
if python3 "${SMOKE}" --dry-run >/tmp/ctxpack-1802-smoke.json 2>/tmp/ctxpack-1802-smoke.err; then
  if grep -q '"ok": true' /tmp/ctxpack-1802-smoke.json \
    && grep -q '"mode": "dry-run-mock"' /tmp/ctxpack-1802-smoke.json \
    && grep -q '"cursor_default_on_smoke": true' /tmp/ctxpack-1802-smoke.json \
    && grep -q '"pack_context_on_edge": false' /tmp/ctxpack-1802-smoke.json \
    && grep -q '"public_edge_allow_tools": "autonomy-edge"' /tmp/ctxpack-1802-smoke.json \
    && grep -q '"widens_public_cloud_run": false' /tmp/ctxpack-1802-smoke.json \
    && grep -q '"requires_live_daemon": false' /tmp/ctxpack-1802-smoke.json; then
    ok "dry-run default-on smoke passed"
  else
    bad "dry-run smoke report incomplete"
    cat /tmp/ctxpack-1802-smoke.json >&2 || true
  fi
else
  bad "dry-run default-on smoke failed"
  cat /tmp/ctxpack-1802-smoke.err >&2 || true
  cat /tmp/ctxpack-1802-smoke.json >&2 || true
fi

if [[ "${STRUCTURAL_ONLY}" -eq 1 ]]; then
  note "session accounting harness skipped (--structural)"
  if [[ -f "${REPORT}" ]]; then
    python3 "${SMOKE}" --dry-run --with-report "${REPORT}" >/dev/null \
      && ok "committed report artifact still meets the DoD" \
      || bad "committed report artifact misses the DoD"
  fi
else
  note "session accounting harness (offline; no GPU / daemon / Cloud Run)"
  HARNESS_JSON="/tmp/ctxpack-1802-session.json"
  if cargo run --quiet -p symbotree-daemon --bin symbotree-session-accounting -- \
      --root . --report "${HARNESS_JSON}" >/dev/null 2>/tmp/ctxpack-1802-harness.err; then
    if python3 - "${HARNESS_JSON}" "${SESSION_TARGET}" "${FILE_TARGET}" <<'PY'
import json, sys
report = json.loads(open(sys.argv[1], encoding="utf-8").read())
session_target, file_target = float(sys.argv[2]), float(sys.argv[3])
stream = report.get("stream_304") or {}
# CTXPACK-1902: the economics must be measured, not implied — and the
# break-even has to be early enough for the always-applied rules to be honest.
economics = report.get("economics") or {}
short = economics.get("short_session") or {}
break_even = economics.get("break_even_turn")
checks = {
    "session_reduction": float(report.get("session_reduction_ratio", 0.0)) >= session_target,
    "context_loss_false": report.get("context_loss") is False,
    "file_reduction": float(stream.get("min_file_reduction_ratio", 0.0)) >= file_target,
    "file_context_loss": stream.get("context_loss_errors") == 0,
    "schema_prefix_once": report.get("schema_prefix_emissions") == 1,
    "no_clamped_replies": report.get("clamped_replies") == 0,
    "tokenizer_reused": report.get("tokenizer") == "approx_cl100k_offline",
    "task_count_frozen": report.get("task_count") == 12,
    "fixture_count_frozen": stream.get("file_count") == 10,
    "break_even_measured": isinstance(break_even, int) and 1 <= break_even <= 4,
    "first_turn_premium_measured": int(economics.get("first_turn_premium_tokens", 0)) > 0,
    "first_call_threshold_measured": int(
        economics.get("first_call_break_even_raw_tokens", 0)
    )
    > 0,
    "short_session_reported": short.get("task_count") == 1
    and short.get("file_read_count") == 1
    and short.get("packed_costs_more") is True
    and float(short.get("session_reduction_ratio", 0.0)) < 0.0,
    "offline": report.get("requires_live_daemon") is False
    and report.get("requires_gpu") is False
    and report.get("requires_network") is False,
    "verdict": report.get("ok") is True,
}
failed = [k for k, v in checks.items() if not v]
print(
    "session_reduction_ratio={:.4f} cached_billed={:.4f} no_cache_floor={:.4f} "
    "min_file_reduction={:.4f} context_loss={}".format(
        report.get("session_reduction_ratio", 0.0),
        report.get("cached_prefix_billed_reduction_ratio", 0.0),
        report.get("billed_prompt_reduction_ratio", 0.0),
        stream.get("min_file_reduction_ratio", 0.0),
        report.get("context_loss"),
    )
)
print(
    "first_turn_premium={} break_even_turn={} cumulative_net_at_end={} "
    "first_call_break_even_raw_tokens={} short_session_ratio={:.4f}".format(
        economics.get("first_turn_premium_tokens"),
        break_even,
        economics.get("cumulative_net_tokens_at_end"),
        economics.get("first_call_break_even_raw_tokens"),
        float(short.get("session_reduction_ratio", 0.0)),
    )
)
if failed:
    print("failed checks:", failed, file=sys.stderr)
    sys.exit(1)
PY
    then
      ok "session accounting meets the CTXPACK-1800 DoD"
    else
      bad "session accounting missed the DoD"
    fi
    if [[ -f "${REPORT}" ]] \
      && python3 - "${HARNESS_JSON}" "${REPORT}" <<'PY'
import json, sys
fresh = json.loads(open(sys.argv[1], encoding="utf-8").read())
committed = json.loads(open(sys.argv[2], encoding="utf-8").read())
# The committed artifact must stay reproducible: same tokenizer, same task
# list, same headline metrics.
ok = (
    fresh.get("tokenizer") == committed.get("tokenizer")
    and fresh.get("task_count") == committed.get("task_count")
    and abs(
        float(fresh.get("session_reduction_ratio", 0.0))
        - float(committed.get("session_reduction_ratio", -1.0))
    )
    < 1e-9
)
sys.exit(0 if ok else 1)
PY
    then
      ok "committed report artifact reproduces the fresh run"
    else
      bad "committed ${REPORT} does not reproduce the fresh harness run"
    fi
  else
    bad "session accounting harness failed to run"
    cat /tmp/ctxpack-1802-harness.err >&2 || true
  fi
fi

note "secret hygiene (no plaintext credentials in CTXPACK-1802 surfaces)"
if rg -n --glob '!**/target/**' \
  -e "(?i)SYMBOTREE_RPC_TOKEN\\s*[=:]\\s*['\"][^'\"$}{]{8,}" \
  -e '-----BEGIN (?:RSA |EC )?PRIVATE KEY-----' \
  "${CONFIG}" "${BRIDGE}" "${RULES}" "${PACK}" "${DOC}" \
  samples/benchmark/session/ \
  scripts/smoke_cursor_default_on.py \
  scripts/validate_session_accounting.sh \
  2>/dev/null; then
  bad "plaintext secret patterns found"
else
  ok "no plaintext secret assignments in CTXPACK-1802 surfaces"
fi

if [[ "${fail}" -ne 0 ]]; then
  echo "CTXPACK-1802 validation FAILED" >&2
  exit 1
fi
echo "CTXPACK-1802 validation OK"
