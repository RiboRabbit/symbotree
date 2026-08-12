"""AGENT-3714 Ultimate Agent Fluency end-state PoA tests."""

from __future__ import annotations

from pathlib import Path

from symbotree_orchestrator.ultimate_fluency_poa import (
    MATURITY_SHA256_PIN,
    REQUIRED_IDS,
    STATUS_FAIL,
    STATUS_FIXTURE,
    STATUS_PASS,
    STATUS_QUARANTINE,
    ci_gate_report,
    evaluate_fluency_gate,
    evaluate_from_rows,
    fixture_only_cannot_pass,
)

ROOT = Path(__file__).resolve().parents[3]


def test_fixture_only_cannot_set_gate_pass():
    r = fixture_only_cannot_pass()
    assert r["gate_pass"] is False
    assert r["reason"] == "fixture_only_cannot_set_gate_pass_3405"


def test_predicate_quarantine_optional_still_passes():
    rows = []
    for fid in [f"F{i}" for i in range(1, 15)]:
        rows.append(
            {
                "id": fid,
                "status": STATUS_QUARANTINE if fid == "F10" else STATUS_PASS,
                "required": fid != "F10",
            }
        )
    assert evaluate_from_rows(rows) is True


def test_predicate_required_fail_blocks():
    rows = []
    for fid in [f"F{i}" for i in range(1, 15)]:
        status = STATUS_FAIL if fid == "F1" else (
            STATUS_QUARANTINE if fid == "F10" else STATUS_PASS
        )
        rows.append({"id": fid, "status": status, "required": fid != "F10"})
    assert evaluate_from_rows(rows) is False


def test_predicate_fixture_required_blocks():
    rows = []
    for fid in [f"F{i}" for i in range(1, 15)]:
        status = STATUS_FIXTURE if fid == "F4" else (
            STATUS_QUARANTINE if fid == "F10" else STATUS_PASS
        )
        rows.append({"id": fid, "status": status, "required": fid != "F10"})
    assert evaluate_from_rows(rows) is False


def test_live_tree_gate_pass_unlock_absent(monkeypatch):
    monkeypatch.delenv("SYMBOTREE_HUMAN_UNLOCK_3710_L5", raising=False)
    monkeypatch.delenv("SYMBOTREE_HUMAN_UNLOCK_3523_MULTI_HOST_SOAK", raising=False)
    monkeypatch.delenv("SYMBOTREE_HUMAN_UNLOCK_3702_MCP_MISSION", raising=False)
    doc = evaluate_fluency_gate(
        ROOT,
        plane_tip_git_sha="c37445453baa201c899ced18434f9bba6dbfc296",
    )
    assert doc["gate_pass"] is True
    assert doc["mcp_tools_new"] == 0
    assert doc["maturity_pin"]["sha256"] == MATURITY_SHA256_PIN
    by_id = {r["id"]: r for r in doc["rows"]}
    assert set(by_id) == {f"F{i}" for i in range(1, 15)}
    for rid in REQUIRED_IDS:
        assert by_id[rid]["status"] == STATUS_PASS, rid
    assert by_id["F10"]["status"] == STATUS_QUARANTINE
    assert doc["optional_honesty"]["multi_host"]["status"] == STATUS_QUARANTINE
    assert doc["optional_honesty"]["mcp_mission"]["status"] == STATUS_QUARANTINE
    assert doc["optional_honesty"]["multi_host"]["live_multi_host_claimed"] is False
    assert doc["residuals"] == []
    assert "F10:quarantine_unlock_absent" in doc["quarantine_notes"]


def test_fail_claimed_l5_without_unlock(monkeypatch):
    monkeypatch.delenv("SYMBOTREE_HUMAN_UNLOCK_3710_L5", raising=False)
    doc = evaluate_fluency_gate(ROOT, live_l5_claimed=True)
    assert doc["gate_pass"] is False
    by_id = {r["id"]: r for r in doc["rows"]}
    assert by_id["F10"]["status"] == STATUS_FAIL


def test_fail_claimed_multi_host_without_unlock(monkeypatch):
    monkeypatch.delenv("SYMBOTREE_HUMAN_UNLOCK_3523_MULTI_HOST_SOAK", raising=False)
    doc = evaluate_fluency_gate(ROOT, live_multi_host_claimed=True)
    assert doc["gate_pass"] is False
    assert (
        doc["optional_honesty"]["multi_host"]["status"] == "fail_claimed_without_unlock"
    )


def test_ci_gate_report(monkeypatch):
    monkeypatch.delenv("SYMBOTREE_HUMAN_UNLOCK_3710_L5", raising=False)
    report = ci_gate_report(ROOT)
    assert report["ok"] is True
    assert report["fixture_only_refuse"]["gate_pass"] is False
    assert report["live_tree"]["gate_pass"] is True
