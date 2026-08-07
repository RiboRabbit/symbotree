#!/usr/bin/env python3
"""WORLD-3403 CLI — offline ridge/logistic σ weight trainer (no runtime load).

Usage:
  PYTHONPATH=python/symbotree_orchestrator \\
    python3 scripts/sigma_weight_train.py [--json] [--no-report] [--no-artifact]
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path


def _repo_root() -> Path:
    return Path(__file__).resolve().parents[1]


def main() -> int:
    parser = argparse.ArgumentParser(description="WORLD-3403 offline sigma weight trainer")
    parser.add_argument("--json", action="store_true", help="print full report JSON")
    parser.add_argument("--no-report", action="store_true", help="skip docs report write")
    parser.add_argument(
        "--no-artifact", action="store_true", help="skip .symbotree/sigma-weights-v1.json"
    )
    args = parser.parse_args()

    root = _repo_root()
    sys.path.insert(0, str(root / "python" / "symbotree_orchestrator"))
    from symbotree_orchestrator.sigma_weight_trainer import run_trainer

    report = run_trainer(
        root,
        write_artifact=not args.no_artifact,
        write_report=not args.no_report,
    )
    if args.json:
        print(json.dumps(report, indent=2, sort_keys=True))
    else:
        art = report.get("artifact") or {}
        pooled = report.get("held_pooled") or {}
        print(
            f"WORLD-3403 train ok={report.get('ok')} "
            f"n_train={report.get('n_train')} n_held={report.get('n_held')} "
            f"promote_ready={report.get('promote_ready')} "
            f"content_hash={art.get('content_hash', '')[:16]}… "
            f"cal_held_hat={pooled.get('cal_held_hat')} "
            f"cal_held_w0={pooled.get('cal_held_w0')} "
            f"weight_source={report.get('runtime', {}).get('weight_source')}"
        )
        if report.get("report_path"):
            print(f"report={report['report_path']}")
        if art.get("path"):
            print(f"artifact={art['path']}")
    return 0 if report.get("ok") and report.get("promote_ready") is False else 1


if __name__ == "__main__":
    raise SystemExit(main())
