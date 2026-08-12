"""AGENT-3712 fluency multi-host soak honesty tests."""

from __future__ import annotations

from symbotree_orchestrator.fluency_multi_host_soak import (
    ci_gate_report,
    fluency_unlock_absent_honesty,
    run_fluency_two_host_soak,
)
from symbotree_orchestrator.multi_host_soak import E4_ABSENT, E4_TWO_HOST, UNLOCK_ENV


def _snap(
    host: str,
    h_s: str,
    playbook: str = "locate_edit_known_symbol",
    j: float = 220.0,
    world_id: str = "tenant:alpha:fluency",
) -> dict:
    return {
        "host_id": host,
        "world_id": world_id,
        "git_sha": "abc123",
        "H(S)": h_s,
        "plastic_content_hash": f"plastic-{h_s}",
        "plastic_updates_applied": 1,
        "present": True,
        "mission_goal": "locate edit known symbol path::name",
        "mission_playbook_id": playbook,
        "mission_j_estimate": j,
        "mission_land_emitted": False,
    }


def test_unlock_absent_refuses_claim(monkeypatch, tmp_path):
    monkeypatch.delenv(UNLOCK_ENV, raising=False)
    h = fluency_unlock_absent_honesty(tmp_path)
    assert h["ok"] is True
    assert h["multi_host_claimed"] is False
    assert h["live_multi_host_claimed"] is False
    assert h["e4_fs_stitch"] == E4_ABSENT
    assert h["mcp_tools_new"] == 0
    g = ci_gate_report(tmp_path)
    assert g["ok"] is True
    assert g["unlock_present"] is False


def test_unlock_present_bit_identical_fixture_not_live(monkeypatch, tmp_path):
    monkeypatch.setenv(UNLOCK_ENV, "granted")
    local = _snap("host-a", "aaa")
    peer = _snap("host-b", "aaa")
    r = run_fluency_two_host_soak(
        tmp_path, local, peer, "shared_fs", measurement="fixture_only"
    )
    assert r["ok"] is True
    assert r["sync_bit_identical"] is True
    assert r["mission_select_bit_identical"] is True
    assert r["world_commit_bit_identical"] is True
    assert r["multi_host_claimed"] is True
    assert r["live_multi_host_claimed"] is False
    assert r["e4_fs_stitch"] == E4_TWO_HOST
    assert r["job_a_non_steal"] is True
    assert r["cross_tenant_leakage"] == 0


def test_peer_absent_and_cross_tenant(monkeypatch, tmp_path):
    monkeypatch.setenv(UNLOCK_ENV, "granted")
    local = _snap("host-a", "aaa")
    r = run_fluency_two_host_soak(tmp_path, local, None, "session_fs_rpc")
    assert r["ok"] is False
    assert r["multi_host_claimed"] is False
    assert r["status"] == "peer_absent_refused"

    peer = _snap("host-b", "aaa", world_id="tenant:beta:fluency")
    r2 = run_fluency_two_host_soak(tmp_path, local, peer, "plane_split_rpc")
    assert r2["ok"] is False
    assert r2["status"] == "cross_tenant_refused"
    assert r2["cross_tenant_leakage"] == 0
    assert r2["e4_fs_stitch"] == E4_ABSENT


def test_mission_lww_documented(monkeypatch, tmp_path):
    monkeypatch.setenv(UNLOCK_ENV, "granted")
    local = _snap("host-a", "aaa")
    peer = _snap("host-b", "aaa", playbook="closed_loop_status", j=180.0)
    r = run_fluency_two_host_soak(tmp_path, local, peer, "shared_fs")
    assert r["ok"] is True
    assert r["status"] == "mission_lww_documented"
    assert r["sync_bit_identical"] is False
    assert r["world_commit_bit_identical"] is True
    assert r["mission_select_bit_identical"] is False
    assert r["sync_mode"] == "lww"
