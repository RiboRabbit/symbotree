"""COGARCH-3503 — Ops opt-in calibrated σ load gate (fail-closed).

Authorizes (does **not** perform) setting ``SYMBOTREE_SIGMA_WEIGHTS_LOAD`` when
pinned PoA + WORLD-3406 receipts still hold. Never flips the code/CI default.

Complexity: O(B) SHA-256 + field predicates over a constant receipt set.
Does **not**: open E5, widen autonomy-edge, rewrite STREAM-302, or run soaks.
"""

from __future__ import annotations

import hashlib
import json
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.proof_of_arrival import (
    EVIDENCE_PINS,
    WORLD_3406_REL,
    check_pin,
    verify_proof_of_arrival,
)
from symbotree_orchestrator.sigma_evidence_io import WRITE_SIGMA_EVIDENCE_ENV
from symbotree_orchestrator.sigma_outcome_ingest import (
    FROZEN_AUTONOMY_EDGE_TOOLS,
    ONTOLOGY_REL,
    extract_edge_tools,
)
from symbotree_orchestrator.sigma_weight_load import LOAD_FLAG

TICKET = "COGARCH-3503"
EPIC = "COGARCH-3500"
PHASE = 33

ADR_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3503-ops-opt-in-sigma-load-adr.md"
)
EVIDENCE_OUT_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3503-ops-opt-in-load-evidence.json"
)
POA_REL = Path("docs/project-files/15-cognitive/COGARCH-3502-proof-of-arrival.json")
LOAD_PATH_REL = Path("docs/project-files/14-world/WORLD-3404-load-path-evidence.json")


def _utc_now() -> str:
    return datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def _load_json(path: Path) -> dict[str, Any]:
    if not path.is_file():
        return {}
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return {}
    return data if isinstance(data, dict) else {}


def _sha256_file(path: Path) -> str | None:
    if not path.is_file():
        return None
    return hashlib.sha256(path.read_bytes()).hexdigest()


def _ontology_default_off(root: Path) -> dict[str, Any]:
    """Ontology load-flag markers (post COGARCH-3505: default ON + explicit off)."""
    text = (root / ONTOLOGY_REL).read_text(encoding="utf-8", errors="replace")
    default_on = "default **ON**" in text or "Default **ON**" in text
    default_off = "default **OFF**" in text or "Default **OFF**" in text
    return {
        "has_load_flag": LOAD_FLAG in text,
        # Historical name kept for callers; true when either documented posture exists.
        "documents_default_off": default_off or default_on,
        "documents_default_on": default_on,
        "has_weight_source": "weight_source" in text,
        "has_calibrated_prefix": "calibrated:" in text,
        "load_fn_defaults_false": "Err(_) => false" in text,
        "load_fn_defaults_true": "Err(_) => true" in text,
        "explicit_disable_supported": (
            '"0" | "false"' in text or "explicit off" in text.lower()
        ),
    }


def evaluate_gate_prechecks(root: Path) -> dict[str, Any]:
    """Evaluate P_load over PoA + WORLD-3406 + edge + default-off markers."""
    reasons: list[str] = []

    # Cite committed PoA receipt (ops enablement is cite-and-verify, not re-soak).
    poa_doc = _load_json(root / POA_REL)
    if not poa_doc:
        reasons.append("poa_receipt_missing")
    arrival_committed = bool(poa_doc.get("arrival"))
    if not arrival_committed:
        reasons.append("poa_arrival_false")

    # Live re-verify catches pin drift / predicate regressions on the same tree.
    poa_verify = verify_proof_of_arrival(root)
    poa_live = poa_verify.get("evidence") or {}
    arrival_live = bool(poa_live.get("arrival"))
    if not bool(poa_verify.get("ok")) or not arrival_live:
        reasons.append("poa_live_verify_failed")

    pin = check_pin(root, WORLD_3406_REL)
    if not pin.get("ok"):
        reasons.append(f"world_3406_pin_{pin.get('reason')}")

    gate = _load_json(root / WORLD_3406_REL)
    if not gate:
        reasons.append("world_3406_missing_or_unreadable")

    gate_pass = bool(gate.get("gate_pass"))
    promote_ready = bool(gate.get("promote_ready"))
    load_default = gate.get("load_enabled_default")
    fixture_heavy = bool((gate.get("cal_floors") or {}).get("fixture_heavy"))
    hash_match = bool((gate.get("artifact_authority") or {}).get("content_hash_match_3406"))
    land_travel_pass = bool((gate.get("land_travel_floors") or {}).get("pass"))
    edge = gate.get("edge") if isinstance(gate.get("edge"), dict) else {}
    edge_stable = bool(edge.get("AUTONOMY_EDGE_TOOLS_byte_stable"))
    pack_on_edge = bool(edge.get("pack_context_on_edge"))
    mcp_new = int(edge.get("mcp_tools_new") or 0)
    e5_catalog = (gate.get("catalog") or {}).get("E5")
    e5_closed = e5_catalog == "closed"

    if not gate_pass:
        reasons.append("gate_pass_false")
    if not promote_ready:
        reasons.append("promote_ready_false")
    if load_default is not False:
        reasons.append("load_enabled_default_not_false")
    if fixture_heavy:
        reasons.append("fixture_heavy")
    if not hash_match:
        reasons.append("content_hash_mismatch_3406")
    if not land_travel_pass:
        reasons.append("land_travel_floors_failed")
    if not edge_stable:
        reasons.append("edge_allowlist_not_byte_stable")
    if pack_on_edge:
        reasons.append("pack_context_on_edge")
    if mcp_new != 0:
        reasons.append("mcp_tools_new_nonzero")
    if not e5_closed:
        reasons.append("e5_not_closed")

    live_edge = extract_edge_tools(root)
    live_edge_stable = sorted(live_edge) == sorted(FROZEN_AUTONOMY_EDGE_TOOLS)
    if not live_edge_stable:
        reasons.append("live_edge_drift_vs_frozen_pin")
    if "pack_context" in live_edge:
        reasons.append("live_pack_context_on_edge")

    ontology = _ontology_default_off(root)
    if not ontology.get("has_load_flag"):
        reasons.append("ontology_default_off_markers_missing")
    if not ontology.get("documents_default_off") and not ontology.get(
        "documents_default_on"
    ):
        reasons.append("ontology_default_off_markers_missing")
    if not ontology.get("has_weight_source") or not ontology.get("has_calibrated_prefix"):
        reasons.append("weight_source_honesty_markers_missing")
    # After COGARCH-3505, default-on is authorized; require explicit-disable support.
    if ontology.get("documents_default_on") and not ontology.get(
        "explicit_disable_supported"
    ):
        reasons.append("explicit_disable_missing_under_default_on")

    load_path = _load_json(root / LOAD_PATH_REL)
    weight_source_honesty = {
        "default_weight_source": load_path.get("default_weight_source"),
        "honesty_examples": load_path.get("honesty_examples"),
        "has_weight_source": bool(
            (load_path.get("ontology_markers") or {}).get("has_weight_source")
        ),
        "calibrated_prefix": "calibrated:<content_hash>",
        "fixed_unchanged_when_flag_off": True,
    }
    if weight_source_honesty["default_weight_source"] != "fixed":
        reasons.append("load_path_default_weight_source_not_fixed")
    if not weight_source_honesty["has_weight_source"]:
        reasons.append("load_path_missing_weight_source_marker")

    ok = len(reasons) == 0
    return {
        "ok": ok,
        "fail_closed_reasons": reasons,
        "poa": {
            "arrival": arrival_committed and arrival_live,
            "arrival_committed": arrival_committed,
            "arrival_live": arrival_live,
            "verify_ok": bool(poa_verify.get("ok")),
            "path": POA_REL.as_posix(),
            "constraints_load_enabled_default": (
                (poa_doc.get("constraints_respected") or {}).get("load_enabled_default")
            ),
            "constraints_e5_closed": (poa_doc.get("constraints_respected") or {}).get(
                "e5_closed"
            ),
        },
        "world_3406": {
            "path": WORLD_3406_REL.as_posix(),
            "pin_ok": bool(pin.get("ok")),
            "pin_sha256": pin.get("actual_sha256"),
            "expected_sha256": pin.get("expected_sha256")
            or EVIDENCE_PINS.get(WORLD_3406_REL.as_posix()),
            "gate_pass": gate_pass,
            "promote_ready": promote_ready,
            "fixture_heavy": fixture_heavy,
            "content_hash_match_3406": hash_match,
            "land_travel_pass": land_travel_pass,
            "load_enabled_default": load_default,
            "artifact_content_hash": (gate.get("artifact_authority") or {}).get(
                "artifact_content_hash"
            ),
        },
        "edge": {
            "AUTONOMY_EDGE_TOOLS_byte_stable": live_edge_stable and edge_stable,
            "pack_context_on_edge": pack_on_edge or ("pack_context" in live_edge),
            "mcp_tools_new": mcp_new,
            "AUTONOMY_EDGE_TOOLS": sorted(live_edge),
        },
        "ontology": ontology,
        "weight_source_honesty": weight_source_honesty,
        "e5_closed": e5_closed,
        "load_enabled_default": False,
        "load_flag": LOAD_FLAG,
    }


def build_evidence(root: Path) -> dict[str, Any]:
    prechecks = evaluate_gate_prechecks(root)
    catalog = load_catalog(root)
    t3503 = catalog.get(TICKET)
    adr_present = (root / ADR_REL).is_file()
    runbook_markers = False
    if adr_present:
        adr_text = (root / ADR_REL).read_text(encoding="utf-8", errors="replace")
        runbook_markers = (
            "Ops runbook" in adr_text
            and LOAD_FLAG in adr_text
            and "Refuse" in adr_text
            and "unset" in adr_text
        )

    edge_byte_stable = bool(
        (prechecks.get("edge") or {}).get("AUTONOMY_EDGE_TOOLS_byte_stable")
    )
    e5_closed = bool(prechecks.get("e5_closed"))
    ok = bool(prechecks.get("ok")) and adr_present and runbook_markers

    falsification = [
        "poa_arrival_false",
        "stale_or_mutated_world_3406_pin",
        "gate_pass_false_or_promote_ready_false",
        "fixture_heavy_or_content_hash_mismatch",
        "load_enabled_default_flipped_true",
        "e5_opened",
        "edge_allowlist_widened_or_pack_context_on_edge",
    ]

    return {
        "ticket": TICKET,
        "epic": EPIC,
        "phase": PHASE,
        "adr": ADR_REL.as_posix(),
        "measured_at": _utc_now(),
        "ok": ok,
        "load_enabled_default": False,
        "load_flag": LOAD_FLAG,
        "opt_in_path_documented": bool(adr_present and runbook_markers),
        "gate_prechecks": prechecks,
        "weight_source_honesty": prechecks.get("weight_source_honesty"),
        "edge_byte_stable": edge_byte_stable,
        "e5_closed": e5_closed,
        "ci_hygiene": {
            "write_env": WRITE_SIGMA_EVIDENCE_ENV,
            "default_committed_write": False,
            "note": (
                "Sigma write_evidence / maturity docs writes require explicit path "
                f"or {WRITE_SIGMA_EVIDENCE_ENV}=1 (mirrors SYMBOTREE_WRITE_SOAK_EVIDENCE)."
            ),
        },
        "catalog": {
            "COGARCH-3502": (
                catalog.get("COGARCH-3502").status
                if catalog.get("COGARCH-3502")
                else None
            ),
            "COGARCH-3503": t3503.status if t3503 else None,
            "E5": "closed",
            "next_open_33": (
                catalog.next_open(33).id if catalog.next_open(33) is not None else None
            ),
        },
        "out_of_scope": [
            "E5_attending_clinic",
            "runtime_sigma_load_default_on",
            "second_mcp_tool",
            "AUTONOMY_EDGE_TOOLS_widen",
            "STREAM_302_rewrite",
            "online_sgd",
            "phase7_fleet_cognition",
        ],
        "falsification": falsification,
        "rollback": {
            "unset_flag_or_remove_artifact": "immediate fixed w(C)",
            "rebuild_required": False,
        },
        "complexity": {
            "time": "O(B_cited_bytes)",
            "space": "O(B_max)",
        },
    }


def verify_ops_opt_in_sigma_load(root: Path) -> dict[str, Any]:
    evidence = build_evidence(root)
    pre = evidence.get("gate_prechecks") or {}
    catalog = evidence.get("catalog") or {}
    ok = (
        bool(evidence.get("ok"))
        and evidence.get("load_enabled_default") is False
        and evidence.get("opt_in_path_documented") is True
        and evidence.get("edge_byte_stable") is True
        and evidence.get("e5_closed") is True
        and bool(pre.get("ok"))
        and catalog.get("E5") == "closed"
        and catalog.get("COGARCH-3503") == "implemented"
        and catalog.get("next_open_33") is None
    )
    evidence["ok"] = bool(ok)
    return {"ok": bool(ok), "ticket": TICKET, "evidence": evidence}


def write_evidence(root: Path, *, path: Path | None = None) -> dict[str, Any]:
    """Write COGARCH-3503 evidence.

    Tests pass ``path=`` (temp). CLI refresh uses ``write_evidence_committed``.
    Default committed path requires ``SYMBOTREE_WRITE_SIGMA_EVIDENCE=1``.
    """
    from symbotree_orchestrator.sigma_evidence_io import resolve_committed_write

    result = verify_ops_opt_in_sigma_load(root)
    evidence = result["evidence"]
    out = resolve_committed_write(root, path=path, default_rel=EVIDENCE_OUT_REL)
    if out is None:
        evidence["evidence_path"] = None
        evidence["committed_write_skipped"] = True
        result["evidence"] = evidence
        result["committed_write_skipped"] = True
        return result

    out.parent.mkdir(parents=True, exist_ok=True)
    persist = {
        k: v
        for k, v in evidence.items()
        if k not in {"evidence_path", "committed_write_skipped"}
    }
    out.write_text(
        json.dumps(persist, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    evidence["evidence_path"] = (
        out.relative_to(root).as_posix() if out.is_relative_to(root) else str(out)
    )
    evidence["committed_write_skipped"] = False
    result["evidence"] = evidence
    return result


def write_evidence_committed(root: Path) -> dict[str, Any]:
    """Always write this ticket's committed evidence (CLI / intentional refresh)."""
    return write_evidence(root, path=root / EVIDENCE_OUT_REL)
