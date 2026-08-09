"""WORLD-3606 Python surface tests (LOAD=0)."""

from __future__ import annotations

import os

import pytest

from symbotree_orchestrator.task_orchestrator import (
    MATURITY_SHA256_PIN,
    eval_fixture,
    locate_orchestrator_bin,
    plan_fixture,
    plan_overlap,
    verify_world_3606,
)


@pytest.fixture(autouse=True)
def _load0():
    os.environ["LOAD"] = "0"
    yield


@pytest.mark.skipif(
    locate_orchestrator_bin() is None,
    reason="symbotree-task-orchestrator bin not built yet",
)
def test_plan_disjoint_and_overlap_refuse():
    p = plan_fixture(2)
    assert p["ok"] is True
    assert p["assignment_count"] == 2
    assert p["overlap_assignment_refuse"] is False
    assert p["complexity"]["assignment"] == "O(C log C)"
    assert p["complexity"]["full_repo_pack"] == "refused"

    ov = plan_overlap()
    assert ov["ok"] is False
    assert ov["overlap_assignment_refuse"] is True


@pytest.mark.skipif(
    locate_orchestrator_bin() is None,
    reason="symbotree-task-orchestrator bin not built yet",
)
def test_eval_w6_gates_and_straggler():
    for k in (2, 4):
        report = eval_fixture(k)
        assert report["speedup_ok"] is True
        assert report["j_own_lease_ok"] is True
        assert report["j_vs_naive_ok"] is True
        assert report["straggler_recorded"] is True
        assert report["straggler_corrupted_other_leases"] is False
        assert report["multi_host_claimed"] is False
        assert report["mcp_tools_new"] == 0


@pytest.mark.skipif(
    locate_orchestrator_bin() is None,
    reason="symbotree-task-orchestrator bin not built yet",
)
def test_verify_world_3606_gate():
    result = verify_world_3606()
    assert result["ok"] is True
    assert result["maturity_sha256"] == MATURITY_SHA256_PIN
