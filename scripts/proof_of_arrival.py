#!/usr/bin/env python3
"""COGARCH-3502 CLI — Living-Brain Proof of Arrival aggregator.

Usage:
  PYTHONPATH=python/symbotree_orchestrator \\
    python3 scripts/proof_of_arrival.py [--json] [--no-write]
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
        description="COGARCH-3502 Proof of Arrival cite-and-verify aggregator"
    )
    parser.add_argument("--json", action="store_true", help="print full PoA JSON")
    parser.add_argument(
        "--no-write", action="store_true", help="skip docs evidence write"
    )
    args = parser.parse_args()

    root = _repo_root()
    sys.path.insert(0, str(root / "python" / "symbotree_orchestrator"))
    from symbotree_orchestrator.proof_of_arrival import (
        build_proof_of_arrival,
        verify_proof_of_arrival,
        write_proof_of_arrival,
    )

    if args.no_write:
        evidence = build_proof_of_arrival(root)
        result = verify_proof_of_arrival(root, evidence)
    else:
        from symbotree_orchestrator.proof_of_arrival import EVIDENCE_OUT_REL

        result = write_proof_of_arrival(root, path=root / EVIDENCE_OUT_REL)
        evidence = result["evidence"]

    if args.json:
        print(json.dumps(evidence, indent=2, sort_keys=True))
    else:
        print(
            f"COGARCH-3502 arrival={evidence.get('arrival')} "
            f"blocking_rows={evidence.get('blocking_rows')} "
            f"ok={result.get('ok')} "
            f"reasons={result.get('fail_reasons')}"
        )
        for row_id, row in (evidence.get("rows") or {}).items():
            print(
                f"  row {row_id}: pass={row.get('pass')} "
                f"reasons={row.get('fail_reasons')}"
            )
        if evidence.get("evidence_path"):
            print(f"evidence={evidence['evidence_path']}")
    return 0 if result.get("ok") else 1


if __name__ == "__main__":
    raise SystemExit(main())
