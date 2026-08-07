#!/usr/bin/env python3
"""WORLD-3405 CLI — Cal(σ) KPI / evidence gate (fail-closed; default load off).

Usage:
  PYTHONPATH=python/symbotree_orchestrator \\
    python3 scripts/sigma_cal_gate.py [--json] [--no-write]
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path


def _repo_root() -> Path:
    return Path(__file__).resolve().parents[1]


def main() -> int:
    parser = argparse.ArgumentParser(description="WORLD-3405 Cal KPI evidence gate")
    parser.add_argument("--json", action="store_true", help="print full evidence JSON")
    parser.add_argument(
        "--no-write", action="store_true", help="skip docs evidence write"
    )
    args = parser.parse_args()

    root = _repo_root()
    sys.path.insert(0, str(root / "python" / "symbotree_orchestrator"))
    from symbotree_orchestrator.sigma_cal_gate import (
        build_evidence,
        verify_sigma_cal_gate,
        write_evidence,
    )

    if args.no_write:
        result = verify_sigma_cal_gate(root)
        evidence = result["evidence"]
    else:
        result = write_evidence(root)
        evidence = result["evidence"]

    if args.json:
        print(json.dumps(evidence, indent=2, sort_keys=True))
    else:
        print(
            f"WORLD-3405 gate ok={result.get('ok')} "
            f"gate_pass={evidence.get('gate_pass')} "
            f"promote_ready={evidence.get('promote_ready')} "
            f"default_weight_source={evidence.get('default_weight_source')} "
            f"load_enabled_default={evidence.get('load_enabled_default')} "
            f"reasons={evidence.get('fail_closed_reasons')}"
        )
        if evidence.get("evidence_path"):
            print(f"evidence={evidence['evidence_path']}")
    # Exit 0 when structural gate honesty is correct (expect gate_pass=false).
    return 0 if result.get("ok") else 1


if __name__ == "__main__":
    raise SystemExit(main())
