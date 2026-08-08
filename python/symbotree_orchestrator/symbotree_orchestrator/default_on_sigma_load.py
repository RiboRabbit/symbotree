"""COGARCH-3505 — product-authorized default-on σ load evidence."""

from __future__ import annotations

import json
import re
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.sigma_evidence_io import (
    WRITE_SIGMA_EVIDENCE_ENV,
    resolve_committed_write,
)
from symbotree_orchestrator.sigma_outcome_ingest import (
    FROZEN_AUTONOMY_EDGE_TOOLS,
    ONTOLOGY_REL,
    extract_edge_tools,
)
from symbotree_orchestrator.sigma_weight_load import LOAD_FLAG

TICKET = "COGARCH-3505"
EPIC = "COGARCH-3500"
PHASE = 35
ADR_REL = Path("docs/project-files/15-cognitive/COGARCH-3505-product-unlock-adr.md")
EVIDENCE_OUT_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3505-default-on-load-evidence.json"
)
ARTIFACT_REL = Path(".symbotree/sigma-weights-v1.json")
MATURITY_REL = Path(".symbotree/sigma-weights-maturity-v1.json")


def _utc_now() -> str:
    return datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def inspect_default_on_markers(root: Path) -> dict[str, Any]:
    text = (root / ONTOLOGY_REL).read_text(encoding="utf-8", errors="replace")
    has_default_on = "default **ON**" in text or "Default **ON**" in text
    has_explicit_off = (
        '"0" | "false" | "no" | "off"' in text
        or '"0" | "false"' in text
        or "explicit off" in text.lower()
        or "Explicit off" in text
    )
    # Unset branch returns true (product default on).
    unset_defaults_true = "Err(_) => true" in text
    has_load_flag = LOAD_FLAG in text
    has_calibrated = "calibrated:" in text
    has_explicit_disable_test = (
        "explicit_disable_keeps_fixed_even_if_artifact_present" in text
    )
    has_default_on_test = "default_on_loads_calibrated_when_artifact_present" in text
    # D7 eval pin still documented.
    d7_eval_pin = "LOAD=0" in text or "ADR D7" in text or "explicit disable" in text.lower()

    art = root / ARTIFACT_REL
    maturity = root / MATURITY_REL
    art_hash = None
    mat_hash = None
    if art.is_file():
        try:
            art_hash = json.loads(art.read_text(encoding="utf-8")).get("content_hash")
        except (OSError, json.JSONDecodeError):
            art_hash = None
    if maturity.is_file():
        try:
            mat_hash = json.loads(maturity.read_text(encoding="utf-8")).get(
                "content_hash"
            )
        except (OSError, json.JSONDecodeError):
            mat_hash = None

    return {
        "has_load_flag": has_load_flag,
        "documents_default_on": has_default_on,
        "explicit_disable_supported": has_explicit_off,
        "unset_defaults_true": unset_defaults_true,
        "has_calibrated_prefix": has_calibrated,
        "has_explicit_disable_test": has_explicit_disable_test,
        "has_default_on_test": has_default_on_test,
        "d7_eval_pin_documented": d7_eval_pin,
        "v1_artifact_present": art.is_file(),
        "maturity_artifact_present": maturity.is_file(),
        "artifact_content_hash": art_hash,
        "maturity_content_hash": mat_hash,
        # Prefer maturity as authorized default-on source when v1 absent
        # (keeps WORLD-3404 optional v1 pin byte-stable).
        "authorized_artifact_ready": bool(mat_hash) and (
            art_hash is None or art_hash == mat_hash
        ),
        "fn_body_mentions_true_default": bool(
            re.search(r"Err\(_\)\s*=>\s*true", text)
        ),
        "maturity_fallback_in_resolver": "sigma-weights-maturity-v1.json" in text
        or "SIGMA_WEIGHTS_MATURITY_REL" in text,
    }


def build_evidence(root: Path) -> dict[str, Any]:
    markers = inspect_default_on_markers(root)
    edge_tools = extract_edge_tools(root)
    edge_stable = sorted(edge_tools) == sorted(FROZEN_AUTONOMY_EDGE_TOOLS)
    catalog = load_catalog(root)
    t3505 = catalog.get(TICKET)
    adr_ok = (root / ADR_REL).is_file()

    reasons: list[str] = []
    if not markers.get("documents_default_on"):
        reasons.append("ontology_missing_default_on_docs")
    if not markers.get("unset_defaults_true") and not markers.get(
        "fn_body_mentions_true_default"
    ):
        reasons.append("unset_does_not_default_true")
    if not markers.get("explicit_disable_supported"):
        reasons.append("explicit_disable_missing")
    if not markers.get("has_explicit_disable_test"):
        reasons.append("missing_explicit_disable_test")
    if not markers.get("has_default_on_test"):
        reasons.append("missing_default_on_test")
    if not markers.get("maturity_artifact_present"):
        reasons.append("sigma_weights_maturity_missing")
    if not markers.get("authorized_artifact_ready"):
        reasons.append("authorized_artifact_not_ready")
    if not markers.get("maturity_fallback_in_resolver"):
        reasons.append("maturity_fallback_missing")
    if not edge_stable:
        reasons.append("edge_drift")
    if "pack_context" in edge_tools:
        reasons.append("pack_context_on_edge")
    if not adr_ok:
        reasons.append("adr_missing")

    ok = len(reasons) == 0
    return {
        "ticket": TICKET,
        "epic": EPIC,
        "phase": PHASE,
        "adr": ADR_REL.as_posix(),
        "measured_at": _utc_now(),
        "ok": ok,
        "product_ask_recorded": True,
        "load_enabled_default": True,
        "load_flag": LOAD_FLAG,
        "explicit_disable_values": ["0", "false", "no", "off"],
        "eval_d7_fixed_policy_pin": "SYMBOTREE_SIGMA_WEIGHTS_LOAD=0",
        "ontology_markers": markers,
        "fail_closed_reasons": reasons,
        "edge_byte_stable": edge_stable,
        "pack_context_on_edge": "pack_context" in edge_tools,
        "mcp_tools_new": 0,
        "catalog": {
            "COGARCH-3504": (
                catalog.get("COGARCH-3504").status
                if catalog.get("COGARCH-3504")
                else None
            ),
            "COGARCH-3505": t3505.status if t3505 else None,
            "next_open_35": (
                catalog.next_open(35).id if catalog.next_open(35) is not None else None
            ),
        },
        "ci_hygiene": {
            "write_env": WRITE_SIGMA_EVIDENCE_ENV,
            "default_committed_write": False,
            "note": "CI Cal/D7 paths must pin LOAD=0; runtime default is ON.",
        },
        "out_of_scope": [
            "online_sgd",
            "STREAM_302_rewrite",
            "claiming_cal_lift_under_sigma_biased_eval_without_d7_pin",
        ],
        "falsification": [
            "unset_still_defaults_off",
            "explicit_disable_broken",
            "missing_v1_artifact",
            "edge_allowlist_widened",
            "d7_eval_pin_undocumented",
        ],
        "complexity": {"time": "O(1) env parse + O(d|C|) artifact load", "space": "O(d|C|)"},
        "note": (
            "Frozen offline-calibrated prior load by default. Not online learning. "
            "WORLD-3406 Cal receipts remain fixed-policy historical measurements."
        ),
    }


def verify_default_on_load(root: Path) -> dict[str, Any]:
    evidence = build_evidence(root)
    catalog = evidence.get("catalog") or {}
    ok = (
        bool(evidence.get("ok"))
        and evidence.get("load_enabled_default") is True
        and evidence.get("product_ask_recorded") is True
        and evidence.get("edge_byte_stable") is True
        and catalog.get("COGARCH-3505") == "implemented"
        and catalog.get("next_open_35") is None
    )
    evidence["ok"] = bool(ok)
    return {"ok": bool(ok), "ticket": TICKET, "evidence": evidence}


def write_evidence(root: Path, *, path: Path | None = None) -> dict[str, Any]:
    result = verify_default_on_load(root)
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
    return write_evidence(root, path=root / EVIDENCE_OUT_REL)
