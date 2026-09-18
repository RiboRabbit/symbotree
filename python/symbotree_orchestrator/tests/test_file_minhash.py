"""CACHE-4406 MinHash file-dedup retrieval lockstep tests."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path

from symbotree_orchestrator.file_minhash import (
    CLAIM_BOUND,
    FIXTURE_REL,
    JACCARD_FLOOR,
    ROLE_RETRIEVAL_ONLY,
    SCHEMA_REL,
    SKETCH_PREFIX,
    TICKET,
    FileMinHashSketch,
    detect_near_duplicate_files,
    detect_near_duplicate_files_unchecked,
    is_file_minhash_sketch,
    load_fixture_rows,
    rank_pack_candidates,
    refuse_as_surgery_hash,
)
from symbotree_orchestrator.mission_compiler import (
    MATURITY_CONTENT_HASH,
    MATURITY_SHA256_PIN,
    MAX_PLAYBOOKS,
    PLAYBOOKS_FINGERPRINT_SIDECAR_REL,
    compile_mission,
    playbook_fingerprints_match_sidecar,
)
from symbotree_orchestrator.playbook_observation import playbook_catalog_len

ROOT = Path(__file__).resolve().parents[3]


def _rows() -> list[dict]:
    return load_fixture_rows(ROOT)


def _source(fid: str) -> str:
    for row in _rows():
        if row["id"] == fid:
            return str(row["source"])
    raise AssertionError(fid)


def test_cache_4406_fixture_schema_and_tagged_sketch():
    rows = _rows()
    assert len(rows) >= 3
    schema = json.loads((ROOT / SCHEMA_REL).read_text(encoding="utf-8"))
    assert schema["properties"]["role"]["const"] == ROLE_RETRIEVAL_ONLY
    ids = {row["id"] for row in rows}
    assert {"near-a", "near-b", "reorder-ba"} <= ids
    for row in rows:
        assert row["ticket"] == TICKET
        assert row["role"] == ROLE_RETRIEVAL_ONLY
        assert row["not_h_node"] is True
        assert row["not_nodes_hash"] is True
        assert row["not_surgery_address"] is True
        sketch = FileMinHashSketch.from_source(row["source"])
        encoded = sketch.encode()
        assert encoded.startswith(SKETCH_PREFIX)
        assert len(encoded) != 64
        assert sketch.role() == ROLE_RETRIEVAL_ONLY
        content = hashlib.sha256(row["source"].encode("utf-8")).hexdigest()
        assert encoded != content


def test_cache_4406_near_dup_not_same_bytes():
    a = _source("near-a")
    b = _source("near-b")
    assert a != b
    sa = FileMinHashSketch.from_source(a)
    sb = FileMinHashSketch.from_source(b)
    assert sa.shares_band(sb)
    assert sa.estimated_jaccard(sb) >= JACCARD_FLOOR
    assert sa.encode() != sb.encode()
    hits = detect_near_duplicate_files_unchecked([("a.py", a), ("b.py", b)])
    assert len(hits) == 1
    assert hits[0]["role"] == ROLE_RETRIEVAL_ONLY


def test_cache_4406_reorder_token_set_matches_still_not_identity():
    sa = FileMinHashSketch.from_source(_source("near-a"))
    sr = FileMinHashSketch.from_source(_source("reorder-ba"))
    assert sa.encode() == sr.encode()
    assert is_file_minhash_sketch(sa.encode())
    refuse = refuse_as_surgery_hash(sa.encode())
    assert refuse is not None
    assert refuse["ok"] is False
    assert refuse["applied"] == 0
    assert refuse["refuse_code"] == "stale_hash"
    assert refuse["ticket"] == TICKET
    assert refuse["file_minhash_claim_bound"] == CLAIM_BOUND
    assert refuse_as_surgery_hash("cafebabe") is None


def test_cache_4406_default_detect_fail_closed(monkeypatch):
    monkeypatch.delenv("SYMBOTREE_FILE_MINHASH_RETRIEVAL", raising=False)
    files = [("a.py", _source("near-a")), ("b.py", _source("near-b"))]
    assert detect_near_duplicate_files(files) == []
    assert rank_pack_candidates(_source("near-a"), files) == []


def test_cache_4406_catalog_and_rails_unchanged():
    assert playbook_catalog_len() == 20
    assert playbook_catalog_len() <= MAX_PLAYBOOKS
    sidecar = json.loads((ROOT / PLAYBOOKS_FINGERPRINT_SIDECAR_REL).read_text(encoding="utf-8"))
    assert playbook_fingerprints_match_sidecar(sidecar)
    assert sidecar["catalog_size"] == 20
    names = [row["name"] for row in sidecar.get("mcp_tools") or []]
    assert "god_nodes" not in names
    assert "query_graph" not in names
    assert "fuzzy_cache" not in names
    job_a = compile_mission("edit allowlist.rs::from_names")
    assert job_a["playbook_id"] == "locate_edit_known_symbol"
    assert job_a["next_calls"][0]["tool"] == "query_ast_node"
    assert job_a["next_calls"][1]["arguments"]["mode"] == "edit"
    assert job_a["q_tiebreak_applied"] is False
    assert job_a["mcp_tools_new"] == 0
    assert job_a["maturity_pin_sha256"] == MATURITY_SHA256_PIN
    assert job_a["maturity_pin_content_hash"] == MATURITY_CONTENT_HASH
    connect = compile_mission("how does foo connect to bar")
    assert connect["playbook_id"] == "world_navigate"
    assert connect["next_calls"][0]["tool"] == "query_ast_node"
    assert connect["next_calls"][1]["tool"] == "query_ast_node"
    assert connect["next_calls"][2]["arguments"]["mode"] == "travel"


def test_cache_4406_fixture_file_exists():
    assert (ROOT / FIXTURE_REL).is_file()
