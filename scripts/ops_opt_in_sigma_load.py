#!/usr/bin/env python3
"""COGARCH-3503 CLI — ops opt-in calibrated σ load gate.

Usage:
  PYTHONPATH=python/symbotree_orchestrator \\
    python3 scripts/ops_opt_in_sigma_load.py [--json] [--write]

Exit 0 iff P_load=1 and evidence invariants hold (default still OFF; E5 closed).
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path


def _repo_root() -> Path:
    return Path(__file__).resolve().parents[1]


def main() -> int:
    parser = argparse.ArgumentParser(
        description="COGARCH-3503 ops opt-in σ load fail-closed precheck"
    )
    parser.add_argument("--json", action="store_true", help="print full evidence JSON")
    parser.add_argument(
        "--write",
        action="store_true",
        help="write committed COGARCH-3503 evidence JSON",
    )
    args = parser.parse_args()

    root = _repo_root()
    sys.path.insert(0, str(root / "python" / "symbotree_orchestrator"))
    from symbotree_orchestrator.ops_opt_in_sigma_load import (
        build_evidence,
        verify_ops_opt_in_sigma_load,
        write_evidence_committed,
    )

    if args.write:
        result = write_evidence_committed(root)
        evidence = result["evidence"]
    else:
        evidence = build_evidence(root)
        result = verify_ops_opt_in_sigma_load(root)
        evidence = result["evidence"]

    if args.json:
        print(json.dumps(evidence, indent=2, sort_keys=True))
    else:
        pre = evidence.get("gate_prechecks") or {}
        print(
            f"COGARCH-3503 ok={result.get('ok')} "
            f"load_enabled_default={evidence.get('load_enabled_default')} "
            f"e5_closed={evidence.get('e5_closed')} "
            f"opt_in_path_documented={evidence.get('opt_in_path_documented')} "
            f"reasons={pre.get('fail_closed_reasons')}"
        )
        if evidence.get("evidence_path"):
            print(f"evidence={evidence['evidence_path']}")
    return 0 if result.get("ok") else 1


if __name__ == "__main__":
    raise SystemExit(main())
