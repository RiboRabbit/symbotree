"""WORLD-4000 / WORLD-4001 BREF estimator gates (LOAD=0, no daemon bin)."""

from __future__ import annotations

import os

import pytest

from symbotree_orchestrator.bref_estimator import (
    CHAT_MSG_TOKENS,
    ENGRAM_TOKENS,
    LAND_TOKENS_LIVE,
    MATURITY_SHA256_PIN,
    PINNED_SOURCE_BYTES,
    RESPONSE_BUDGET_B,
    SURPRISE_P,
    TOUCHED_SITES,
    attention_law,
    c_chat,
    c_peg,
    crossover_k_chat_exceeds_solo,
    emit_evidence,
    measure_source_bytes,
    quotient_engram_space,
    simulate_peg_vs_chat,
    surprise_p_max_for_bound,
    wall_clock_with_comm,
)


@pytest.fixture(autouse=True)
def _load0():
    os.environ["LOAD"] = "0"
    yield


def test_attention_law_refuses_whole_repo_dump():
    law = attention_law()
    assert law.raw_tokens > RESPONSE_BUDGET_B
    assert law.packed_tokens > RESPONSE_BUDGET_B
    assert law.dump_calls_at_B > 20.0
    assert law.land_tokens == LAND_TOKENS_LIVE
    assert law.land_over_B < 0.25
    assert law.raw_over_land > 1000.0
    # STREAM-304 still cannot fit the packed dual in one B.
    assert law.packed_over_B > 20.0


def test_chat_quadratic_peg_linear():
    assert c_chat(2) == 2 * 1 * CHAT_MSG_TOKENS
    assert c_chat(8) == 8 * 7 * CHAT_MSG_TOKENS
    peg4 = c_peg(4)
    peg8 = c_peg(8)
    assert peg8 == pytest.approx(2.0 * peg4)
    assert c_chat(8) / peg8 > 8.0
    # Quadratic vs linear: chat(2K)/chat(K) → 4 as K grows; PEG doubles.
    r_chat = c_chat(8) / c_chat(4)
    r_peg = peg8 / peg4
    assert r_chat == pytest.approx(8 * 7 / (4 * 3))
    assert r_peg == pytest.approx(2.0)
    assert r_chat > r_peg


def test_amdahl_peg_keeps_w6_chat_breaks_at_k8():
    peg4 = wall_clock_with_comm(4, c_peg(4))
    peg8 = wall_clock_with_comm(8, c_peg(8))
    chat8 = wall_clock_with_comm(8, c_chat(8))
    assert peg4["meets_0_6K"] is True
    assert peg8["meets_0_6K"] is True
    assert chat8["meets_0_6K"] is False
    assert chat8["beats_solo"] is True  # still faster than solo, just not 0.6K-efficient


def test_crossover_and_p_max_are_finite():
    xover = crossover_k_chat_exceeds_solo()
    assert xover is not None and xover >= 8
    p_max = surprise_p_max_for_bound(8)
    assert 0.0 < p_max <= 1.0
    assert SURPRISE_P <= p_max


def test_monte_carlo_matches_closed_form():
    mc = simulate_peg_vs_chat(4)
    assert mc["mean_peg"] == pytest.approx(mc["closed_form_e_peg"], rel=0.08)
    assert mc["mean_ratio_chat_over_peg"] > 8.0


def test_quotient_hot_fits_budget_hub_may_not():
    q = quotient_engram_space()
    assert q["fits_B_quotient"] is True
    # 13 hubs × 8 depth × 80 = 8320 > B=8000
    assert q["hot_hub_tokens"] == 13 * 8 * ENGRAM_TOKENS
    assert q["fits_B_hub"] is False


def test_emit_evidence_gates_and_pin():
    live = measure_source_bytes()
    ev = emit_evidence(live_bytes=live)
    assert ev["mcp_tools_new"] == 0
    assert ev["maturity_sha256"] == MATURITY_SHA256_PIN
    assert ev["phase0_gates"]["whole_repo_pack_refused"] is True
    assert ev["phase0_gates"]["peg_k4_meets_0_6K"] is True
    assert ev["phase0_gates"]["peg_k8_meets_0_6K"] is True
    assert ev["phase0_gates"]["chat_k8_meets_0_6K"] is False
    assert ev["phase0_gates"]["quotient_hot_fits_B"] is True
    assert ev["live_bytes_within_tolerance"] is True
    assert abs(live - PINNED_SOURCE_BYTES) / PINNED_SOURCE_BYTES <= 0.20
    assert ev["engram_vs_git_commit_ratio"] == pytest.approx(5.0)
    assert "live_K_agent_cursor_swarm_wall_clock" in ev["not_claimed"]
