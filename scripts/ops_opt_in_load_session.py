#!/usr/bin/env python3
"""COGARCH-3504 CLI — opt-in calibrated-load session evidence.

Usage:
  PYTHONPATH=python/symbotree_orchestrator \\
    python3 scripts/ops_opt_in_load_session.py [--json] [--write]

Exit 0 iff session honesty + rollback hold (default still OFF; E5 closed).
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
        description="COGARCH-3504 opt-in load session honesty + rollback evidence"
    )
    parser.add_argument("--json", action="store_true", help="print full evidence JSON")
    parser.add_argument(
        "--write",
        action="store_true",
        help="write committed COGARCH-3504 evidence JSON",
    )
    args = parser.parse_args()

    root = _repo_root()
    sys.path.insert(0, str(root / "python" / "symbotree_orchestrator"))
    from symbotree_orchestrator.ops_opt_in_load_session import (
        build_evidence,
        verify_ops_opt_in_load_session,
        write_evidence_committed,
    )

    if args.write:
        result = write_evidence_committed(root)
        evidence = result["evidence"]
    else:
        evidence = build_evidence(root)
        result = verify_ops_opt_in_load_session(root)
        evidence = result["evidence"]

    if args.json:
        print(json.dumps(evidence, indent=2, sort_keys=True))
    else:
        session = evidence.get("session") or {}
        print(
            f"COGARCH-3504 ok={result.get('ok')} "
            f"load_enabled_default={evidence.get('load_enabled_default')} "
            f"session_opt_in_exercised={evidence.get('session_opt_in_exercised')} "
            f"weight_source_calibrated_echo="
            f"{evidence.get('weight_source_calibrated_echo')} "
            f"rollback_to_fixed={evidence.get('rollback_to_fixed')} "
            f"e5_closed={evidence.get('e5_closed')} "
            f"reasons={session.get('fail_closed_reasons')}"
        )
        if evidence.get("evidence_path"):
            print(f"evidence={evidence['evidence_path']}")
    return 0 if result.get("ok") else 1


if __name__ == "__main__":
    raise SystemExit(main())
