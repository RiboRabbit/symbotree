"""WORLD-4004 PEG protocol (LOAD=0). Do not retune bref_estimator constants."""

from __future__ import annotations

import os

import pytest

from symbotree_orchestrator.bref_estimator import (
    CHAT_MSG_TOKENS,
    ENGRAM_TOKENS,
    SURPRISE_P,
    TOUCHED_SITES,
    c_chat,
    c_peg,
    simulate_peg_vs_chat,
    wall_clock_with_comm,
)
from symbotree_orchestrator.engram_ledger import approx_cl100k_count
from symbotree_orchestrator.peg import (
    PEG_TAU,
    WATCH_CAP,
    b4_gate,
    emit_law,
    p1_w6_honesty,
    predict_all,
    refuse_chat_protocol,
    residue_stream,
    surprise_distance,
)


@pytest.fixture(autouse=True)
def _load0():
    os.environ["LOAD"] = "0"
    yield


def test_b4_k4_k8_closed_form_and_tokenizer():
    g4 = b4_gate(4)
    g8 = b4_gate(8)
    assert g4["c_chat"] == 4800
    assert g8["c_chat"] == 22400
    assert g4["e_peg"] == pytest.approx(320.0)
    assert g8["e_peg"] == pytest.approx(640.0)
    assert g4["pass"] is True
    assert g8["pass"] is True
    assert g4["chat_used"] is False
    assert g8["chat_used"] is False
    body = residue_stream("a0", ENGRAM_TOKENS)
    assert approx_cl100k_count(body) == ENGRAM_TOKENS
    # Deterministic 1-of-4 surprise per agent.
    measured4 = 4 * ENGRAM_TOKENS
    assert measured4 / 4800 <= 0.25
    measured8 = 8 * ENGRAM_TOKENS
    assert measured8 / 22400 <= 0.125
    chat = refuse_chat_protocol()
    assert chat["chat_used"] is False
    assert chat["c_chat_k8"] == 22400


def test_estimator_constants_not_retuned():
    assert SURPRISE_P == 0.25
    assert TOUCHED_SITES == 4
    assert ENGRAM_TOKENS == 80
    assert CHAT_MSG_TOKENS == 400
    assert c_chat(8) == 8 * 7 * 400
    assert c_peg(8) == pytest.approx(640.0)
    mc = simulate_peg_vs_chat(4)
    assert mc["mean_peg"] == pytest.approx(mc["closed_form_e_peg"], rel=0.08)


def test_emit_law_and_frozen_tau():
    assert PEG_TAU == 0
    live = {"h_node": "a", "content_hash": "c", "h_eps": "e", "seq": 0}
    pred = dict(live)
    assert surprise_distance(live, pred) == 0
    assert emit_law(live, pred) is False
    live2 = dict(live)
    live2["content_hash"] = "c2"
    assert emit_law(live2, pred) is True
    live3 = {"h_node": "a", "content_hash": "c", "h_eps": "e2", "seq": 1}
    assert emit_law(live3, pred) is True
    assert emit_law(live, None) is False  # first observation sets prior


def test_predict_all_refused_watch_cap():
    h = predict_all()
    assert h["ok"] is False
    assert h["refuse_code"] == "predict_all_refused"
    assert h["watch_cap"] == WATCH_CAP == 64
    assert h["chat_used"] is False


def test_p1_w6_miss_not_hidden():
    h = p1_w6_honesty()
    assert h["wall_clock"] == pytest.approx(17.12)
    assert h["meets_0_6K"] is False
    assert h["chat_used"] is False
    peg8 = wall_clock_with_comm(8, c_peg(8))
    assert peg8["meets_0_6K"] is True
    chat8 = wall_clock_with_comm(8, c_chat(8))
    assert chat8["meets_0_6K"] is False
