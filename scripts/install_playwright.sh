#!/usr/bin/env bash
# Install Playwright for Cloud Agents (Chromium only).
#
# Usage:
#   bash scripts/install_playwright.sh
#   bash scripts/install_playwright.sh --check
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
E2E="${ROOT}/e2e"
cd "${ROOT}"

CHECK_ONLY=0
WITH_DEPS=0
for arg in "$@"; do
  case "${arg}" in
    --check) CHECK_ONLY=1 ;;
    --with-deps) WITH_DEPS=1 ;;
    -h|--help)
      sed -n '2,8p' "$0"
      exit 0
      ;;
    *)
      echo "unknown arg: ${arg}" >&2
      exit 2
      ;;
  esac
done

need() {
  command -v "$1" >/dev/null 2>&1
}

if ! need node || ! need npm; then
  echo "node and npm are required. Install Node 20+ and retry." >&2
  exit 1
fi

if ! need python3; then
  echo "python3 is required to start the app servers under test." >&2
  exit 1
fi

if [[ "${CHECK_ONLY}" -eq 1 ]]; then
  node --version
  npm --version
  python3 --version
  test -f "${E2E}/package.json"
  if [[ -x "${E2E}/node_modules/.bin/playwright" ]]; then
    "${E2E}/node_modules/.bin/playwright" --version
    echo "playwright installed"
  else
    echo "playwright not installed (run bash scripts/install_playwright.sh)"
    exit 1
  fi
  exit 0
fi

cd "${E2E}"
if [[ -f package-lock.json ]]; then
  npm ci
else
  npm install
fi

if [[ "${WITH_DEPS}" -eq 1 ]]; then
  npx playwright install --with-deps chromium
else
  npx playwright install chromium
fi

npx playwright --version
echo "Playwright ready. Run: bash scripts/run_playwright.sh"
