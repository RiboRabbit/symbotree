#!/usr/bin/env python3
"""SYMBODOC-3901: pin r = ceil(Q_0.95(e/c)) from the committed measurement JSON.

Extraction of (pred, cite_bytes) is done by the decoder integration test
`crates/symbotree-decoder/tests/span_ratio_measure.rs` using
`extract_openapi_claims` / `extract_markdown_claims` and
`ApproxCl100kTokenizer` — the same functions `pack_docs_cite` uses.
This script does **not** invent r. It re-derives the quantile from the
committed `rows[]` (c>0; holdout excluded) and asserts the pin.

Mathematical claim: r is an empirical robustness quantile (tolerate a 5%
tail of legitimately wide cites), not an information-theoretic optimum.
No closed form for “best r” exists without a loss on false-clamp vs token
waste.

Complexity: O(n log n) sort of n fit ratios; n is the frozen fixture claim
count (≪ 10^3). Exact (no approximation).

Usage:
  python3 docs/project-files/17-symbodoc/scripts/measure_span_ratio.py
  SPAN_RATIO_WRITE=1 cargo test -p symbotree-decoder --test span_ratio_measure
    # re-extract + rewrite JSON, then re-run this script
"""
from __future__ import annotations

import json
import math
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
JSON_PATH = ROOT / "docs/project-files/17-symbodoc/SYMBODOC-3901-span-ratio.json"
HOLDOUT = "samples/symbodoc/mixed-conflict/openapi.json"


def nearest_rank_quantile(sorted_vals: list[float], p: float) -> float:
    """Q_p = sorted[ceil(p*n)-1] (nearest-rank, 1-indexed). Exact on the sample."""
    n = len(sorted_vals)
    if n == 0:
        raise ValueError("quantile of empty set")
    rank = min(n, max(1, math.ceil(p * n)))
    return sorted_vals[rank - 1]


def main() -> int:
    if not JSON_PATH.is_file():
        print(f"FAIL: missing {JSON_PATH}", file=sys.stderr)
        print("Run: SPAN_RATIO_WRITE=1 cargo test -p symbotree-decoder --test span_ratio_measure", file=sys.stderr)
        return 1
    data = json.loads(JSON_PATH.read_text(encoding="utf-8"))
    for key in ("n", "p50", "p95", "p100", "r_ceil_p95", "holdout_rule", "rows"):
        if key not in data:
            print(f"FAIL: JSON missing {key}", file=sys.stderr)
            return 1
    rows = data["rows"]
    fit = sorted(
        float(r["e"]) / float(r["c"])
        for r in rows
        if int(r["c"]) > 0 and not r.get("holdout")
    )
    holdout_n = sum(1 for r in rows if r.get("holdout"))
    if not fit:
        print("FAIL: empty fit set", file=sys.stderr)
        return 1
    p50 = nearest_rank_quantile(fit, 0.50)
    p95 = nearest_rank_quantile(fit, 0.95)
    p100 = fit[-1]
    r = math.ceil(p95)
    pin = int(data["r_ceil_p95"])
    if pin < r:
        print(f"FAIL: pin r={pin} < ceil(p95)={r} (round up only)", file=sys.stderr)
        return 1
    if r < 1 or not math.isfinite(p95):
        print("FAIL: r not finite and ≥ 1", file=sys.stderr)
        return 1
    if data.get("holdout_path") != HOLDOUT:
        print(f"FAIL: holdout_path {data.get('holdout_path')!r} != {HOLDOUT}", file=sys.stderr)
        return 1
    if HOLDOUT not in str(data.get("holdout_rule", "")):
        print("FAIL: holdout_rule does not name the holdout file", file=sys.stderr)
        return 1
    if int(data["n"]) != len(fit):
        print(f"FAIL: n={data['n']} != fit {len(fit)}", file=sys.stderr)
        return 1
    print(
        json.dumps(
            {
                "ok": True,
                "n": len(fit),
                "n_holdout": holdout_n,
                "p50": p50,
                "p95": p95,
                "p100": p100,
                "r_ceil_p95": r,
                "pin": pin,
                "mathematical_claim": "empirical robustness quantile, not an information-theoretic optimum",
                "json": str(JSON_PATH),
            },
            indent=2,
        )
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
