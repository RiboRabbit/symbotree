"""AGENT-3713 task algebra suite gates (Python mirror)."""

from __future__ import annotations

import os

from symbotree_orchestrator.task_algebra_suite import (
    COV_T_MIN,
    F_MIN,
    FLAKE_REPEATS,
    FLAKE_SEED,
    ATOMS,
    estimate_flakiness,
    published_f,
    run_suite,
)


def test_published_f_size_and_atoms() -> None:
    f = published_f()
    assert len(f) >= F_MIN
    seen = {g["atoms"][0] for g in f}
    for a in ATOMS:
        assert a in seen


def test_cov_t_and_quarantine_under_load0() -> None:
    os.environ.setdefault("SYMBOTREE_SIGMA_WEIGHTS_LOAD", "0")
    # Ensure unlocks absent for quarantine path (ENV only; no artifact files).
    for k in (
        "SYMBOTREE_HUMAN_UNLOCK_3710_L5",
        "SYMBOTREE_HUMAN_UNLOCK_3523_MULTI_HOST_SOAK",
        "SYMBOTREE_HUMAN_UNLOCK_3702_MCP_MISSION",
    ):
        os.environ.pop(k, None)

    report = run_suite()
    assert report["f_size"] >= F_MIN
    assert report["atoms_represented"] is True
    assert report["cov_t"] >= COV_T_MIN
    assert report["uncovered_count"] == 0
    assert report["quarantined_unlock_absent"] >= 1
    assert report["land_on_known_hard_fail_caught"] is True
    assert report["harness_ok"] is True
    assert report["gate_pass"] is True
    assert report["mcp_tools_new"] == 0


def test_flakiness_under_one_percent() -> None:
    flake = estimate_flakiness(FLAKE_REPEATS, FLAKE_SEED)
    assert flake["ok"] is True
    assert flake["f_hat"] <= 0.01


def test_l5_unlock_env_runs_quarantined_rows(monkeypatch) -> None:
    monkeypatch.setenv("SYMBOTREE_HUMAN_UNLOCK_3710_L5", "granted")
    report = run_suite()
    l5_rows = [r for r in report["rows"] if str(r["id"]).startswith("f-prom-l5-")]
    assert l5_rows
    assert all(r["status"] == "run" for r in l5_rows)
    assert all(r.get("covered") is True for r in l5_rows)
