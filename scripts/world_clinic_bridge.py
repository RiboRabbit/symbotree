#!/usr/bin/env python3
"""WORLD-3306 thin CLI for the clinic bridge (offline dry_run by default).

Usage:
  PYTHONPATH=python/symbotree_orchestrator \
    python3 scripts/world_clinic_bridge.py [--context heal|security] [--world-id ID]

Does not call forbidden probe tools. Live MCP hooks are optional via env
SYMBOTREE_CLINIC_LIVE=1 (still dry_run only in this ticket).
"""

from __future__ import annotations

import argparse
import asyncio
import json
import os
import sys
from pathlib import Path


def _repo_root() -> Path:
    return Path(__file__).resolve().parents[1]


async def _main() -> int:
    parser = argparse.ArgumentParser(description="WORLD-3306 clinic bridge")
    parser.add_argument("--context", default="heal", choices=["heal", "security", "explore", "latency"])
    parser.add_argument("--world-id", default="world-3306-clinic")
    parser.add_argument("--json", action="store_true", help="print full result JSON")
    args = parser.parse_args()

    root = _repo_root()
    sys.path.insert(0, str(root / "python" / "symbotree_orchestrator"))
    from symbotree_orchestrator.world_clinic import run_clinic_bridge

    live = os.environ.get("SYMBOTREE_CLINIC_LIVE", "").strip() in {"1", "true", "yes"}
    kwargs = {
        "world_id": args.world_id,
        "context": args.context,
        "dry_run": True,
        "persist_plan": True,
    }
    if live:
        # Live path still dry_run — refuse apply. Prefer co-located daemon
        # (CLOUD-1607: remote plane may not see /workspace bytes).
        print("note: SYMBOTREE_CLINIC_LIVE set but this CLI stays dry_run-only", file=sys.stderr)

    result = await run_clinic_bridge(root, **kwargs)
    if args.json:
        print(json.dumps(result, indent=2, sort_keys=True))
    else:
        print(
            f"WORLD-3306 clinic ok={result.get('ok')} "
            f"loci={result.get('locus_count')} "
            f"main_untouched={result.get('main_untouched')} "
            f"dry_run={result.get('dry_run')}"
        )
        if result.get("rx_plan_path"):
            print(f"rx_plan={result['rx_plan_path']}")
    return 0 if result.get("ok") else 1


if __name__ == "__main__":
    raise SystemExit(asyncio.run(_main()))
