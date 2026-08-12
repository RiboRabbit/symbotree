"""CLI: offline mission Q trainer (AGENT-3711). Never touches maturity pin."""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "python" / "symbotree_orchestrator"))

from symbotree_orchestrator.mission_q_trainer import run_trainer


def main() -> int:
    ap = argparse.ArgumentParser(description="AGENT-3711 offline mission Q trainer")
    ap.add_argument("--root", type=Path, default=ROOT)
    ap.add_argument("--write-artifact", action="store_true")
    ap.add_argument("--seed", type=int, default=3711)
    args = ap.parse_args()
    report = run_trainer(args.root, write_artifact=args.write_artifact, seed=args.seed)
    print(json.dumps(report, indent=2, sort_keys=True))
    held = report.get("held_eval") or {}
    return 0 if held.get("meets_plus_5pp") else 2


if __name__ == "__main__":
    raise SystemExit(main())
