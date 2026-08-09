#!/usr/bin/env bash
# WORLD-3604 — World→Repo post-merge tip sync handoff (D4) CI / agent step.
#
# Validates closed-loop W4 honesty then reuses WORLD-3603 sync_world_to_tip.
# Does NOT add an MCP tool or pack_context mode. Never force-pushes main.
#
# Usage:
#   scripts/world_to_repo_after_merge.sh --world-id <id> \
#       [--promote-status .symbotree/promote-status.json] [--cache PATH]
#
# Exit 0 when world_to_repo.ok=true; exit 2 on W4 refuse / sync honesty fail.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
exec cargo run -q -p symbotree-daemon --bin symbotree-world-to-repo-after-merge -- "$@"
