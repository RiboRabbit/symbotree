#!/usr/bin/env python3
"""COGARCH-3522 CLI — offline maturity retrain / audited pin rotation.

Usage:
  PYTHONPATH=python/symbotree_orchestrator \\
    SYMBOTREE_MATURITY_RETRAIN=1 \\
    python3 scripts/sigma_maturity_retrain_3522.py [--json] [--write-committed]

Default is dry-run (temp/report only). --write-committed requires unlock+pin.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path


def _repo_root() -> Path:
    return Path(__file__).resolve().parents[1]


def main() -> int:
    parser = argparse.ArgumentParser(description="COGARCH-3522 offline maturity retrain")
    parser.add_argument("--json", action="store_true")
    parser.add_argument(
        "--write-committed",
        action="store_true",
        help="atomically replace maturity pins (requires SYMBOTREE_MATURITY_RETRAIN=1)",
    )
    parser.add_argument("--evidence", action="store_true", help="write evidence JSON")
    args = parser.parse_args()

    root = _repo_root()
    sys.path.insert(0, str(root / "python" / "symbotree_orchestrator"))
    from symbotree_orchestrator.offline_maturity_retrain import (
        run_offline_retrain,
        write_evidence_committed,
    )

    report = run_offline_retrain(root, write_committed_pins=args.write_committed)
    if args.evidence:
        ev = write_evidence_committed(root)
        report["evidence_verify_ok"] = ev.get("verify_ok")
    if args.json:
        print(json.dumps(report, indent=2, sort_keys=True))
    else:
        print(
            f"ok={report.get('ok')} hash={report.get('new_maturity_content_hash')} "
            f"sha={report.get('new_maturity_sha256')} committed={report.get('committed_write')}"
        )
    return 0 if report.get("ok") else 2


if __name__ == "__main__":
    raise SystemExit(main())
