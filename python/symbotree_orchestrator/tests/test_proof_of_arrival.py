"""COGARCH-3502 — Proof of Arrival aggregator unit tests."""

from __future__ import annotations

import json
import shutil
import subprocess
from pathlib import Path

import pytest

from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.proof_of_arrival import (
    EVIDENCE_PINS,
    WORLD_3305_REL,
    WORLD_3406_REL,
    build_proof_of_arrival,
    check_pin,
    evaluate_row_a,
    evaluate_row_b,
    verify_proof_of_arrival,
    write_proof_of_arrival,
)


def _root() -> Path:
    return Path(__file__).resolve().parents[3]


def _restore_pinned_evidence(root: Path) -> None:
    """Belt-and-suspenders restore of PoA-pinned receipts.

    COGARCH-3503 quarantines sigma docs writes behind
    ``SYMBOTREE_WRITE_SIGMA_EVIDENCE`` / explicit temp paths. Keep this restore
    so a future accidental committed rewrite fails closed rather than silently
    green-lighting stale pins.
    """
    paths = list(EVIDENCE_PINS.keys())
    subprocess.run(
        ["git", "checkout", "--", *paths],
        cwd=root,
        check=False,
        capture_output=True,
    )


@pytest.fixture(autouse=True)
def _clean_pins():
    root = _root()
    _restore_pinned_evidence(root)
    yield
    _restore_pinned_evidence(root)


def test_pins_match_committed_evidence():
    root = _root()
    for rel, expected in EVIDENCE_PINS.items():
        result = check_pin(root, Path(rel))
        assert result["ok"] is True, result
        assert result["actual_sha256"] == expected


def test_live_tree_evaluates_all_rows():
    root = _root()
    doc = build_proof_of_arrival(root)
    assert set(doc["rows"]) == {"A", "B", "C", "D", "E", "F"}
    for row_id, row in doc["rows"].items():
        assert row["pass"] is True, (row_id, row.get("fail_reasons"), row.get("metric"))
        assert row["source_path"]
        assert row["falsification"]
        assert "metric" in row and "target" in row
    assert doc["arrival"] is True
    assert doc["blocking_rows"] == []
    assert doc["constraints_respected"]["e5_attending_clinic"] == "sandbox_human_merge"
    assert doc["constraints_respected"]["e5_l5_auto_merge"] is False
    assert doc["constraints_respected"]["load_enabled_default"] is True
    assert doc["constraints_respected"]["eval_d7_fixed_policy_at_cal_gate"] is True
    assert doc["constraints_respected"]["autonomy_edge_pack_context"] is False
    assert doc["constraints_respected"]["mcp_tools_new"] == 0


def test_verify_helper_ok_on_live_tree():
    root = _root()
    result = verify_proof_of_arrival(root)
    assert result["ok"] is True, result["fail_reasons"]
    assert result["arrival"] is True


def test_write_evidence_roundtrip(tmp_path: Path):
    root = _root()
    out = tmp_path / "COGARCH-3502-proof-of-arrival.json"
    result = write_proof_of_arrival(root, path=out)
    assert result["ok"] is True, result["fail_reasons"]
    assert out.is_file()
    data = json.loads(out.read_text(encoding="utf-8"))
    assert data["ticket"] == "COGARCH-3502"
    assert data["arrival"] is True
    assert data["blocking_rows"] == []
    again = verify_proof_of_arrival(root, data)
    assert again["ok"] is True, again["fail_reasons"]


def test_missing_artifact_fails_row(tmp_path: Path):
    root = _root()
    shadow = tmp_path / "repo"
    (shadow / "docs/project-files/14-world").mkdir(parents=True)
    (shadow / "docs/project-files/15-cognitive").mkdir(parents=True)
    (shadow / "crates/symbotree-daemon/src").mkdir(parents=True)
    (shadow / "agents").mkdir(parents=True)
    shutil.copy(root / WORLD_3305_REL, shadow / WORLD_3305_REL)
    shutil.copy(
        root / "docs/project-files/14-world/WORLD-3303-kpi-evidence.json",
        shadow / "docs/project-files/14-world/WORLD-3303-kpi-evidence.json",
    )
    shutil.copy(
        root / "crates/symbotree-daemon/src/allowlist.rs",
        shadow / "crates/symbotree-daemon/src/allowlist.rs",
    )
    shutil.copy(root / "agents/tickets.yaml", shadow / "agents/tickets.yaml")
    row = evaluate_row_a(shadow)
    assert row["pass"] is False
    assert any("missing_artifact" in r for r in row["fail_reasons"])


def test_stale_pin_fails_closed(tmp_path: Path):
    root = _root()
    shadow = tmp_path / "repo"
    (shadow / WORLD_3406_REL.parent).mkdir(parents=True)
    src = root / WORLD_3406_REL
    mutated = json.loads(src.read_text(encoding="utf-8"))
    mutated["gate_pass"] = False
    (shadow / WORLD_3406_REL).write_text(
        json.dumps(mutated, indent=2) + "\n", encoding="utf-8"
    )
    shutil.copy(
        root / "docs/project-files/14-world/WORLD-3303-kpi-evidence.json",
        shadow / "docs/project-files/14-world/WORLD-3303-kpi-evidence.json",
    )
    row = evaluate_row_a(shadow)
    assert row["pass"] is False
    assert any("stale_or_mutated_evidence" in r for r in row["fail_reasons"])


def test_predicate_fail_when_pin_bypassed(tmp_path: Path, monkeypatch):
    """Same bytes pin but predicate fail: mutate after re-pinning in local map."""
    root = _root()
    shadow = tmp_path / "repo"
    (shadow / WORLD_3305_REL.parent).mkdir(parents=True)
    (shadow / "crates/symbotree-daemon/src").mkdir(parents=True)
    (shadow / "agents").mkdir(parents=True)
    data = json.loads((root / WORLD_3305_REL).read_text(encoding="utf-8"))
    data["session_envelope"]["session_reduction_ratio"] = 0.10
    data["session_envelope"]["pass"] = False
    blob = json.dumps(data, indent=2, sort_keys=True) + "\n"
    (shadow / WORLD_3305_REL).write_text(blob, encoding="utf-8")
    import hashlib

    new_hash = hashlib.sha256(blob.encode("utf-8")).hexdigest()
    monkeypatch.setitem(
        __import__(
            "symbotree_orchestrator.proof_of_arrival", fromlist=["EVIDENCE_PINS"]
        ).EVIDENCE_PINS,
        WORLD_3305_REL.as_posix(),
        new_hash,
    )
    shutil.copy(
        root / "crates/symbotree-daemon/src/allowlist.rs",
        shadow / "crates/symbotree-daemon/src/allowlist.rs",
    )
    shutil.copy(root / "agents/tickets.yaml", shadow / "agents/tickets.yaml")
    row = evaluate_row_b(shadow)
    assert row["pass"] is False
    assert "session_reduction_below_floor" in row["fail_reasons"]


def test_arrival_false_when_blocking_inconsistent():
    root = _root()
    doc = build_proof_of_arrival(root)
    doc["arrival"] = True
    doc["blocking_rows"] = ["A"]
    result = verify_proof_of_arrival(root, doc)
    assert result["ok"] is False
    assert "blocking_rows_inconsistent" in result["fail_reasons"]


def test_catalog_3502_phase32_closed():
    catalog = load_catalog(_root())
    assert catalog.get("COGARCH-3500").status == "implemented"
    assert catalog.get("COGARCH-3501").status == "implemented"
    assert catalog.get("COGARCH-3502").status == "implemented"
    assert catalog.next_open(31) is None
    assert catalog.next_open(32) is None
    nxt = catalog.next_open()
    from symbotree_orchestrator.catalog import is_allowed_successor_next_open

    assert is_allowed_successor_next_open(None if nxt is None else nxt.id)
