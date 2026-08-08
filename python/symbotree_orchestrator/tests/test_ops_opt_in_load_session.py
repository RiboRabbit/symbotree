"""COGARCH-3504 — opt-in calibrated-load session unit tests."""

from __future__ import annotations

import json
import os
from pathlib import Path

from symbotree_orchestrator.catalog import load_catalog, repo_root_from
from symbotree_orchestrator.ops_opt_in_load_session import (
    EVIDENCE_OUT_REL,
    LOAD_FLAG,
    RUST_FIXTURE_CONTENT_HASH,
    ScopedLoadEnv,
    build_evidence,
    calibrated_honesty_stamp,
    exercise_session_opt_in,
    inspect_ontology_session_markers,
    verify_ops_opt_in_load_session,
    write_evidence,
)


def _root() -> Path:
    return repo_root_from(Path(__file__))


def test_calibrated_honesty_stamp_echoes_hash():
    assert (
        calibrated_honesty_stamp(RUST_FIXTURE_CONTENT_HASH)
        == f"calibrated:{RUST_FIXTURE_CONTENT_HASH}"
    )


def test_scoped_load_env_restores_absent(monkeypatch):
    monkeypatch.delenv(LOAD_FLAG, raising=False)
    assert LOAD_FLAG not in os.environ
    with ScopedLoadEnv("1") as scoped:
        assert scoped.enabled is True
        assert os.environ.get(LOAD_FLAG) == "1"
    assert LOAD_FLAG not in os.environ


def test_scoped_load_env_restores_prior(monkeypatch):
    monkeypatch.setenv(LOAD_FLAG, "0")
    with ScopedLoadEnv("1"):
        assert os.environ.get(LOAD_FLAG) == "1"
    assert os.environ.get(LOAD_FLAG) == "0"


def test_scoped_load_env_restores_on_exception(monkeypatch):
    monkeypatch.delenv(LOAD_FLAG, raising=False)
    try:
        with ScopedLoadEnv("1"):
            assert os.environ.get(LOAD_FLAG) == "1"
            raise RuntimeError("boom")
    except RuntimeError:
        pass
    assert LOAD_FLAG not in os.environ


def test_ontology_markers_cover_honesty_and_rollback():
    markers = inspect_ontology_session_markers(_root())
    assert markers["has_calibrated_load_test"] is True
    assert markers["has_default_fixed_test"] is True
    assert markers["has_refuse_feature_dim_test"] is True
    assert markers["has_refuse_missing_keys_test"] is True
    assert markers["weight_source_calibrated_echo"] is True
    assert markers["rollback_to_fixed_in_test"] is True
    assert markers["with_clean_env_guard"] is True
    assert markers["expected_calibrated_stamp"] == (
        f"calibrated:{RUST_FIXTURE_CONTENT_HASH}"
    )


def test_exercise_session_opt_in_live_tree(monkeypatch):
    monkeypatch.delenv(LOAD_FLAG, raising=False)
    session = exercise_session_opt_in(_root())
    assert session["ok"] is True, session["fail_closed_reasons"]
    assert session["session_opt_in_exercised"] is True
    assert session["weight_source_calibrated_echo"] is True
    assert session["rollback_to_fixed"] is True
    assert session["poa_arrival_cited"] is True
    assert session["load_enabled_default"] is False
    assert session["e5_closed"] is True
    assert session["p_load"]["ok"] is True
    assert LOAD_FLAG not in os.environ


def test_verify_helper_ok_when_catalog_closed():
    result = verify_ops_opt_in_load_session(_root())
    assert result["ok"] is True
    evidence = result["evidence"]
    assert evidence["load_enabled_default"] is False
    assert evidence["session_opt_in_exercised"] is True
    assert evidence["weight_source_calibrated_echo"] is True
    assert evidence["rollback_to_fixed"] is True
    assert evidence["poa_arrival_cited"] is True
    assert evidence["e5_closed"] is True
    assert evidence["edge_byte_stable"] is True
    assert evidence["catalog"]["COGARCH-3504"] == "implemented"
    assert evidence["catalog"]["COGARCH-3503"] == "implemented"
    assert evidence["catalog"]["next_open_34"] is None
    assert evidence["catalog"]["E5"] == "closed"


def test_write_evidence_to_temp(tmp_path: Path):
    out = tmp_path / "COGARCH-3504-opt-in-load-session-evidence.json"
    result = write_evidence(_root(), path=out)
    assert result["ok"] is True
    assert out.is_file()
    data = json.loads(out.read_text(encoding="utf-8"))
    assert data["ticket"] == "COGARCH-3504"
    assert data["ok"] is True
    assert data["load_enabled_default"] is False
    assert data["session_opt_in_exercised"] is True
    assert data["weight_source_calibrated_echo"] is True
    assert data["rollback_to_fixed"] is True
    assert data["e5_closed"] is True


def test_write_evidence_skips_committed_without_env(monkeypatch):
    root = _root()
    monkeypatch.delenv("SYMBOTREE_WRITE_SIGMA_EVIDENCE", raising=False)
    target = root / EVIDENCE_OUT_REL
    before = target.read_bytes() if target.is_file() else None
    result = write_evidence(root)
    after = target.read_bytes() if target.is_file() else None
    assert result.get("committed_write_skipped") is True
    assert before == after


def test_catalog_phase34_closed():
    catalog = load_catalog(_root())
    t = catalog.get("COGARCH-3504")
    assert t is not None
    assert t.status == "implemented"
    assert catalog.next_open(34) is None
    assert catalog.get("COGARCH-3503").status == "implemented"


def test_build_evidence_schema_fields():
    evidence = build_evidence(_root())
    for key in (
        "ok",
        "load_enabled_default",
        "session_opt_in_exercised",
        "weight_source_calibrated_echo",
        "rollback_to_fixed",
        "e5_closed",
        "edge_byte_stable",
        "poa_arrival_cited",
        "falsification",
    ):
        assert key in evidence
    assert evidence["load_enabled_default"] is False


def test_refuse_session_when_load_flag_already_on(monkeypatch):
    monkeypatch.setenv(LOAD_FLAG, "1")
    session = exercise_session_opt_in(_root())
    assert session["ok"] is False
    assert "load_flag_already_on_before_session" in session["fail_closed_reasons"]
