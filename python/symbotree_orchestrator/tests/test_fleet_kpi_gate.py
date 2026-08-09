"""WORLD-3608 fleet KPI gate honesty tests."""

from __future__ import annotations

from symbotree_orchestrator.fleet_kpi_gate import (
    MATURITY_SHA256_PIN,
    POSTURE_NOT,
    POSTURE_SINGLE,
    WI_COUNT,
    ci_gate_report,
    empty_fixture_only,
    evaluate_fleet_gate,
    synthetic_single_host_live_proven,
    unlock_absent_single_host_gate,
)
from symbotree_orchestrator.multi_host_soak import E4_ABSENT, UNLOCK_ENV


def test_fixture_only_cannot_pass():
    r = evaluate_fleet_gate(empty_fixture_only())
    assert r["gate_pass"] is False
    assert r["fixture_only_refuse"] is True
    assert r["fleet_posture"] == POSTURE_NOT


def test_unlock_absent_single_host_proven(tmp_path, monkeypatch):
    monkeypatch.delenv(UNLOCK_ENV, raising=False)
    r = unlock_absent_single_host_gate(tmp_path)
    assert r["gate_pass"] is True
    assert r["fleet_posture"] == POSTURE_SINGLE
    assert r["multi_host_claimed"] is False
    assert r["e4_fs_stitch"] == E4_ABSENT
    assert len(r["wi"]) == WI_COUNT
    assert r["maturity_sha256_pin"] == MATURITY_SHA256_PIN


def test_multi_host_claim_without_unlock_refused(monkeypatch):
    monkeypatch.delenv(UNLOCK_ENV, raising=False)
    inp = synthetic_single_host_live_proven()
    inp["unlock_present"] = False
    inp["multi_host_claimed"] = True
    inp["e4_fs_stitch"] = "two_host_soak_proven"
    r = evaluate_fleet_gate(inp)
    assert r["gate_pass"] is False
    assert r["multi_host_claimed"] is False


def test_ci_gate_report(tmp_path, monkeypatch):
    monkeypatch.delenv(UNLOCK_ENV, raising=False)
    report = ci_gate_report(tmp_path)
    assert report["ok"] is True
    assert report["fixture_only_refuse"]["gate_pass"] is False
    assert report["synthetic_single_host_live_proven"]["gate_pass"] is True
    assert (
        report["synthetic_single_host_live_proven"]["fleet_posture"] == POSTURE_SINGLE
    )
