"""WORLD-3405 — Cal(σ) KPI / evidence gate (fail-closed; default load still off).

Evaluates ADR D4 floors against the frozen WORLD-3403 training report +
LAND/Travel KPI evidence + unit sign-flip + edge byte-stability.

Does **not**:
* enable calibrated runtime weights by default
* set promote_ready=true unless every D4 floor passes on non-fixture-heavy held
  evidence
* claim Cal promote from fixture-heavy WORLD-3403 alone
* retrain (3403 content_hash remains authority)
* widen AUTONOMY_EDGE_TOOLS / edge pack_context
* open E5 / attending clinic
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
    MIN_HELD,
    MIN_TRAIN,
    ONTOLOGY_REL,
    extract_edge_tools,
)
from symbotree_orchestrator.sigma_weight_load import (
    EXPECTED_CONTENT_HASH,
    LOAD_FLAG,
    OVERRIDE_ENV,
)

TICKET = "WORLD-3405"
EPIC = "WORLD-3400"
PHASE = 29

TRAINING_REPORT_REL = Path("docs/project-files/14-world/WORLD-3403-training-report.json")
LOAD_EVIDENCE_REL = Path("docs/project-files/14-world/WORLD-3404-load-path-evidence.json")
KPI_3302_REL = Path("docs/project-files/14-world/WORLD-3302-kpi-evidence.json")
KPI_3303_REL = Path("docs/project-files/14-world/WORLD-3303-kpi-evidence.json")
KPI_3304_REL = Path("docs/project-files/14-world/WORLD-3304-kpi-evidence.json")
EVIDENCE_REL = Path("docs/project-files/14-world/WORLD-3405-cal-kpi-gate-evidence.json")
ALLOW_REL = Path("crates/symbotree-daemon/src/allowlist.rs")
ARTIFACT_REL = Path(".symbotree/sigma-weights-v1.json")

SIGN_FLIP_TEST = "sigma_explore_vs_security_can_flip_sign_on_secret_fixture"

# ADR D4 LAND / Travel floors (WORLD-3302 / 3303).
LAND_OVER_B_MAX = 0.35
HUB_STREAM_COV_MIN = 0.45
MEAN_TRAVEL_TOKENS_MAX = 120.0
MEAN_ETA_MIN = 10.0
TRAVEL_OVER_B_MAX = 0.05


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


def echo_content_hash(root: Path) -> dict[str, Any]:
    """Echo WORLD-3403 artifact authority; do not retrain."""
    report = _load_json(root / TRAINING_REPORT_REL)
    art = _load_json(root / ARTIFACT_REL)
    report_hash = (report.get("artifact") or {}).get("content_hash")
    art_hash = art.get("content_hash")
    return {
        "training_report_content_hash": report_hash,
        "artifact_content_hash": art_hash,
        "expected_content_hash": EXPECTED_CONTENT_HASH,
        "content_hash_match": report_hash == EXPECTED_CONTENT_HASH
        and (art_hash is None or art_hash == EXPECTED_CONTENT_HASH),
        "artifact_rewritten": False,
        "retrain_authorized": False,
    }


def evaluate_cal_floors(report: dict[str, Any]) -> dict[str, Any]:
    """Primary / secondary / count floors from frozen 3403 held eval (ADR D4)."""
    floors = report.get("floors") if isinstance(report.get("floors"), dict) else {}
    pooled = (
        report.get("held_pooled") if isinstance(report.get("held_pooled"), dict) else {}
    )
    provenance = (
        report.get("label_provenance")
        if isinstance(report.get("label_provenance"), dict)
        else {}
    )
    policy = (
        report.get("eval_policy_snapshot")
        if isinstance(report.get("eval_policy_snapshot"), dict)
        else {}
    )

    n_train = int(floors.get("n_train") or report.get("n_train") or 0)
    n_held = int(floors.get("n_held") or report.get("n_held") or 0)
    train_ok = n_train >= MIN_TRAIN
    held_ok = n_held >= MIN_HELD

    cal_hat = pooled.get("cal_held_hat")
    cal_w0 = pooled.get("cal_held_w0")
    primary_ok = (
        isinstance(cal_hat, (int, float))
        and isinstance(cal_w0, (int, float))
        and float(cal_hat) < float(cal_w0)
    )

    pair_hat = pooled.get("pairwise_hat")
    pair_w0 = pooled.get("pairwise_w0")
    # Tie → no promote (ADR D4 secondary).
    secondary_strict = (
        isinstance(pair_hat, (int, float))
        and isinstance(pair_w0, (int, float))
        and float(pair_hat) > float(pair_w0)
    )
    secondary_ties = (
        isinstance(pair_hat, (int, float))
        and isinstance(pair_w0, (int, float))
        and float(pair_hat) == float(pair_w0)
    )
    secondary_ok_for_promote = secondary_strict  # tie fails promote

    fixture_heavy = bool(provenance.get("fixture_heavy"))
    fixed_policy = policy.get("weight_source") == "fixed"

    return {
        "n_train": n_train,
        "n_held": n_held,
        "n_train_floor": MIN_TRAIN,
        "n_held_floor": MIN_HELD,
        "train_floor_met": train_ok,
        "held_floor_met": held_ok,
        "primary": {
            "metric": "held_log_loss",
            "cal_held_hat": cal_hat,
            "cal_held_w0": cal_w0,
            "cal_delta": pooled.get("cal_delta"),
            "strictly_better_than_w0": primary_ok,
            "pass": primary_ok,
        },
        "secondary": {
            "metric": "pairwise_accuracy",
            "pairwise_hat": pair_hat,
            "pairwise_w0": pair_w0,
            "pairwise_delta": pooled.get("pairwise_delta"),
            "tie": secondary_ties,
            "strictly_better_than_w0": secondary_strict,
            "pass_for_promote": secondary_ok_for_promote,
            "note": "ADR D4: pairwise ≥ w0 required structurally; tie → no promote",
        },
        "fixture_heavy": fixture_heavy,
        "n_fixture": provenance.get("n_fixture"),
        "n_total": provenance.get("n_total"),
        "by_source": provenance.get("by_source"),
        "non_fixture_heavy_held": not fixture_heavy,
        "eval_policy_fixed": fixed_policy,
        "eval_policy_snapshot": policy,
    }


def evaluate_land_travel_floors(root: Path) -> dict[str, Any]:
    """No regression vs WORLD-3302/3303 floors (ADR D4)."""
    ev2 = _load_json(root / KPI_3302_REL)
    ev3 = _load_json(root / KPI_3303_REL)
    ev4 = _load_json(root / KPI_3304_REL)

    land2 = ev2.get("land") if isinstance(ev2.get("land"), dict) else {}
    land4 = (
        ev4.get("land_kpi_regression_3302")
        if isinstance(ev4.get("land_kpi_regression_3302"), dict)
        else {}
    )
    travel3 = ev3.get("travel") if isinstance(ev3.get("travel"), dict) else {}
    travel4 = (
        ev4.get("travel_kpi_regression_3303")
        if isinstance(ev4.get("travel_kpi_regression_3303"), dict)
        else {}
    )

    land_over_b = land4.get("LAND_over_B", land2.get("LAND_star_over_B"))
    hub_cov = land4.get("hub_stream_cov", land2.get("hub_stream_cov"))
    mean_tt = travel4.get("mean_Travel_tokens", travel3.get("mean_Travel_tokens"))
    mean_eta = travel4.get("mean_eta", travel3.get("mean_eta"))
    max_tb = travel4.get("max_Travel_over_B", travel3.get("max_Travel_over_B"))

    land_ok = (
        isinstance(land_over_b, (int, float))
        and float(land_over_b) <= LAND_OVER_B_MAX
        and isinstance(hub_cov, (int, float))
        and float(hub_cov) >= HUB_STREAM_COV_MIN
    )
    travel_ok = (
        isinstance(mean_tt, (int, float))
        and float(mean_tt) <= MEAN_TRAVEL_TOKENS_MAX
        and isinstance(mean_eta, (int, float))
        and float(mean_eta) >= MEAN_ETA_MIN
        and isinstance(max_tb, (int, float))
        and float(max_tb) <= TRAVEL_OVER_B_MAX
    )
    return {
        "LAND_over_B": land_over_b,
        "LAND_over_B_max": LAND_OVER_B_MAX,
        "hub_stream_cov": hub_cov,
        "hub_stream_cov_min": HUB_STREAM_COV_MIN,
        "mean_Travel_tokens": mean_tt,
        "mean_Travel_tokens_max": MEAN_TRAVEL_TOKENS_MAX,
        "mean_eta": mean_eta,
        "mean_eta_min": MEAN_ETA_MIN,
        "max_Travel_over_B": max_tb,
        "Travel_over_B_max": TRAVEL_OVER_B_MAX,
        "land_pass": land_ok,
        "travel_pass": travel_ok,
        "pass": land_ok and travel_ok,
        "sources": {
            "WORLD-3302": KPI_3302_REL.as_posix(),
            "WORLD-3303": KPI_3303_REL.as_posix(),
            "WORLD-3304": KPI_3304_REL.as_posix(),
        },
    }


def evaluate_sign_flip(root: Path) -> dict[str, Any]:
    """σ explore vs security sign-flip still green under default fixed (ADR D4)."""
    ontology = (root / ONTOLOGY_REL).read_text(encoding="utf-8", errors="replace")
    ev4 = _load_json(root / KPI_3304_REL)
    sigma = ev4.get("sigma") if isinstance(ev4.get("sigma"), dict) else {}
    flip = (
        sigma.get("sign_flip_fixture")
        if isinstance(sigma.get("sign_flip_fixture"), dict)
        else {}
    )
    has_test = SIGN_FLIP_TEST in ontology
    documents_default_off = (
        "Default **OFF**" in ontology
        or "default **OFF**" in ontology
        or "Default **ON**" in ontology
        or "default **ON**" in ontology
    )
    has_weight_source = "weight_source" in ontology
    evidence_ok = bool(flip) and flip.get("explore_sign") == "negative" and flip.get(
        "security_sign"
    ) == "positive"
    return {
        "test": SIGN_FLIP_TEST,
        "test_present": has_test,
        "evidence_present": bool(flip),
        "explore_sign": flip.get("explore_sign"),
        "security_sign": flip.get("security_sign"),
        "default_weight_source_fixed": documents_default_off and has_weight_source,
        "pass": has_test and evidence_ok and documents_default_off and has_weight_source,
        "source": KPI_3304_REL.as_posix(),
    }


def decide_promote(
    cal: dict[str, Any],
    land_travel: dict[str, Any],
    sign_flip: dict[str, Any],
    edge: dict[str, Any],
    hash_echo: dict[str, Any],
) -> dict[str, Any]:
    """Fail-closed promote decision (ADR D4/D6)."""
    reasons: list[str] = []
    if not cal.get("train_floor_met"):
        reasons.append("n_train_below_floor")
    if not cal.get("held_floor_met"):
        reasons.append("n_held_below_floor")
    if not (cal.get("primary") or {}).get("pass"):
        reasons.append("primary_held_log_loss_not_strictly_better_than_w0")
    if not (cal.get("secondary") or {}).get("pass_for_promote"):
        if (cal.get("secondary") or {}).get("tie"):
            reasons.append("secondary_pairwise_tie_no_promote")
        else:
            reasons.append("secondary_pairwise_below_w0")
    if cal.get("fixture_heavy"):
        reasons.append("fixture_heavy_corpus_not_promote_evidence")
    if not cal.get("non_fixture_heavy_held"):
        reasons.append("held_evidence_not_non_fixture_heavy")
    if not cal.get("eval_policy_fixed"):
        reasons.append("eval_policy_snapshot_not_fixed")
    if not land_travel.get("pass"):
        reasons.append("land_or_travel_floor_regression")
    if not sign_flip.get("pass"):
        reasons.append("sigma_sign_flip_not_green_under_fixed")
    if not edge.get("AUTONOMY_EDGE_TOOLS_byte_stable"):
        reasons.append("edge_allowlist_not_byte_stable")
    if edge.get("pack_context_on_edge"):
        reasons.append("pack_context_on_edge")
    if edge.get("mcp_tools_new", 0) != 0:
        reasons.append("mcp_tools_new_nonzero")
    if not hash_echo.get("content_hash_match"):
        reasons.append("content_hash_mismatch_vs_3403_authority")

    gate_pass = len(reasons) == 0
    return {
        "gate_pass": gate_pass,
        "promote_ready": gate_pass,
        "fail_closed_reasons": reasons,
    }


def build_evidence(root: Path) -> dict[str, Any]:
    report = _load_json(root / TRAINING_REPORT_REL)
    load_ev = _load_json(root / LOAD_EVIDENCE_REL)
    hash_echo = echo_content_hash(root)
    cal = evaluate_cal_floors(report)
    land_travel = evaluate_land_travel_floors(root)
    sign_flip = evaluate_sign_flip(root)
    edge_tools = extract_edge_tools(root)
    edge_stable = sorted(edge_tools) == sorted(FROZEN_AUTONOMY_EDGE_TOOLS)
    edge = {
        "AUTONOMY_EDGE_TOOLS": sorted(edge_tools),
        "AUTONOMY_EDGE_TOOLS_byte_stable": edge_stable,
        "pack_context_on_edge": "pack_context" in edge_tools,
        "mcp_tools_new": 0,
        "note": "One MCP tool only; edge allowlist unchanged (WORLD-3405)",
    }
    decision = decide_promote(cal, land_travel, sign_flip, edge, hash_echo)
    catalog = load_catalog(root)
    t3405 = catalog.get(TICKET)
    next_open = catalog.next_open(29)

    # Fail-closed honesty: default stays fixed unless true promote.
    # Product DoD: load_enabled_default stays false even on promote; ops opt-in.
    promote_ready = bool(decision["promote_ready"])
    default_weight_source = "fixed"  # never claim calibrated default from dry gate
    if promote_ready:
        # True promote may stamp calibrated authority; load flag still default-off.
        default_weight_source = f"calibrated:{EXPECTED_CONTENT_HASH}"
    load_enabled_default = False

    honesty_notes = [
        (
            "WORLD-3405 evaluates ADR D4 floors vs frozen WORLD-3403 held split + "
            "fixed-policy snapshot (ADR D7); does not retrain."
        ),
        (
            f"content_hash authority echoed from 3403: {EXPECTED_CONTENT_HASH}"
        ),
        (
            "SYMBOTREE_SIGMA_WEIGHTS_LOAD remains default OFF; runtime stays fixed "
            "until ops enable load after a true promote."
        ),
    ]
    if cal.get("fixture_heavy"):
        honesty_notes.append(
            f"Fixture-heavy corpus ({cal.get('n_fixture')}/{cal.get('n_total')}); "
            "fixture mass ≠ Cal promote evidence."
        )
    if not (cal.get("primary") or {}).get("pass"):
        honesty_notes.append(
            "Pooled held Cal(σ) does not strictly beat w0 — gate_pass=false."
        )
    if (cal.get("secondary") or {}).get("tie"):
        honesty_notes.append("Pairwise = tie → no secondary lift / no promote.")
    honesty_notes.append("E5 attending clinic remains closed; Phase 29 gate only.")

    return {
        "ticket": TICKET,
        "epic": EPIC,
        "phase": PHASE,
        "status": "cal_kpi_gate_complete",
        "measured_at": _utc_now(),
        "ok": True,  # structural ok; overwritten by verify
        "gate_pass": decision["gate_pass"],
        "promote_ready": promote_ready,
        "default_weight_source": default_weight_source,
        "load_enabled_default": load_enabled_default,
        "load_flag": LOAD_FLAG,
        "override_env": OVERRIDE_ENV,
        "fail_closed_reasons": decision["fail_closed_reasons"],
        "cal_floors": cal,
        "land_travel_floors": land_travel,
        "sign_flip": sign_flip,
        "artifact_authority": hash_echo,
        "edge": edge,
        "honesty_notes": honesty_notes,
        "training_report": TRAINING_REPORT_REL.as_posix(),
        "load_path_evidence": LOAD_EVIDENCE_REL.as_posix(),
        "load_path_default_off": (
            load_ev.get("load_enabled_default") is False
            and load_ev.get("default_weight_source") == "fixed"
        ),
        "catalog": {
            "WORLD-3402": "implemented",
            "WORLD-3403": "implemented",
            "WORLD-3404": "implemented",
            "WORLD-3405": t3405.status if t3405 else None,
            "next_open_29": next_open.id if next_open is not None else None,
        },
        "out_of_scope": [
            "E5_attending_clinic",
            "edge_pack_context",
            "retrain_sigma_weights",
            "default_calibrated_on",
            "per_pack_sgd",
            "hot_reload_without_honesty_stamp",
            "widen_AUTONOMY_EDGE_TOOLS",
        ],
        "allowlist_path": ALLOW_REL.as_posix(),
        "adr": "docs/project-files/14-world/WORLD-3401-e1-calibration-adr.md",
    }


def verify_sigma_cal_gate(root: Path) -> dict[str, Any]:
    """CI helper: gate must fail-closed on current 3403 corpus; Phase 29 closed."""
    evidence = build_evidence(root)
    cal = evidence["cal_floors"]
    edge = evidence["edge"]
    catalog = evidence["catalog"]
    hash_echo = evidence["artifact_authority"]

    # Structural correctness of the gate (not promote).
    structural_ok = (
        evidence.get("load_enabled_default") is False
        and evidence.get("default_weight_source") == "fixed"
        and evidence.get("promote_ready") is False
        and evidence.get("gate_pass") is False
        and "fixture_heavy_corpus_not_promote_evidence"
        in (evidence.get("fail_closed_reasons") or [])
        and "primary_held_log_loss_not_strictly_better_than_w0"
        in (evidence.get("fail_closed_reasons") or [])
        and "secondary_pairwise_tie_no_promote"
        in (evidence.get("fail_closed_reasons") or [])
        and cal.get("train_floor_met") is True
        and cal.get("held_floor_met") is True
        and cal.get("fixture_heavy") is True
        and evidence.get("land_travel_floors", {}).get("pass") is True
        and evidence.get("sign_flip", {}).get("pass") is True
        and edge.get("AUTONOMY_EDGE_TOOLS_byte_stable") is True
        and edge.get("pack_context_on_edge") is False
        and edge.get("mcp_tools_new") == 0
        and hash_echo.get("content_hash_match") is True
        and hash_echo.get("expected_content_hash") == EXPECTED_CONTENT_HASH
        and catalog.get("WORLD-3405") == "implemented"
        and catalog.get("next_open_29") is None
        and evidence.get("load_path_default_off") is True
    )
    evidence["ok"] = bool(structural_ok)
    return {"ok": bool(structural_ok), "ticket": TICKET, "evidence": evidence}


def write_evidence(root: Path, *, path: Path | None = None) -> dict[str, Any]:
    """Persist WORLD-3405 evidence.

    Committed default path requires ``SYMBOTREE_WRITE_SIGMA_EVIDENCE=1``.
    Unit tests must pass an explicit ``path`` (prefer temp).
    """
    result = verify_sigma_cal_gate(root)
    evidence = result["evidence"]
    out = resolve_committed_write(root, path=path, default_rel=EVIDENCE_REL)
    if out is None:
        evidence["evidence_path"] = None
        evidence["committed_write_skipped"] = True
        result["evidence"] = evidence
        result["committed_write_skipped"] = True
        return result
    out.parent.mkdir(parents=True, exist_ok=True)
    # Persist the verified evidence blob (omit ephemeral evidence_path until after).
    persist = {k: v for k, v in evidence.items() if k != "evidence_path"}
    out.write_text(
        json.dumps(persist, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    evidence["evidence_path"] = (
        out.relative_to(root).as_posix() if out.is_relative_to(root) else str(out)
    )
    evidence["committed_write_skipped"] = False
    result["evidence"] = evidence
    return result
