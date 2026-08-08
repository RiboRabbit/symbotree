"""COGARCH-3503 — ops opt-in σ load gate unit tests."""

from __future__ import annotations

import json
import shutil
from pathlib import Path

from symbotree_orchestrator.catalog import load_catalog, repo_root_from
from symbotree_orchestrator.ops_opt_in_sigma_load import (
    EVIDENCE_OUT_REL,
    LOAD_FLAG,
    WORLD_3406_REL,
    build_evidence,
    evaluate_gate_prechecks,
    verify_ops_opt_in_sigma_load,
    write_evidence,
)
from symbotree_orchestrator.proof_of_arrival import EVIDENCE_PINS


def _root() -> Path:
    return repo_root_from(Path(__file__))


def test_live_tree_precheck_passes():
    root = _root()
    pre = evaluate_gate_prechecks(root)
    assert pre["ok"] is True
    assert pre["fail_closed_reasons"] == []
    assert pre["poa"]["arrival"] is True
    assert pre["world_3406"]["gate_pass"] is True
    assert pre["world_3406"]["promote_ready"] is True
    assert pre["world_3406"]["fixture_heavy"] is False
    assert pre["world_3406"]["content_hash_match_3406"] is True
    assert pre["load_enabled_default"] is False
    assert pre["e5_closed"] is True
    assert pre["load_flag"] == LOAD_FLAG


def test_verify_helper_ok_when_catalog_closed():
    root = _root()
    result = verify_ops_opt_in_sigma_load(root)
    assert result["ok"] is True
    evidence = result["evidence"]
    assert evidence["load_enabled_default"] is False
    assert evidence["opt_in_path_documented"] is True
    assert evidence["edge_byte_stable"] is True
    assert evidence["e5_closed"] is True
    assert evidence["catalog"]["COGARCH-3503"] == "implemented"
    assert evidence["catalog"]["next_open_33"] is None
    assert evidence["catalog"]["E5"] == "closed"


def test_write_evidence_to_temp(tmp_path: Path):
    root = _root()
    out = tmp_path / "COGARCH-3503-ops-opt-in-load-evidence.json"
    result = write_evidence(root, path=out)
    assert result["ok"] is True
    assert out.is_file()
    data = json.loads(out.read_text(encoding="utf-8"))
    assert data["ticket"] == "COGARCH-3503"
    assert data["ok"] is True
    assert data["load_enabled_default"] is False


def test_write_evidence_skips_committed_without_env(monkeypatch):
    root = _root()
    monkeypatch.delenv("SYMBOTREE_WRITE_SIGMA_EVIDENCE", raising=False)
    target = root / EVIDENCE_OUT_REL
    before = target.read_bytes() if target.is_file() else None
    result = write_evidence(root)
    after = target.read_bytes() if target.is_file() else None
    assert result.get("committed_write_skipped") is True
    assert before == after


def test_refuse_when_poa_arrival_false(tmp_path: Path):
    root = _root()
    shadow = tmp_path / "repo"
    # Minimal shadow: copy only what the precheck needs, then break PoA.
    for rel in (
        "docs/project-files/15-cognitive/COGARCH-3502-proof-of-arrival.json",
        "docs/project-files/15-cognitive/COGARCH-3503-ops-opt-in-sigma-load-adr.md",
        "docs/project-files/14-world/WORLD-3406-cal-kpi-gate-evidence.json",
        "docs/project-files/14-world/WORLD-3404-load-path-evidence.json",
        "crates/symbotree-daemon/src/ontology.rs",
        "crates/symbotree-daemon/src/allowlist.rs",
        "agents/tickets.yaml",
    ):
        src = root / rel
        dst = shadow / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, dst)
    # Also copy PoA-pinned siblings referenced by verify_proof_of_arrival.
    for pin_rel in EVIDENCE_PINS:
        src = root / pin_rel
        dst = shadow / pin_rel
        if src.is_file() and not dst.is_file():
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(src, dst)
    # Copy homeostasis / world sources referenced by PoA row F.
    for rel in (
        "crates/symbotree-daemon/src/homeostasis.rs",
        "crates/symbotree-daemon/src/world.rs",
    ):
        src = root / rel
        dst = shadow / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, dst)

    poa_path = shadow / "docs/project-files/15-cognitive/COGARCH-3502-proof-of-arrival.json"
    poa = json.loads(poa_path.read_text(encoding="utf-8"))
    poa["arrival"] = False
    poa["blocking_rows"] = ["A"]
    poa_path.write_text(json.dumps(poa, indent=2, sort_keys=True) + "\n", encoding="utf-8")

    pre = evaluate_gate_prechecks(shadow)
    assert pre["ok"] is False
    assert "poa_arrival_false" in pre["fail_closed_reasons"]


def test_refuse_stale_3406_hash(tmp_path: Path):
    root = _root()
    shadow = tmp_path / "repo"
    for pin_rel in EVIDENCE_PINS:
        src = root / pin_rel
        dst = shadow / pin_rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, dst)
    for rel in (
        "docs/project-files/15-cognitive/COGARCH-3502-proof-of-arrival.json",
        "docs/project-files/15-cognitive/COGARCH-3503-ops-opt-in-sigma-load-adr.md",
        "docs/project-files/14-world/WORLD-3404-load-path-evidence.json",
        "crates/symbotree-daemon/src/ontology.rs",
        "crates/symbotree-daemon/src/allowlist.rs",
        "crates/symbotree-daemon/src/homeostasis.rs",
        "crates/symbotree-daemon/src/world.rs",
        "agents/tickets.yaml",
    ):
        src = root / rel
        dst = shadow / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        if not dst.is_file():
            shutil.copy2(src, dst)

    gate_path = shadow / WORLD_3406_REL
    gate = json.loads(gate_path.read_text(encoding="utf-8"))
    auth = gate.setdefault("artifact_authority", {})
    auth["content_hash_match_3406"] = False
    auth["artifact_content_hash"] = "0" * 64
    gate_path.write_text(json.dumps(gate, indent=2, sort_keys=True) + "\n", encoding="utf-8")

    pre = evaluate_gate_prechecks(shadow)
    assert pre["ok"] is False
    # Pin fails first (bytes changed) and/or content_hash mismatch.
    assert any(
        r.startswith("world_3406_pin_") or r == "content_hash_mismatch_3406"
        for r in pre["fail_closed_reasons"]
    )


def test_catalog_phase33_closed():
    catalog = load_catalog(_root())
    t = catalog.get("COGARCH-3503")
    assert t is not None
    assert t.status == "implemented"
    assert catalog.next_open(33) is None
    assert catalog.get("COGARCH-3502").status == "implemented"


def test_build_evidence_schema_fields():
    evidence = build_evidence(_root())
    for key in (
        "ok",
        "load_enabled_default",
        "opt_in_path_documented",
        "gate_prechecks",
        "weight_source_honesty",
        "edge_byte_stable",
        "e5_closed",
        "falsification",
    ):
        assert key in evidence
    assert evidence["load_enabled_default"] is False
