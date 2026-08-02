#!/usr/bin/env bash
# AUTONOMY-1501 dry-run / local validation for the soak-deploy pipeline.
#
# Covers the DoD testing strategy when a full 5-hour Actions soak is not
# practical in the agent/CI loop:
#   1) Structural checks on .github/workflows/soak-deploy.yml + Dockerfile reuse
#   2) Short smoke soak (default 30s) with crash-inject restart coverage
#   3) Durable artifact assertions (summary.json, telemetry.jsonl, logs)
#
# Usage:
#   bash scripts/validate_soak_pipeline.sh
#   bash scripts/validate_soak_pipeline.sh --duration-seconds 60
#   bash scripts/validate_soak_pipeline.sh --skip-soak
#   SOAK_DURATION_SECONDS=45 bash scripts/validate_soak_pipeline.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

DURATION_SECONDS="${SOAK_DURATION_SECONDS:-30}"
ARTIFACT_DIR="${SOAK_ARTIFACT_DIR:-artifacts/soak-validate}"
SKIP_SOAK=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --duration-seconds)
      DURATION_SECONDS="$2"
      shift 2
      ;;
    --artifact-dir)
      ARTIFACT_DIR="$2"
      shift 2
      ;;
    --skip-soak)
      SKIP_SOAK=1
      shift
      ;;
    -h|--help)
      sed -n '2,16p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      echo "unknown argument: $1" >&2
      exit 2
      ;;
  esac
done

echo "==> soak-deploy workflow / CI-1004 reuse structural checks"
python3 - <<'PY'
from pathlib import Path
import sys

root = Path(".")
wf_path = root / ".github/workflows/soak-deploy.yml"
rel_path = root / ".github/workflows/release.yml"
df_path = root / "Dockerfile"
script = root / "scripts/soak_runtime.sh"

checks = []

def check(name: str, ok: bool) -> None:
    checks.append((name, ok))
    print(f"  [{'OK' if ok else 'FAIL'}] {name}")

check("soak-deploy.yml exists", wf_path.is_file())
check("release.yml exists (CI-1004)", rel_path.is_file())
check("Dockerfile exists (CI-1004)", df_path.is_file())
check("soak_runtime.sh exists", script.is_file())

wf = wf_path.read_text(encoding="utf-8") if wf_path.is_file() else ""
rel = rel_path.read_text(encoding="utf-8") if rel_path.is_file() else ""
df = df_path.read_text(encoding="utf-8") if df_path.is_file() else ""
sh = script.read_text(encoding="utf-8") if script.is_file() else ""

check("workflow_dispatch", "workflow_dispatch" in wf)
check("workflow_call reusable", "workflow_call" in wf)
check("default soak 300 minutes / 5h", "default: 300" in wf or "default: '300'" in wf)
check("short smoke override input", "soak_minutes" in wf)
check("health/restart language", "soak_runtime.sh" in wf and ("restart" in wf.lower() or "inject_crash" in wf))
check("artifact upload", "actions/upload-artifact" in wf)
check("ghcr reuse surface", "ghcr.io" in wf or "image_ref" in wf)
check("CI-1004 release mentions ghcr", "ghcr.io" in rel)
check("runtime ships symbotreed", "symbotreed" in df)
check("telemetry.jsonl emission", "telemetry.jsonl" in sh)
check("summary.json emission", "summary.json" in sh)
check("crash restart path", "restart" in sh and "inject-crash" in sh)

failed = [name for name, ok in checks if not ok]
if failed:
    print("structural checks failed:", ", ".join(failed), file=sys.stderr)
    sys.exit(1)
print("structural checks passed")
PY

if [[ "${SKIP_SOAK}" -eq 1 ]]; then
  echo "==> soak smoke skipped (--skip-soak)"
  echo "AUTONOMY-1501 soak pipeline structural validation PASSED"
  exit 0
fi

echo "==> ensure release binaries for soak smoke"
if [[ ! -x target/release/symbotreed || ! -x target/release/symbotree ]]; then
  cargo build --release -p symbotree-cli -p symbotree-daemon
fi

rm -rf "${ARTIFACT_DIR}"
mkdir -p "${ARTIFACT_DIR}"

echo "==> short soak smoke (duration=${DURATION_SECONDS}s, inject-crash)"
chmod +x scripts/soak_runtime.sh
bash scripts/soak_runtime.sh \
  --duration-seconds "${DURATION_SECONDS}" \
  --artifact-dir "${ARTIFACT_DIR}" \
  --probe-interval-seconds 2 \
  --inject-crash \
  --symbotree target/release/symbotree \
  --symbotreed target/release/symbotreed

echo "==> assert durable soak artifacts"
python3 - <<PY
import json
import sys
from pathlib import Path

art = Path("${ARTIFACT_DIR}")
required = ["summary.json", "telemetry.jsonl", "daemon.log", "supervisor.log"]
missing = [name for name in required if not (art / name).is_file()]
if missing:
    print("missing artifacts:", ", ".join(missing), file=sys.stderr)
    sys.exit(1)

summary = json.loads((art / "summary.json").read_text(encoding="utf-8"))
print(json.dumps(summary, indent=2))
assert summary.get("ticket") == "AUTONOMY-1501"
assert summary.get("ok") is True, summary
assert summary.get("exit_reason") == "completed", summary
assert int(summary.get("restart_count", 0)) >= 1, summary
assert int(summary.get("health_ok", 0)) >= 1, summary
assert int(summary.get("telemetry_events", 0)) >= 1, summary

lines = [ln for ln in (art / "telemetry.jsonl").read_text(encoding="utf-8").splitlines() if ln.strip()]
assert lines, "telemetry.jsonl empty"
first = json.loads(lines[0])
assert "kind" in first and "detail" in first and "seq" in first
print(f"artifact assertions ok ({len(lines)} telemetry events, restarts={summary['restart_count']})")
PY

echo "AUTONOMY-1501 soak pipeline validation PASSED (duration=${DURATION_SECONDS}s)"
