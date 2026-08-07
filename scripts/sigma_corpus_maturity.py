#!/usr/bin/env python3
"""WORLD-3406 CLI — non-fixture Cal corpus maturity + dry re-eval (not E5).

    PYTHONPATH=python/symbotree_orchestrator \\
      python3 scripts/sigma_corpus_maturity.py [--json]
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path


def main() -> int:
    parser = argparse.ArgumentParser(
        description="WORLD-3406 corpus maturity + dry re-eval (fail-closed)"
    )
    parser.add_argument(
        "--root",
        type=Path,
        default=None,
        help="Repository root (default: auto-detect from script)",
    )
    parser.add_argument("--json", action="store_true", help="Print full JSON result")
    args = parser.parse_args()

    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "python" / "symbotree_orchestrator"))
    from symbotree_orchestrator.catalog import repo_root_from
    from symbotree_orchestrator.sigma_corpus_maturity import run_maturity_pipeline

    root = args.root or repo_root_from(Path(__file__))
    result = run_maturity_pipeline(root, write_evidence=True)
    gate = result.get("gate") or {}
    corpus = result.get("corpus") or {}
    if args.json:
        print(json.dumps(result, indent=2, sort_keys=True))
    else:
        print(
            f"WORLD-3406 ok={result.get('ok')} "
            f"fixture_ratio={corpus.get('fixture_ratio')} "
            f"gate_pass={gate.get('gate_pass')} "
            f"promote_ready={gate.get('promote_ready')} "
            f"content_hash={ (result.get('training') or {}).get('content_hash') } "
            f"load_default_off={gate.get('load_enabled_default') is False}"
        )
    return 0 if result.get("ok") else 1


if __name__ == "__main__":
    raise SystemExit(main())
