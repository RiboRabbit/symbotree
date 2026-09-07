#!/usr/bin/env bash
# Run the agent Playwright suite (Carbn Console + Story Canvas).
#
# Usage:
#   bash scripts/run_playwright.sh
#   bash scripts/run_playwright.sh --project loan-id-resolver
#   bash scripts/run_playwright.sh --project story-canvas
#   LOAN_ID_RESOLVER_URL=http://127.0.0.1:8501 bash scripts/run_playwright.sh --project loan-id-resolver
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
E2E="${ROOT}/e2e"

if [[ ! -x "${E2E}/node_modules/.bin/playwright" ]]; then
  echo "Playwright is missing. Run: bash scripts/install_playwright.sh" >&2
  exit 1
fi

cd "${E2E}"
exec npx playwright test "$@"
