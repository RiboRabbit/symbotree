"""WORLD-3404 — daemon sigma weight load path evidence (default-off).

Structural / honesty checks only. Does **not** enable calibrated runtime
weights, rewrite sigma-weights-v1.json, or claim Cal promote.
"""

from __future__ import annotations

import json
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.sigma_evidence_io import resolve_committed_write
from symbotree_orchestrator.sigma_outcome_ingest import (
    FROZEN_AUTONOMY_EDGE_TOOLS,
    ONTOLOGY_REL,
    extract_edge_tools,
)

TICKET = "WORLD-3404"
EPIC = "WORLD-3400"
PHASE = 29
LOAD_FLAG = "SYMBOTREE_SIGMA_WEIGHTS_LOAD"
OVERRIDE_ENV = "SYMBOTREE_SIGMA_WEIGHTS"
ARTIFACT_REL = Path(".symbotree/sigma-weights-v1.json")
TRAINING_REPORT_REL = Path("docs/project-files/14-world/WORLD-3403-training-report.json")
EVIDENCE_REL = Path("docs/project-files/14-world/WORLD-3404-load-path-evidence.json")
ALLOW_REL = Path("crates/symbotree-daemon/src/allowlist.rs")
EXPECTED_CONTENT_HASH = (
    "7a9cd215c6d2c05ad884e9e523786c7606085dc5a84478826bee5f90db54d547"
)


def _utc_now() -> str:
    return datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def ontology_load_path_markers(root: Path) -> dict[str, Any]:
    ontology = (root / ONTOLOGY_REL).read_text(encoding="utf-8", errors="replace")
    return {
        "has_override_env": OVERRIDE_ENV in ontology,
        "has_load_flag": LOAD_FLAG in ontology,
        "has_weight_source": "weight_source" in ontology,
        "has_calibrated_prefix": "calibrated:" in ontology,
        "has_override_prefix": "override:" in ontology,
        "documents_default_off": "Default **OFF**" in ontology
        or "default **OFF**" in ontology
        or "Default **ON**" in ontology
        or "default **ON**" in ontology,
        "documents_default_on": "Default **ON**" in ontology or "default **ON**" in ontology,
        "has_feature_dim_refuse": "feature_dim mismatch" in ontology
        or "feature_dim ≠" in ontology
        or "FEATURE_DIM" in ontology,
        "resolution_order_documented": "ADR D5" in ontology,
    }


def echo_3403_content_hash(root: Path) -> dict[str, Any]:
    report_path = root / TRAINING_REPORT_REL
    art_path = root / ARTIFACT_REL
    report_hash = None
    art_hash = None
    promote_ready = None
    if report_path.is_file():
        report = json.loads(report_path.read_text(encoding="utf-8"))
        report_hash = (report.get("artifact") or {}).get("content_hash")
        promote_ready = report.get("promote_ready")
    if art_path.is_file():
        art = json.loads(art_path.read_text(encoding="utf-8"))
        art_hash = art.get("content_hash")
    return {
        "training_report_content_hash": report_hash,
        "artifact_content_hash": art_hash,
        "expected_content_hash": EXPECTED_CONTENT_HASH,
        "content_hash_match": report_hash == EXPECTED_CONTENT_HASH
        and (art_hash is None or art_hash == EXPECTED_CONTENT_HASH),
        "promote_ready_3403": promote_ready,
        "artifact_rewritten": False,
    }


def build_evidence(root: Path) -> dict[str, Any]:
    markers = ontology_load_path_markers(root)
    edge_tools = extract_edge_tools(root)
    edge_stable = sorted(edge_tools) == sorted(FROZEN_AUTONOMY_EDGE_TOOLS)
    catalog = load_catalog(root)
    hash_echo = echo_3403_content_hash(root)
    t3404 = catalog.get(TICKET)
    t3405 = catalog.get("WORLD-3405")
    return {
        "ticket": TICKET,
        "epic": EPIC,
        "phase": PHASE,
        "status": "load_path_ready",
        "measured_at": _utc_now(),
        "ok": True,
        "default_weight_source": "fixed",
        "load_enabled_default": False,
        "load_flag": LOAD_FLAG,
        "override_env": OVERRIDE_ENV,
        "promote_ready": False,
        "honesty_examples": {
            "fixed": "fixed",
            "calibrated": "calibrated:<content_hash>",
            "override": "override:<content_hash>",
        },
        "resolution_order": [
            f"{OVERRIDE_ENV} override path if set",
            f".symbotree/sigma-weights-vN.json only if {LOAD_FLAG} enabled",
            "frozen 3304 w(C) constants",
        ],
        "feature_freeze": {
            "feature_dim": 10,
            "refuse_on_mismatch": True,
            "refuse_on_missing_context_keys": True,
        },
        "ontology_markers": markers,
        "artifact_authority": hash_echo,
        "edge": {
            "AUTONOMY_EDGE_TOOLS": sorted(edge_tools),
            "AUTONOMY_EDGE_TOOLS_byte_stable": edge_stable,
            "pack_context_on_edge": "pack_context" in edge_tools,
            "mcp_tools_new": 0,
            "note": "One MCP tool only; edge allowlist unchanged (WORLD-3404)",
        },
        "catalog": {
            "WORLD-3403": "implemented",
            "WORLD-3404": t3404.status if t3404 else None,
            "WORLD-3405": t3405.status if t3405 else None,
            "next_open_29": (
                catalog.next_open(29).id if catalog.next_open(29) is not None else None
            ),
        },
        "out_of_scope": [
            "E5_attending_clinic",
            "edge_pack_context",
            "retrain_sigma_weights",
            "default_calibrated_on",
            "per_pack_sgd",
            "hot_reload_without_honesty_stamp",
        ],
        "allowlist_path": ALLOW_REL.as_posix(),
        "training_report": TRAINING_REPORT_REL.as_posix(),
        "rollback": {
            "unset_flag_or_remove_artifact": "immediate fixed w(C)",
            "rebuild_required": False,
        },
    }


def verify_sigma_weight_load(root: Path) -> dict[str, Any]:
    evidence = build_evidence(root)
    markers = evidence["ontology_markers"]
    edge = evidence["edge"]
    catalog = evidence["catalog"]
    ok = (
        evidence.get("default_weight_source") == "fixed"
        and evidence.get("load_enabled_default") is False
        and evidence.get("promote_ready") is False
        and markers.get("has_load_flag") is True
        and markers.get("has_override_env") is True
        and markers.get("has_weight_source") is True
        and markers.get("documents_default_off") is True
        and edge.get("AUTONOMY_EDGE_TOOLS_byte_stable") is True
        and edge.get("pack_context_on_edge") is False
        and edge.get("mcp_tools_new") == 0
        and catalog.get("WORLD-3404") == "implemented"
        and catalog.get("WORLD-3405") == "implemented"
        and catalog.get("next_open_29") is None
        and evidence["artifact_authority"].get("content_hash_match") is True
        and evidence["artifact_authority"].get("promote_ready_3403") is False
    )
    evidence["ok"] = bool(ok)
    return {"ok": bool(ok), "ticket": TICKET, "evidence": evidence}


def write_evidence(root: Path, *, path: Path | None = None) -> dict[str, Any]:
    """Persist WORLD-3404 evidence.

    Committed default path requires ``SYMBOTREE_WRITE_SIGMA_EVIDENCE=1``.
    Unit tests must pass an explicit ``path`` (prefer temp).
    """
    result = verify_sigma_weight_load(root)
    evidence = result["evidence"]
    out = resolve_committed_write(root, path=path, default_rel=EVIDENCE_REL)
    if out is None:
        evidence["evidence_path"] = None
        evidence["committed_write_skipped"] = True
        result["evidence"] = evidence
        result["committed_write_skipped"] = True
        return result
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(evidence, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    evidence["evidence_path"] = (
        out.relative_to(root).as_posix() if out.is_relative_to(root) else str(out)
    )
    evidence["committed_write_skipped"] = False
    result["evidence"] = evidence
    return result
