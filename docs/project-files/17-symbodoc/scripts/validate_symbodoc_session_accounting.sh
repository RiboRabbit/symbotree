#!/usr/bin/env bash
# SYMBODOC-3809 — docs session token accounting validator.
#
# Dual of scripts/validate_session_accounting.sh. Structural + metric gates
# on the committed SYMBODOC-3809-session-report.json. Never requires a live
# daemon, GPU, or Cloud Run call.
#
# Usage:
#   bash docs/project-files/17-symbodoc/scripts/validate_symbodoc_session_accounting.sh
#   bash docs/project-files/17-symbodoc/scripts/validate_symbodoc_session_accounting.sh --structural
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
cd "${ROOT}"

STRUCTURAL_ONLY=0
for arg in "$@"; do
  case "${arg}" in
    --structural) STRUCTURAL_ONLY=1 ;;
    -h|--help)
      sed -n '2,12p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
  esac
done

fail=0
note() { echo "==> $*"; }
ok() { echo "    ok: $*"; }
bad() { echo "    FAIL: $*" >&2; fail=1; }

REPORT="docs/project-files/17-symbodoc/SYMBODOC-3809-session-report.json"
TASKS="samples/symbodoc/session/session-tasks.json"
HARNESS="crates/symbotree-daemon/src/symbodoc_session.rs"
BIN="crates/symbotree-daemon/src/bin/symbodoc_session_accounting.rs"
ALLOW="crates/symbotree-daemon/src/allowlist.rs"

note "task list + harness sources exist"
if [[ -f "${TASKS}" ]] && python3 - <<'PY'
import json, pathlib, sys
root = pathlib.Path(".")
tasks = json.loads((root / "samples/symbodoc/session/session-tasks.json").read_text(encoding="utf-8"))
ts = tasks.get("tasks") or []
if len(ts) != 12:
    print("need 12 tasks, got", len(ts), file=sys.stderr)
    sys.exit(1)
needed = {
    "samples/symbodoc/openapi-only.json",
    "samples/symbodoc/md-only.md",
    "samples/symbodoc/mixed-conflict/openapi.json",
    "samples/symbodoc/mixed-conflict/README.md",
}
covered = {p for t in ts for p in t.get("paths", [])}
missing = sorted(needed - covered)
if missing:
    print("uncovered fixtures:", missing, file=sys.stderr)
    sys.exit(1)
if any("ask about the API" in (t.get("user_message") or "") for t in ts):
    print("placeholder user_message", file=sys.stderr)
    sys.exit(1)
PY
then
  ok "${TASKS} has 12 concrete turns over samples/symbodoc"
else
  bad "task list missing or incomplete"
fi

if [[ -f "${HARNESS}" && -f "${BIN}" ]]; then
  ok "harness + bin present"
else
  bad "missing ${HARNESS} or ${BIN}"
fi

note "allowlist.rs byte-stable vs origin/main; no STREAM prefix edits; mcp_tools_new=0"
if git diff --quiet origin/main -- "${ALLOW}" 2>/dev/null; then
  ok "${ALLOW} empty diff vs origin/main"
else
  bad "${ALLOW} changed vs origin/main"
fi
if git diff origin/main -- crates/symbotree-stream/src/benchmark.rs | grep -E 'CACHE_LINE_068|<<<STREAM_BODY>>>' >/dev/null 2>&1; then
  bad "STREAM prefix appears edited"
else
  ok "no STREAM-304 prefix edits in this diff"
fi
if grep -n 'docs_comprehend\|docs_cite\|docs_verify' crates/symbotree-daemon/src/mcp.rs >/dev/null; then
  bad "new docs_* mode names in mcp.rs"
else
  ok "mcp.rs has no docs_* mode names"
fi

note "committed report JSON contracts"
if [[ ! -f "${REPORT}" ]]; then
  bad "missing ${REPORT} — run the harness before committing"
else
  python3 - "${REPORT}" <<'PY' || fail=1
import json, sys
path = sys.argv[1]
report = json.loads(open(path, encoding="utf-8").read())
required = [
    "codec_version", "schema_prefix_docs_tokens", "delta_frac", "card_p95",
    "session_reduction_ratio", "stretch_target_met", "break_even_turn",
    "short_session", "must_recall", "unsupported_rate", "baseline_pages_per_turn",
    "meets_session_target", "dual_baseline_ok", "tool_schema_delta",
    "ttft_raw_us", "ttft_stream_us", "thermal_reduction_ratio",
    "cite_kv_occupancy", "vant_hoff_pi", "kraft_ok", "honesty", "mcp_tools_new",
    "ppr_wired", "freshness_soak_stale_must", "joules_reported",
]
missing = [k for k in required if k not in report]
if missing:
    print("    FAIL: missing fields:", missing, file=sys.stderr)
    sys.exit(1)
blob = json.dumps(report)
low = blob.lower()
if "landauer" in low:
    print("    FAIL: Landauer keys present", file=sys.stderr)
    sys.exit(1)
if any(k in report for k in ("joules", "landauer_joules", "arrhenius_joules")):
    print("    FAIL: joules energy keys present", file=sys.stderr)
    sys.exit(1)
if report.get("joules_reported") is not False:
    print("    FAIL: joules_reported must be false", file=sys.stderr)
    sys.exit(1)
if report.get("mcp_tools_new") != 0:
    print("    FAIL: mcp_tools_new != 0", file=sys.stderr)
    sys.exit(1)
if report.get("ppr_wired") is not False:
    print("    FAIL: ppr_wired must be false", file=sys.stderr)
    sys.exit(1)
s = report.get("schema_prefix_docs_tokens") or 0
if s > 400:
    print(f"    FAIL: schema_prefix_docs_tokens {s} > 400", file=sys.stderr)
    sys.exit(1)
card = report.get("card_p95") or 0
if card > 16:
    print(f"    FAIL: card_p95 {card} > 16", file=sys.stderr)
    sys.exit(1)
if report.get("clamped_replies", 1) != 0:
    print("    FAIL: clamped_replies != 0", file=sys.stderr)
    sys.exit(1)
if report.get("context_loss_silent_must", 1) != 0:
    print("    FAIL: context_loss silent MUST != 0", file=sys.stderr)
    sys.exit(1)
hat = report.get("baseline_pages_per_turn") or 0
rho = float(report.get("session_reduction_ratio") or 0)
dual = bool(report.get("dual_baseline_ok"))
meets = bool(report.get("meets_session_target"))
stretch = bool(report.get("stretch_target_met"))
if (hat >= 2) != dual:
    print(f"    FAIL: dual_baseline_ok={dual} but hat_p={hat}", file=sys.stderr)
    sys.exit(1)
if hat >= 2 and rho < 0.40 and meets:
    print(f"    FAIL: cooked floor: rho={rho} < 0.40 but meets_session_target=true", file=sys.stderr)
    sys.exit(1)
if stretch and rho < 0.70:
    print(f"    FAIL: claiming stretch>=0.70 when rho={rho}", file=sys.stderr)
    sys.exit(1)
if report.get("tool_schema_delta", 999) > 80:
    print("    FAIL: tool_schema_delta > 80", file=sys.stderr)
    sys.exit(1)
soak = report.get("freshness_soak_stale_must") or {}
if "3806" not in str(soak.get("source", "")):
    print("    FAIL: freshness_soak_stale_must must cite 3806", file=sys.stderr)
    sys.exit(1)
if "measured" in str(soak.get("honesty", "")).lower() and "3809" in str(soak.get("honesty", "")):
    if "did not" not in str(soak.get("honesty", "")).lower():
        print("    FAIL: do not relabel 3806 soak as 3809-measured", file=sys.stderr)
        sys.exit(1)
if report.get("tokenizer") != "approx_cl100k_offline":
    print("    FAIL: tokenizer must be approx_cl100k_offline", file=sys.stderr)
    sys.exit(1)
print("    ok: report field + honesty contracts")
PY
fi

if [[ "${STRUCTURAL_ONLY}" -eq 1 ]]; then
  if [[ "${fail}" -ne 0 ]]; then
    echo "SYMBODOC-3809 structural validation FAILED" >&2
    exit 1
  fi
  echo "SYMBODOC-3809 structural validation passed"
  exit 0
fi

note "offline harness reproduces the committed report contracts"
if command -v cargo >/dev/null 2>&1; then
  tmp="$(mktemp -t symbodoc-3809-XXXX).json"
  if cargo run -q -p symbotree-daemon --bin symbotree-symbodoc-session-accounting -- \
      --root "${ROOT}" --report "${tmp}" >/dev/null; then
    python3 - "${tmp}" "${REPORT}" <<'PY' || fail=1
import json, sys
got = json.loads(open(sys.argv[1], encoding="utf-8").read())
committed = json.loads(open(sys.argv[2], encoding="utf-8").read())
keys = [
    "session_reduction_ratio", "baseline_pages_per_turn", "schema_prefix_docs_tokens",
    "card_p95", "mcp_tools_new", "meets_session_target", "dual_baseline_ok",
    "clamped_replies", "context_loss_silent_must",
]
for k in keys:
    if got.get(k) != committed.get(k) and k == "session_reduction_ratio":
        if abs(float(got[k]) - float(committed[k])) > 1e-9:
            print(f"    FAIL: {k} harness={got[k]} committed={committed[k]}", file=sys.stderr)
            sys.exit(1)
    elif got.get(k) != committed.get(k) and k != "session_reduction_ratio":
        print(f"    FAIL: {k} harness={got[k]} committed={committed[k]}", file=sys.stderr)
        sys.exit(1)
print("    ok: harness reproduces committed headline fields")
PY
  else
    bad "harness binary failed"
  fi
  rm -f "${tmp}"
else
  bad "cargo not on PATH"
fi

if [[ "${fail}" -ne 0 ]]; then
  echo "SYMBODOC-3809 session accounting validation FAILED" >&2
  exit 1
fi
echo "SYMBODOC-3809 session accounting validation passed"
exit 0
