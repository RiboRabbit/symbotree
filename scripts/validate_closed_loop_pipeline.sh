#!/usr/bin/env bash
# AUTONOMY-1506 dry-run / local validation for the closed-loop promote path.
#
# Covers the DoD testing strategy when a full soak + live Cursor session is
# not practical in the agent/CI loop:
#   1) Structural checks on CI/SAST/soak/closed-loop workflows + dress-rehearsal doc
#   2) CLI dry-run (plan-only)
#   3) CLI apply sandbox (PR artifacts; no force-push main)
#   4) CLI apply + force-regression (clean rollback)
#   5) Optional short soak smoke (--skip-soak to omit)
#
# Usage:
#   bash scripts/validate_closed_loop_pipeline.sh
#   bash scripts/validate_closed_loop_pipeline.sh --skip-soak
#   bash scripts/validate_closed_loop_pipeline.sh --skip-cli
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

SKIP_SOAK=0
SKIP_CLI=0
ARTIFACT_DIR="${CLOSED_LOOP_ARTIFACT_DIR:-artifacts/closed-loop-validate}"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --skip-soak)
      SKIP_SOAK=1
      shift
      ;;
    --skip-cli)
      SKIP_CLI=1
      shift
      ;;
    --artifact-dir)
      ARTIFACT_DIR="$2"
      shift 2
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

echo "==> AUTONOMY-1506 closed-loop structural checks"
python3 - <<'PY'
from pathlib import Path
import sys

root = Path(".")
checks = []

def check(name: str, ok: bool) -> None:
    checks.append((name, ok))
    print(f"  [{'OK' if ok else 'FAIL'}] {name}")

required = [
    ".github/workflows/ci.yml",
    ".github/workflows/sast-scan.yml",
    ".github/workflows/soak-deploy.yml",
    ".github/workflows/closed-loop-promote.yml",
    "scripts/validate_closed_loop_pipeline.sh",
    "docs/project-files/05-autonomy-ops/closed-loop-promote.md",
]
for rel in required:
    check(rel, (root / rel).is_file())

ci = (root / ".github/workflows/ci.yml").read_text(encoding="utf-8")
sast = (root / ".github/workflows/sast-scan.yml").read_text(encoding="utf-8")
cl = (root / ".github/workflows/closed-loop-promote.yml").read_text(encoding="utf-8")
doc = (root / "docs/project-files/05-autonomy-ops/closed-loop-promote.md").read_text(encoding="utf-8")

check("ci fmt gate", "cargo fmt" in ci or "Format" in ci)
check("ci clippy gate", "clippy" in ci)
check("ci test gate", "cargo test" in ci)
check("sast gate", "sast" in sast.lower() or "SARIF" in sast)
check("closed-loop workflow mentions AUTONOMY-1506", "AUTONOMY-1506" in cl)
check("doc covers dry-run + apply + rollback", "dry-run" in doc and "rollback" in doc and "force-push" in doc.lower())
check("doc mentions Cursor MCP", "run_closed_loop" in doc and "list_promote_status" in doc)

failed = [name for name, ok in checks if not ok]
if failed:
    print("structural checks failed:", ", ".join(failed), file=sys.stderr)
    sys.exit(1)
print("structural checks passed")
PY

if [[ "${SKIP_CLI}" -eq 1 ]]; then
  echo "==> closed-loop CLI checks skipped (--skip-cli)"
else
  echo "==> ensure release symbotree binary"
  if [[ ! -x target/release/symbotree ]]; then
    cargo build --release -p symbotree-cli
  fi

  rm -rf "${ARTIFACT_DIR}"
  mkdir -p "${ARTIFACT_DIR}"

  echo "==> dry-run (plan-only)"
  ./target/release/symbotree --format json --no-vault closed-loop \
    --root "${ROOT}" \
    --queue "${ARTIFACT_DIR}/dry-queue.json" \
    --artifact-dir "${ARTIFACT_DIR}/dry-heal" \
    --sandbox-dir "${ARTIFACT_DIR}/dry-sandbox" \
    --demo \
    --dry-run true \
    --require-dod \
    | tee "${ARTIFACT_DIR}/dry-run.json"

  python3 - <<PY
import json, sys
from pathlib import Path
doc = json.loads(Path("${ARTIFACT_DIR}/dry-run.json").read_text())
report = doc["report"]
assert report["mode"] == "dry-run", report
assert report["ok"] is True, report
assert report["force_push_main"] is False, report
assert report["main_untouched"] is True, report
assert report["pr_artifact_path"] and report["pr_artifact_path"].endswith("plan.json")
assert not (Path("${ARTIFACT_DIR}/dry-sandbox") / "branches").exists()
print("dry-run assertions ok")
PY

  echo "==> apply sandbox (PR artifacts)"
  ./target/release/symbotree --format json --no-vault closed-loop \
    --root "${ROOT}" \
    --queue "${ARTIFACT_DIR}/apply-queue.json" \
    --artifact-dir "${ARTIFACT_DIR}/apply-heal" \
    --sandbox-dir "${ARTIFACT_DIR}/apply-sandbox" \
    --demo \
    --apply \
    --require-dod \
    | tee "${ARTIFACT_DIR}/apply.json"

  python3 - <<PY
import json, sys
from pathlib import Path
doc = json.loads(Path("${ARTIFACT_DIR}/apply.json").read_text())
report = doc["report"]
assert report["mode"] == "apply-sandbox", report
assert report["ok"] is True, report
assert report["force_push_main"] is False, report
assert report["main_untouched"] is True, report
assert not report["rolled_back"], report
assert report["pr_artifact_path"] and report["pr_artifact_path"].endswith("PR_METADATA.json")
meta = json.loads(Path(report["pr_artifact_path"]).read_text())
assert meta["base"] == "main"
assert meta["force_push_main"] is False
assert meta["merge_blocked_on_regression"] is True
print("apply-sandbox assertions ok")
PY

  echo "==> apply + force-regression (rollback)"
  ./target/release/symbotree --format json --no-vault closed-loop \
    --root "${ROOT}" \
    --queue "${ARTIFACT_DIR}/rb-queue.json" \
    --artifact-dir "${ARTIFACT_DIR}/rb-heal" \
    --sandbox-dir "${ARTIFACT_DIR}/rb-sandbox" \
    --demo \
    --apply \
    --force-regression \
    --require-dod \
    | tee "${ARTIFACT_DIR}/rollback.json"

  python3 - <<PY
import json, sys
from pathlib import Path
doc = json.loads(Path("${ARTIFACT_DIR}/rollback.json").read_text())
report = doc["report"]
assert report["ok"] is True, report
assert report["rolled_back"] is True, report
assert report["main_untouched"] is True, report
assert report["force_push_main"] is False, report
branch = report["plan"]["branch"]
assert not (Path("${ARTIFACT_DIR}/rb-sandbox") / "branches" / branch).exists()
print("rollback assertions ok")
PY
fi

if [[ "${SKIP_SOAK}" -eq 1 ]]; then
  echo "==> short soak smoke skipped (--skip-soak)"
else
  echo "==> optional short soak smoke via validate_soak_pipeline.sh"
  bash scripts/validate_soak_pipeline.sh --duration-seconds 20 \
    --artifact-dir "${ARTIFACT_DIR}/soak"
fi

echo "AUTONOMY-1506 closed-loop pipeline validation PASSED"
