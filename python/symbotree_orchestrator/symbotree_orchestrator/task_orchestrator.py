"""WORLD-3606 coordinated task-split orchestrator (Python eval surface).

Thin wrapper around the Rust library/bin. Not a new MCP tool.
"""

from __future__ import annotations

import json
import os
import subprocess
from pathlib import Path
from typing import Any

from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.parser_pool import locate_symbotree_binary

TICKET = "WORLD-3606"
CLAIM_BOUND = (
    "wall_clock_le_solo_over_0_6K_and_mean_J_leased_not_worse_than_solo_and_vs_naive_ge_20pct"
)
SPEEDUP_EFFICIENCY = 0.6
MIN_J_REDUCTION = 0.20
ALPHA = 1.0
BETA = 50.0
GAMMA = 200.0
MATURITY_SHA256_PIN = (
    "5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2"
)


def locate_orchestrator_bin(root: Path | None = None) -> Path | None:
    """Prefer target debug/release bin; fall back to cargo-run path discovery."""
    root = root or repo_root_from(Path(__file__))
    for rel in (
        "target/debug/symbotree-task-orchestrator",
        "target/release/symbotree-task-orchestrator",
    ):
        p = root / rel
        if p.is_file():
            return p
    # Same search roots as other daemon bins.
    _ = locate_symbotree_binary(root)
    for rel in (
        "target/debug/symbotree-task-orchestrator",
        "target/release/symbotree-task-orchestrator",
    ):
        p = root / rel
        if p.is_file():
            return p
    return None


def run_orchestrator_cmd(args: list[str], root: Path | None = None) -> dict[str, Any]:
    root = root or repo_root_from(Path(__file__))
    bin_path = locate_orchestrator_bin(root)
    if bin_path is None:
        cmd = [
            "cargo",
            "run",
            "-q",
            "-p",
            "symbotree-daemon",
            "--bin",
            "symbotree-task-orchestrator",
            "--",
            *args,
        ]
        cwd = str(root)
    else:
        cmd = [str(bin_path), *args]
        cwd = str(root)
    env = os.environ.copy()
    env["LOAD"] = "0"
    proc = subprocess.run(
        cmd,
        cwd=cwd,
        capture_output=True,
        text=True,
        check=False,
        env=env,
    )
    if proc.returncode != 0:
        raise RuntimeError(
            f"orchestrator failed rc={proc.returncode}\nstdout={proc.stdout}\nstderr={proc.stderr}"
        )
    return json.loads(proc.stdout)


def plan_fixture(k: int = 2) -> dict[str, Any]:
    return run_orchestrator_cmd(["plan", "--k", str(k), "--fixture"])


def plan_overlap(continent: str = "symbotree-daemon") -> dict[str, Any]:
    return run_orchestrator_cmd(
        ["plan", "--k", "2", "--overlap", "--overlap-continent", continent]
    )


def eval_fixture(k: int = 2, straggler: str | None = "agent-1") -> dict[str, Any]:
    args = ["eval", "--k", str(k), "--fixture"]
    if straggler:
        args.extend(["--straggler", straggler, "--straggler-extra-work", "2.0"])
    return run_orchestrator_cmd(args)


def verify_world_3606(root: Path | None = None) -> dict[str, Any]:
    """Falsifiable Python gate for WORLD-3606 (LOAD=0)."""
    root = root or repo_root_from(Path(__file__))
    maturity = root / ".symbotree/sigma-weights-maturity-v1.json"
    maturity_sha = None
    if maturity.is_file():
        import hashlib

        maturity_sha = hashlib.sha256(maturity.read_bytes()).hexdigest()

    checks: dict[str, Any] = {
        "ticket": TICKET,
        "claim_bound": CLAIM_BOUND,
        "mcp_tools_new": 0,
        "multi_host_claimed": False,
    }

    p2 = plan_fixture(2)
    checks["A1_k2_plan_ok"] = bool(p2.get("ok")) and int(p2.get("assignment_count", 0)) == 2
    checks["A1_overlap_false"] = p2.get("overlap_assignment_refuse") is False

    ov = plan_overlap()
    checks["A2_overlap_refuse"] = (
        ov.get("ok") is False and ov.get("overlap_assignment_refuse") is True
    )

    e2 = eval_fixture(2)
    e4 = eval_fixture(4)
    checks["A3_speedup_k2"] = bool(e2.get("speedup_ok"))
    checks["A3_speedup_k4"] = bool(e4.get("speedup_ok"))
    checks["A4_j_own_lease"] = bool(e2.get("j_own_lease_ok")) and bool(
        e4.get("j_own_lease_ok")
    )
    checks["A5_j_vs_naive"] = bool(e2.get("j_vs_naive_ok")) and bool(e4.get("j_vs_naive_ok"))
    checks["A6_straggler"] = bool(e2.get("straggler_recorded")) and (
        e2.get("straggler_corrupted_other_leases") is False
    )
    checks["maturity_sha256"] = maturity_sha
    checks["maturity_unchanged"] = maturity_sha == MATURITY_SHA256_PIN
    checks["ok"] = all(
        bool(checks[k])
        for k in (
            "A1_k2_plan_ok",
            "A1_overlap_false",
            "A2_overlap_refuse",
            "A3_speedup_k2",
            "A3_speedup_k4",
            "A4_j_own_lease",
            "A5_j_vs_naive",
            "A6_straggler",
            "maturity_unchanged",
        )
    )
    return checks
