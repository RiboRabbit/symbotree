"""WORLD-4015 SCIP ingest lockstep tests."""

from __future__ import annotations

import json
from pathlib import Path

from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.mission_compiler import (
    MATURITY_CONTENT_HASH,
    MATURITY_SHA256_PIN,
    MAX_PLAYBOOKS,
    PLAYBOOKS_FINGERPRINT_SIDECAR_REL,
    compile_mission,
    playbook_fingerprints_match_sidecar,
)
from symbotree_orchestrator.playbook_observation import playbook_catalog_len
from symbotree_orchestrator.scip_ingest import (
    CLAIM_BOUND,
    EXTERNAL_STUB_PATH,
    FIXTURE_REL,
    ROLE_EXTRACTOR_ADAPTER,
    SCHEMA_REL,
    SYMBOL_PREFIX,
    TICKET,
    encode_symbol,
    ingest_enabled,
    is_scip_symbol_wire,
    load_committed_fixture,
    refuse_as_surgery_hash,
)

ROOT = Path(__file__).resolve().parents[3]


def test_world_4015_fixture_schema_and_tagged_wires():
    graph = load_committed_fixture(ROOT)
    assert graph.never_dangles()
    assert graph.stub_count() >= 1
    assert graph.extracted_count() >= 1
    assert graph.ambiguous_count() >= 1
    schema = json.loads((ROOT / SCHEMA_REL).read_text(encoding="utf-8"))
    assert schema["properties"]["role"]["const"] == ROLE_EXTRACTOR_ADAPTER
    fixture = json.loads((ROOT / FIXTURE_REL).read_text(encoding="utf-8"))
    assert fixture["ticket"] == TICKET
    assert fixture["not_h_node"] is True
    assert fixture["not_nodes_hash"] is True
    assert fixture["not_surgery_address"] is True
    for node in graph.nodes:
        assert node.symbol_wire.startswith(SYMBOL_PREFIX)
        assert len(node.symbol_wire) != 64
        assert is_scip_symbol_wire(node.symbol_wire)
    assert is_scip_symbol_wire(EXTERNAL_STUB_PATH)
    assert not is_scip_symbol_wire("cafebabe")
    assert any(node.path == EXTERNAL_STUB_PATH for node in graph.nodes)


def test_world_4015_refuse_scip_as_surgery_hash():
    encoded = encode_symbol("rust . missing/external_bar().")
    refuse = refuse_as_surgery_hash(encoded)
    assert refuse is not None
    assert refuse["ok"] is False
    assert refuse["applied"] == 0
    assert refuse["refuse_code"] == "stale_hash"
    assert refuse["ticket"] == TICKET
    assert refuse["scip_ingest_role"] == ROLE_EXTRACTOR_ADAPTER
    assert refuse["scip_ingest_claim_bound"] == CLAIM_BOUND
    assert refuse["mcp_tools_new"] == 0
    assert refuse_as_surgery_hash("deadbeef") is None


def test_world_4015_default_fail_closed_and_catalog():
    assert ingest_enabled() is False
    catalog = load_catalog(ROOT)
    assert catalog.get("WORLD-4015") is None
    assert playbook_catalog_len() == 20
    assert playbook_catalog_len() <= MAX_PLAYBOOKS
    sidecar = json.loads((ROOT / PLAYBOOKS_FINGERPRINT_SIDECAR_REL).read_text(encoding="utf-8"))
    assert playbook_fingerprints_match_sidecar(sidecar)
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
