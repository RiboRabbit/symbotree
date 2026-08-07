#!/usr/bin/env python3
"""WORLD-3402 CLI — ingest durable σ outcomes (no trainer / no weight load).

Usage:
  PYTHONPATH=python/symbotree_orchestrator \\
    python3 scripts/sigma_outcome_ingest.py [--json] [--no-report] [--no-stage]
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path


def _repo_root() -> Path:
    return Path(__file__).resolve().parents[1]


def main() -> int:
    parser = argparse.ArgumentParser(description="WORLD-3402 sigma outcome ingest")
    parser.add_argument("--json", action="store_true", help="print full report JSON")
    parser.add_argument("--no-report", action="store_true", help="skip docs report write")
    parser.add_argument("--no-stage", action="store_true", help="skip .symbotree stage write")
    args = parser.parse_args()

    root = _repo_root()
    sys.path.insert(0, str(root / "python" / "symbotree_orchestrator"))
    from symbotree_orchestrator.sigma_outcome_ingest import run_ingest

    report = run_ingest(
        root,
        write_stage=not args.no_stage,
        write_report=not args.no_report,
    )
    if args.json:
        print(json.dumps(report, indent=2, sort_keys=True))
    else:
        floors = report.get("floors") or {}
        counts = report.get("counts") or {}
        print(
            f"WORLD-3402 ingest ok={report.get('ok')} "
            f"total={counts.get('total')} "
            f"train={floors.get('n_train')} held={floors.get('n_held')} "
            f"floors_met={floors.get('floors_met')} "
            f"schema_failures={report.get('schema', {}).get('schema_failures')} "
            f"fs_identity={report.get('fs_identity')} "
            f"weight_source={report.get('runtime', {}).get('weight_source')}"
        )
        if report.get("report_path"):
            print(f"report={report['report_path']}")
    return 0 if report.get("ok") else 1


if __name__ == "__main__":
    raise SystemExit(main())
