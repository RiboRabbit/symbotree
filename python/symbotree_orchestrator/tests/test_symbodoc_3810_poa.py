"""SYMBODOC-3810 PoA python mirror."""

from __future__ import annotations

from pathlib import Path

from symbotree_orchestrator.symbodoc_edge_poa import (
    HISTORICAL_3809_RHO,
    REQUIRED_EC,
    SESSION_FLOOR,
    evaluate_committed_evidence,
    historical_3809_unmodified,
)

ROOT = Path(__file__).resolve().parents[3]


def test_historical_3809_json_not_recooked():
    assert historical_3809_unmodified(ROOT)
    text = (
        ROOT / "docs/project-files/17-symbodoc/SYMBODOC-3809-session-report.json"
    ).read_text(encoding="utf-8")
    assert "0.3836387434554974" in text
    assert HISTORICAL_3809_RHO == 0.3836387434554974
    assert SESSION_FLOOR == 0.40
    assert len(REQUIRED_EC) == 12


def test_evaluate_committed_evidence_fail_closed_until_files_exist():
    result = evaluate_committed_evidence(ROOT)
    assert result["historical_3809_unmodified"] is True
    assert result["historical_3809_rho"] == HISTORICAL_3809_RHO
    if result["claimed_gate_pass"]:
        assert result["recomputed_gate_pass"] is True
        assert result["hat_p"] >= 2
        assert result["dual_baseline_ok"] is True
        assert result["short_session_present"] is True
        assert (result["session_rho"] or 0) + 1e-15 >= SESSION_FLOOR
        assert result["mcp_tools_new"] == 0
    else:
        # Honest miss: do not close Phase 48 on a red floor.
        assert result["gate_pass"] is False
