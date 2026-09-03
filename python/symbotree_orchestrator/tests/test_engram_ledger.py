"""WORLD-4002 Python ledger mirror (LOAD=0)."""

from __future__ import annotations

import json
import os
from pathlib import Path

import pytest

from symbotree_orchestrator.engram_ledger import (
    SUMMARY_TOKEN_CAP,
    TOKENIZER_ID,
    approx_cl100k_count,
    clamp_summary,
    hash_engram,
    load_last,
    locus_dir,
    summarize_surgery,
)


@pytest.fixture(autouse=True)
def _load0():
    os.environ["LOAD"] = "0"
    yield


def test_tokenizer_and_summary_cap():
    body, n, truncated = summarize_surgery(
        "parameterized_query", "RawSQLExecution", "crates/foo.rs"
    )
    assert TOKENIZER_ID == "approx_cl100k_offline"
    assert not truncated
    assert n <= SUMMARY_TOKEN_CAP
    assert n == approx_cl100k_count(body)
    assert "SELECT" not in body
    long = "ident[ x] " * 200
    _clamped, tokens, flag = clamp_summary(long)
    assert flag
    assert tokens <= SUMMARY_TOKEN_CAP


def test_load_last_missing_and_roundtrip(tmp_path: Path):
    missing = load_last(tmp_path, "w", "deadbeef")
    assert missing.ok
    assert missing.missing
    assert missing.records == []

    h_node = "abc"
    d = locus_dir(tmp_path, "w4002", h_node)
    d.mkdir(parents=True)
    parent = "0" * 64
    summary, tokens, _ = summarize_surgery("parameterized_query", "T", "p.rs")
    h_eps = hash_engram(parent, h_node, summary, "g" * 40)
    rec = {
        "schema": "symbotree-site-engram-v1",
        "parent_h": parent,
        "H_node": h_node,
        "git_sha": "g" * 40,
        "H(S)": "h",
        "agent_id": "a",
        "world_id": "w4002",
        "J": 0,
        "summary_stream": summary,
        "summary_tokens": tokens,
        "truncated": False,
        "seq": 1,
        "written_at": "1",
        "H(ε)": h_eps,
        "tokenizer": TOKENIZER_ID,
    }
    (d / "1.json").write_text(json.dumps(rec))
    (d / "HEAD.json").write_text(json.dumps({"seq": 1, "h_eps": h_eps, "parent_h": parent}))
    loaded = load_last(tmp_path, "w4002", h_node, d=8)
    assert loaded.ok
    assert len(loaded.records) == 1
    assert loaded.records[0]["H(ε)"] == h_eps
    assert loaded.stored_source_bytes == 0


def test_hash_mismatch_refuses(tmp_path: Path):
    h_node = "abc"
    d = locus_dir(tmp_path, "w", h_node)
    d.mkdir(parents=True)
    rec = {
        "parent_h": "0" * 64,
        "H_node": h_node,
        "git_sha": "g" * 40,
        "summary_stream": "op[ k]",
        "H(ε)": "deadbeef",
        "seq": 1,
    }
    (d / "1.json").write_text(json.dumps(rec))
    (d / "HEAD.json").write_text(json.dumps({"seq": 1, "h_eps": "deadbeef"}))
    loaded = load_last(tmp_path, "w", h_node)
    assert not loaded.ok
    assert loaded.refuse_code == "engram_hash_mismatch"
