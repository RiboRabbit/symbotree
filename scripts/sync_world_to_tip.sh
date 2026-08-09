#!/usr/bin/env bash
# WORLD-3603 — Repo→World tip sync (D3) CI / agent step.
#
# Calls the daemon library entrypoint via `symbotree-sync-world-to-tip`.
# Does NOT add an MCP tool or pack_context mode.
#
# Usage:
#   scripts/sync_world_to_tip.sh --world-id <id> [--cache PATH] [--focus PATH ...]
#
# Exit 0 when world_sync.ok=true; exit 2 on honest refuse (clamp / context_loss).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
exec cargo run -q -p symbotree-daemon --bin symbotree-sync-world-to-tip -- "$@"
