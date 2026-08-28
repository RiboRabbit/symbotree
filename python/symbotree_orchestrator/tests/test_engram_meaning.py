"""WORLD-4006 Python meaning check (LOAD=0)."""

from __future__ import annotations

import json
import os
from pathlib import Path

import pytest

from symbotree_orchestrator.engram_ledger import SUMMARY_TOKEN_CAP, summarize_surgery
from symbotree_orchestrator.engram_meaning import (
    HESS_BACKEND,
    HESS_TAU,
    MEANING_TICKET,
    NLI_BACKEND,
    check_engram_meaning,
    consume_meaning,
    evidence_content_hash,
)
from symbotree_orchestrator.mission_compiler import compile_mission, compile_team
from symbotree_orchestrator.peg import PEG_TAU, p1_w6_honesty, predict_all, refuse_chat_protocol


@pytest.fixture(autouse=True)
def _load0():
    os.environ["LOAD"] = "0"
    os.environ.pop("SYMBOTREE_ENGRAM_HESS", None)
    os.environ.pop("SYMBOTREE_ENGRAM_NLI", None)
    yield
    os.environ.pop("SYMBOTREE_ENGRAM_HESS", None)
    os.environ.pop("SYMBOTREE_ENGRAM_NLI", None)


def _gold(path: str = "crates/foo.rs"):
    summary, n, truncated = summarize_surgery(
        "parameterized_query", "RawSQLExecution", path
    )
    assert not truncated
    assert n <= SUMMARY_TOKEN_CAP
    return summary, evidence_content_hash(summary)


def test_gold_on_locus_admits():
    summary, gold = _gold()
    m = check_engram_meaning(
        summary, h_node="h", path="crates/foo.rs", git_sha="sha", gold_content_hash=gold
    )
    assert m["ok"] is True
    assert m["hess_ok"] is True
    assert m["meaning_refused"] is False
    assert m["hess_label"] == "support"
    assert m["score"] == 1.0
    assert m["hess_backend"] == HESS_BACKEND
    assert m["hess_tau"] == HESS_TAU
    assert m["nli_backend"] == NLI_BACKEND
    assert m["nli_runtime"] == "unshipped"
    assert m["mcp_tools_new"] == 0
    assert m["chat_used"] is False
    assert m["ticket"] == MEANING_TICKET


def test_hallucinated_and_off_locus_refuse():
    summary, gold = _gold("crates/symbotree-daemon/src/allowlist.rs")
    hall = (
        "During the 02:14 UTC deploy, from_names returned Ok(all) after the "
        "lease expired and stored the operator password in the engram."
    )
    m = check_engram_meaning(
        hall,
        h_node="h",
        path="crates/symbotree-daemon/src/allowlist.rs",
        git_sha="sha",
        gold_content_hash=gold,
    )
    assert m["meaning_refused"] is True
    assert m["hess_ok"] is False
    assert m["refuse_code"] == "engram_meaning_unknown"
    off = "op[ parameterized_query]\ncall[ RawSQLExecution]\nident[ crates/other.rs]\n"
    m2 = check_engram_meaning(
        off,
        h_node="h",
        path="crates/symbotree-daemon/src/allowlist.rs",
        git_sha="sha",
        gold_content_hash=gold,
    )
    assert m2["refuse_code"] == "engram_off_locus"
    assert m2["hess_label"] == "contradict"
    assert m2["chat_used"] is False
    del summary


def test_empty_malformed():
    gold = evidence_content_hash("op[ x]\nident[ p]\n")
    empty = check_engram_meaning("", h_node="h", path="p", git_sha="s", gold_content_hash=gold)
    assert empty["refuse_code"] == "engram_summary_empty"
    mal = check_engram_meaning(
        "ident[ unterminated",
        h_node="h",
        path="p",
        git_sha="s",
        gold_content_hash=gold,
    )
    assert mal["refuse_code"] == "engram_summary_malformed"


def test_unavailable_scorer_and_nli():
    summary, gold = _gold()
    m = check_engram_meaning(
        summary,
        h_node="h",
        path="crates/foo.rs",
        git_sha="s",
        gold_content_hash=gold,
        force_hess_unavailable=True,
    )
    assert m["skipped"] is True
    assert m["refuse_code"] == "hess_runtime_unavailable"
    m2 = check_engram_meaning(
        summary,
        h_node="h",
        path="crates/foo.rs",
        git_sha="s",
        gold_content_hash=gold,
        require_nli=True,
    )
    assert m2["nli_ok"] is False
    assert m2["nli_runtime"] == "unavailable"
    assert m2["meaning_refused"] is True
    peg = {"peg_emitted": 0, "peg_tau": PEG_TAU, "chat_used": False}
    stamped = consume_meaning(peg, m)
    assert stamped["peg_emitted"] == 0
    assert stamped["peg_tau"] == 0
    assert stamped["meaning_refused"] is True


def test_additive_parse_and_4005_team():
    old = {"ok": True, "mode": "evolve", "never_reland": True}
    assert "hess_ok" not in old
    r = compile_mission(goal="edit allowlist.rs::from_names")
    assert r["mcp_tools_new"] == 0
    assert r["land_emitted"] is False
    team = compile_team(
        {
            "ok": True,
            "assignments": [
                {
                    "agent_id": "world-4006-1",
                    "scope": "continent",
                    "target": "symbotree-daemon",
                },
                {
                    "agent_id": "world-4006-2",
                    "scope": "continent",
                    "target": "symbotree-decoder",
                },
            ],
            "overlap_refuse": False,
        },
        goals=[
            {"agent_id": "world-4006-1", "goal": "edit allowlist.rs::from_names"},
            {"agent_id": "world-4006-2", "goal": "explore unknown crate atlas"},
        ],
        world_id="world-4006-hess",
    )
    assert team["ok"] is True
    assert team["team_k"] == 2
    assert team["chat_used"] is False
    assert team["mcp_tools_new"] == 0


def test_4004_peg_and_p1_no_chat():
    assert PEG_TAU == 0
    chat = refuse_chat_protocol()
    assert chat["chat_used"] is False
    pred = predict_all()
    assert pred["refuse_code"] == "predict_all_refused"
    p1 = p1_w6_honesty()
    assert p1["chat_used"] is False
    assert p1["expected_t"] == 17.12
    assert p1["meets_0_6K"] is False


def test_missing_gold_fail_closed():
    summary, _h = _gold()
    m = check_engram_meaning(summary, h_node="h", path="crates/foo.rs", git_sha="s")
    assert m["refuse_code"] == "hess_gold_unavailable"
    assert m["meaning_refused"] is True


def test_frozen_nli_pairs_honesty():
    root = Path(__file__).resolve().parents[3]
    pairs = json.loads(
        (root / "samples" / "symbodoc" / "nli" / "pairs.json").read_text()
    )
    assert pairs["neural_nli"] is False
    assert pairs["backend"] == "hash_equality"
    world = json.loads(
        (root / "samples" / "world" / "engram-meaning" / "fixtures.json").read_text()
    )
    assert world["neural_nli"] is False
    assert world["fpr_fnr_ece_claimed"] is False
