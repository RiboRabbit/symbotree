#!/usr/bin/env bash
# Local / Actions smoke for Experiential Labs gpt-6-astra.
# Requires EXPLABS_API_KEY (Settings → API Keys, or Actions secret of the same name).
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CLIENT="${ROOT}/python/symbotree_orchestrator/symbotree_orchestrator/explabs_llm.py"
if [[ -z "${EXPLABS_API_KEY:-}" ]]; then
  echo "EXPLABS_API_KEY is not set. Create a key under Settings → API Keys at" >&2
  echo "https://platform.experientiallabs.ai/ and export it, or store it as the" >&2
  echo "GitHub Actions secret EXPLABS_API_KEY." >&2
  exit 2
fi
python3 "${CLIENT}" whoami
python3 "${CLIENT}" smoke
