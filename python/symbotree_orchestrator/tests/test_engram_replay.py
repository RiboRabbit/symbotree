"""WORLD-4003 Python quotient-hot replay (LOAD=0)."""

from __future__ import annotations

import json
import os
from pathlib import Path

import pytest

from symbotree_orchestrator.engram_ledger import (
    TOKENIZER_ID,
    hash_engram,
    locus_dir,
    summarize_surgery,
)
from symbotree_orchestrator.engram_replay import (
    ENGRAM_E,
    HUB_HOT_BUDGET,
    HUBS_LIVE,
    LAMBDA_HOT_BUDGET,
    QUOTIENT_M,
    REPLAY_D,
    RESPONSE_BUDGET_B,
    hub_hot_tokens,
    lambda_hot_budget_tokens,
    replay_lambda_hot,
)


@pytest.fixture(autouse=True)
def _load0():
    os.environ["LOAD"] = "0"
    yield


def test_closed_form_b1_hot_set():
    assert lambda_hot_budget_tokens() == 5120
    assert LAMBDA_HOT_BUDGET == 8 * 8 * 80
    assert LAMBDA_HOT_BUDGET <= RESPONSE_BUDGET_B
    assert hub_hot_tokens(HUBS_LIVE, REPLAY_D, ENGRAM_E) == 8320
    assert HUB_HOT_BUDGET == 8320
    assert HUB_HOT_BUDGET > RESPONSE_BUDGET_B
    assert QUOTIENT_M == 8


def test_hub_hot_refused_and_missing_ledger(tmp_path: Path):
    loci = [(f"{i:02x}" + "ab" * 31, None) for i in range(8)]
    refused = replay_lambda_hot(tmp_path, "w4003", loci, use_hub_hot=True)
    assert refused.refuse_code == "hub_hot_exceeds_B"
    assert refused.hub_hot_used is False
    assert refused.engrams_replayed == 0
    assert refused.never_reland is True
    missing = replay_lambda_hot(tmp_path, "w4003", loci)
    assert missing.engrams_replayed == 0
    assert missing.lambda_hot_fits_B is True
    assert any("ledger_miss" in m for m in missing.misses)


def test_d_cap_and_o_md(tmp_path: Path):
    h_node = "aa" * 32
    d = locus_dir(tmp_path, "w4003-d", h_node)
    d.mkdir(parents=True)
    parent = "0" * 64
    last_eps = parent
    for seq in range(1, 12):
        summary, tokens, _ = summarize_surgery("parameterized_query", "T", "p.rs")
        h_eps = hash_engram(last_eps, h_node, summary, "g" * 40)
        rec = {
            "schema": "symbotree-site-engram-v1",
            "parent_h": last_eps,
            "H_node": h_node,
            "git_sha": "g" * 40,
            "H(S)": "h",
            "agent_id": "a",
            "world_id": "w4003-d",
            "J": 0,
            "summary_stream": summary,
            "summary_tokens": tokens,
            "truncated": False,
            "seq": seq,
            "written_at": str(seq),
            "H(ε)": h_eps,
            "tokenizer": TOKENIZER_ID,
        }
        (d / f"{seq}.json").write_text(json.dumps(rec))
        last_eps = h_eps
    (d / "HEAD.json").write_text(json.dumps({"seq": 11, "h_eps": last_eps, "parent_h": parent}))
    honesty = replay_lambda_hot(tmp_path, "w4003-d", [(h_node, None)])
    assert honesty.records_loaded <= QUOTIENT_M * REPLAY_D
    assert honesty.engrams_replayed <= 8
    assert honesty.lambda_hot_tokens <= LAMBDA_HOT_BUDGET
    assert honesty.lambda_hot_fits_B
