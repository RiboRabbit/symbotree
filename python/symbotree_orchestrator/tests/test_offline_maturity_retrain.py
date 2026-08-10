"""COGARCH-3522 — offline maturity retrain / pin rotation tests."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path

import pytest

from symbotree_orchestrator.durable_plastic_artifact import (
    build_artifact,
    maturity_sha256,
    plastic_content_hash,
    promote_refuse_maturity,
)
from symbotree_orchestrator.offline_maturity_retrain import (
    ENV_MATURITY_RETRAIN,
    EXPECTED_MATURITY_HASH,
    EXPECTED_MATURITY_SHA256,
    GRANT_TEXT_SHA256,
    PRIOR_MATURITY_CONTENT_HASH,
    PRIOR_MATURITY_SHA256,
    TICKET,
    human_unlock_3522_maturity_retrain,
    maturity_retrain_enabled,
    maturity_weights_flat,
    measure_retrain_kpis,
    migrate_plastic_adapter,
    refuse_stale_plastic,
    retrain_gate_matrix,
    run_offline_retrain,
    verify_offline_maturity_retrain,
    write_evidence,
)
from symbotree_orchestrator.online_plasticity import (
    DEFAULT_CLIP_EPS,
    FLAT_DIM,
    offline_prior_flat,
)


def _root() -> Path:
    return Path(__file__).resolve().parents[3]


def test_unlock_continuity_granted() -> None:
    unlock = human_unlock_3522_maturity_retrain()
    assert unlock["human_unlock_3517"]["authorizes_maturity_retrain"] is False
    assert unlock["human_unlock_3522_maturity_retrain"]["status"] == "granted"
    assert unlock["human_unlock_3522_maturity_retrain"]["grant_text_sha256"] == (
        GRANT_TEXT_SHA256
    )
    assert "#211" in unlock["continuity_refs"]["impl_pr"]


def test_retrain_pin_default_off(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv(ENV_MATURITY_RETRAIN, raising=False)
    assert maturity_retrain_enabled() is False
    monkeypatch.setenv(ENV_MATURITY_RETRAIN, "1")
    assert maturity_retrain_enabled() is True


def test_committed_pin_is_rotated() -> None:
    root = _root()
    doc = json.loads((root / ".symbotree/sigma-weights-maturity-v1.json").read_text())
    assert doc["content_hash"] == EXPECTED_MATURITY_HASH
    assert doc["content_hash"] != PRIOR_MATURITY_CONTENT_HASH
    assert maturity_sha256(root) == EXPECTED_MATURITY_SHA256
    assert maturity_sha256(root) != PRIOR_MATURITY_SHA256
    fixture = root / "docs/project-files/14-world/fixtures/sigma-weights-maturity-v1.json"
    assert hashlib.sha256(fixture.read_bytes()).hexdigest() == EXPECTED_MATURITY_SHA256
    assert doc.get("retrain_ticket") == TICKET


def test_prior_archive_recoverable() -> None:
    root = _root()
    prior = root / (
        "docs/project-files/14-world/fixtures/"
        "prior-maturity-ee35f1f-sigma-weights-maturity-v1.json"
    )
    assert prior.is_file()
    raw = prior.read_bytes()
    assert hashlib.sha256(raw).hexdigest() == PRIOR_MATURITY_SHA256
    doc = json.loads(raw)
    assert doc["content_hash"] == PRIOR_MATURITY_CONTENT_HASH


def test_dry_retrain_to_temp_does_not_clobber_pin(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = _root()
    monkeypatch.delenv(ENV_MATURITY_RETRAIN, raising=False)
    before = (root / ".symbotree/sigma-weights-maturity-v1.json").read_bytes()
    art = tmp_path / "maturity.json"
    out = run_offline_retrain(root, artifact_path=art, write_committed_pins=False)
    assert out["ok"] is True
    assert out["hash_rotated"] is True
    assert out["new_maturity_content_hash"] == EXPECTED_MATURITY_HASH
    assert out["new_maturity_sha256"] == EXPECTED_MATURITY_SHA256
    assert out["n_train"] == 125
    assert out["n_held"] == 42
    assert art.is_file()
    assert hashlib.sha256(art.read_bytes()).hexdigest() == EXPECTED_MATURITY_SHA256
    assert (root / ".symbotree/sigma-weights-maturity-v1.json").read_bytes() == before


def test_committed_write_refused_without_pin(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    root = _root()
    monkeypatch.delenv(ENV_MATURITY_RETRAIN, raising=False)
    before = maturity_sha256(root)
    out = run_offline_retrain(root, write_committed_pins=True)
    assert out["ok"] is False
    assert out["reason"] == "retrain_pin_off"
    assert maturity_sha256(root) == before


def test_stale_plastic_refused() -> None:
    root = _root()
    doc = json.loads((root / ".symbotree/sigma-weights-maturity-v1.json").read_text())
    current = doc["content_hash"]
    stale = build_artifact(offline_prior_flat(), promote_ready=False, updates_applied=1)
    stale["prior_hash"] = PRIOR_MATURITY_CONTENT_HASH
    stale["content_hash"] = plastic_content_hash(
        offline_prior_flat(), PRIOR_MATURITY_CONTENT_HASH, DEFAULT_CLIP_EPS, False, 1
    )
    refused = refuse_stale_plastic(stale, current)
    assert refused["refused"] is True
    assert refused["reason"] == "durable_prior_hash_mismatch"


def test_plastic_migrate_and_clip() -> None:
    root = _root()
    mat = json.loads((root / ".symbotree/sigma-weights-maturity-v1.json").read_text())
    new_prior = maturity_weights_flat(mat)
    frozen = offline_prior_flat()
    w = list(frozen)
    w[1] = frozen[1] + 0.1
    old = build_artifact(w, promote_ready=False, updates_applied=3)
    old["prior_hash"] = PRIOR_MATURITY_CONTENT_HASH
    old["content_hash"] = plastic_content_hash(
        w, PRIOR_MATURITY_CONTENT_HASH, DEFAULT_CLIP_EPS, False, 3
    )
    migrated = migrate_plastic_adapter(old, new_prior, EXPECTED_MATURITY_HASH)
    assert migrated["migrated"] is True
    assert migrated["clip_ok"] is True
    art = migrated["artifact"]
    assert art["prior_hash"] == EXPECTED_MATURITY_HASH
    assert art["migrated_from_prior_hash"] == PRIOR_MATURITY_CONTENT_HASH
    assert max(abs(art["weights"][i] - new_prior[i]) for i in range(FLAT_DIM)) <= (
        DEFAULT_CLIP_EPS + 1e-12
    )


def test_promote_maturity_still_refused() -> None:
    refuse = promote_refuse_maturity(
        ".symbotree/sigma-weights-maturity-v1.json", promote_ready=True
    )
    assert refuse["ok"] is False
    assert refuse["reason"] == "maturity_path_forbidden"
    assert refuse["maturity_fs_mutated"] is False


def test_gate_matrix_default_ci_no_write() -> None:
    rows = retrain_gate_matrix()
    default = next(r for r in rows if r["reason"] == "default_ci_pins")
    assert default["committed_write"] is False
    armed = next(r for r in rows if r["reason"] == "audited_rotation_armed")
    assert armed["committed_write"] is True


def test_kpis_and_verify() -> None:
    root = _root()
    kpis = measure_retrain_kpis(root)
    assert kpis["ok"] is True
    assert kpis["cal_beats_w0"] is True
    assert kpis["stale_plastic_refused"] is True
    assert kpis["migrate_clip_ok"] is True
    live = {
        "fs_identity": "session",
        "hubs": [{"weight_source": f"calibrated:{EXPECTED_MATURITY_HASH}"}],
        "plasticity": {
            "ticket": "COGARCH-3515",
            "retrain_ticket": TICKET,
            "crdt_ticket": "COGARCH-3521",
            "stitch_ticket": "COGARCH-3520",
            "remote_ticket": "COGARCH-3519",
            "sync_ticket": "COGARCH-3518",
            "durable_ticket": "COGARCH-3517",
            "sync_applied": False,
            "crdt_applied": False,
            "durable_written": False,
            "promote_ready": False,
            "tint_applied": False,
            "maturity_fs_mutated": False,
            "mcp_tools_new": 0,
            "prior_hash": EXPECTED_MATURITY_HASH,
            "cal_gate": {
                "passed": True,
                "expected_hash": EXPECTED_MATURITY_HASH,
                "weight_source": f"calibrated:{EXPECTED_MATURITY_HASH}",
            },
        },
        "sticky": {"e4_fs_stitch": "absent_single_host_poc"},
        "e_infinity": {"ticket": "COGARCH-3514"},
        "quotient": {"ticket": "COGARCH-3509"},
    }
    ev = verify_offline_maturity_retrain(root, live_probe=live)
    assert ev["verify_ok"] is True
    assert ev["expected_maturity_content_hash"] == EXPECTED_MATURITY_HASH


def test_write_evidence_roundtrip(tmp_path: Path) -> None:
    root = _root()
    out = tmp_path / "ev.json"
    ev = write_evidence(root, path=out)
    assert out.is_file()
    assert ev["verify_ok"] is True
    loaded = json.loads(out.read_text())
    assert loaded["ticket"] == TICKET
