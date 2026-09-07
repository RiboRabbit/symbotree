"""Tests for the source-free Astra SurgeryIntent proposal CLI."""

from __future__ import annotations

import json
from pathlib import Path

import pytest

from symbotree_orchestrator import explabs_intent
from symbotree_orchestrator.explabs_intent import (
    IntentProposalError,
    load_symbols,
    propose_intent,
    validate_intent,
)

HASH_A = "a" * 64
HASH_B = "b" * 64

SYMBOLS = {
    "symbols": [
        {"hash": HASH_A, "name": "strcpy", "op": "call", "kind": "call_expression", "node_id": 7},
        {"hash": HASH_B, "name": "malloc", "op": "call", "kind": "call_expression", "node_id": 9},
    ]
}


def test_load_symbols_projects_allowlist_only():
    dirty = {
        "symbols": [
            {
                "hash": HASH_A,
                "name": "strcpy",
                "op": "call",
                "kind": "call_expression",
                "source": "strcpy(dst, src);",
                "text": "leaked",
            }
        ]
    }
    projected = load_symbols(dirty)
    assert projected == [
        {"hash": HASH_A, "name": "strcpy", "op": "call", "kind": "call_expression"}
    ]
    assert "source" not in projected[0]
    assert "text" not in json.dumps(projected)


def test_rejects_raw_source_replacement_without_writing_artifact(tmp_path: Path):
    out = tmp_path / "intent.json"

    def fake_transport(_messages):
        return json.dumps(
            {
                "target_hash": HASH_A,
                "operation": {"replace": {"replacement_kind": "secure_copy"}},
                "rationale": "replace strcpy",
                "source": "memcpy(dst, src, n);",
            }
        )

    with pytest.raises(IntentProposalError, match="forbidden fields"):
        propose_intent(SYMBOLS, transport=fake_transport, out_path=out)
    assert not out.exists()


def test_propose_writes_valid_intent(tmp_path: Path):
    out = tmp_path / "nested" / "intent.json"

    def fake_transport(messages):
        user = json.loads(messages[1]["content"])
        assert "source" not in json.dumps(user)
        assert user["symbols"][0]["hash"] == HASH_A
        return json.dumps(
            {
                "target_hash": HASH_A,
                "operation": {"replace": {"replacement_kind": "secure_copy"}},
                "rationale": "replace insecure copy",
            }
        )

    intent = propose_intent(SYMBOLS, transport=fake_transport, out_path=out)
    assert out.is_file()
    assert json.loads(out.read_text()) == intent
    assert intent["target_hash"] == HASH_A
    assert intent["operation"]["replace"]["replacement_kind"] == "secure_copy"


def test_rejects_hash_outside_stream():
    with pytest.raises(IntentProposalError, match="not in the supplied"):
        validate_intent(
            {
                "target_hash": "c" * 64,
                "operation": "excise",
                "rationale": "drop unused helper",
            },
            {HASH_A},
        )


def test_rejects_syntax_in_rationale():
    with pytest.raises(IntentProposalError, match="syntax"):
        validate_intent(
            {
                "target_hash": HASH_A,
                "operation": {"inject": {"replacement_kind": "risk_guard"}},
                "rationale": "insert if (ok) { return; }",
            },
            {HASH_A},
        )


def test_main_missing_key(monkeypatch, tmp_path: Path, capsys):
    monkeypatch.delenv("EXPLABS_API_KEY", raising=False)
    symbols = tmp_path / "symbols.json"
    symbols.write_text(json.dumps(SYMBOLS))
    code = explabs_intent.main(["--symbols", str(symbols), "--out", str(tmp_path / "out.json")])
    assert code == 2
    assert "EXPLABS_API_KEY" in capsys.readouterr().err
    assert not (tmp_path / "out.json").exists()
