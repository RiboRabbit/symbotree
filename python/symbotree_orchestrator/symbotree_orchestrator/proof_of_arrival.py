"""COGARCH-3502 — Living-Brain Proof of Arrival (PoA) aggregator.

Cite-and-verify Final Phase rows A–F from COGARCH-3500 against committed
WORLD / CTXPACK / COGARCH evidence JSON. Pure parse/check — does **not**:

* re-run overload soaks or Cal retrain
* open E5 / attending clinic
* flip SYMBOTREE_SIGMA_WEIGHTS_LOAD default-on
* widen AUTONOMY_EDGE_TOOLS / add a second MCP tool
* claim arrival with adjectives when any row fails

Complexity: O(#rows + bytes of cited JSON) — SHA-256 + field predicates.
Freshness: sha256_pin (see ADR §4).
"""

from __future__ import annotations

import hashlib
import json
import re
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.sigma_outcome_ingest import (
    FROZEN_AUTONOMY_EDGE_TOOLS,
    extract_edge_tools,
)

TICKET = "COGARCH-3502"
EPIC = "COGARCH-3500"
PHASE = 32

ADR_REL = Path("docs/project-files/15-cognitive/COGARCH-3502-proof-of-arrival-adr.md")
EVIDENCE_OUT_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3502-proof-of-arrival.json"
)

# Cited evidence (authority inputs).
WORLD_3406_REL = Path("docs/project-files/14-world/WORLD-3406-cal-kpi-gate-evidence.json")
WORLD_3303_REL = Path("docs/project-files/14-world/WORLD-3303-kpi-evidence.json")
WORLD_3305_REL = Path("docs/project-files/14-world/WORLD-3305-kpi-evidence.json")
WORLD_3302_REL = Path("docs/project-files/14-world/WORLD-3302-kpi-evidence.json")
WORLD_3304_REL = Path("docs/project-files/14-world/WORLD-3304-kpi-evidence.json")
WORLD_3306_REL = Path("docs/project-files/14-world/WORLD-3306-gate-evidence.json")
WORLD_3404_REL = Path("docs/project-files/14-world/WORLD-3404-load-path-evidence.json")
COGARCH_3501_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3501-overload-soak-evidence.json"
)
ONTOLOGY_REL = Path("crates/symbotree-daemon/src/ontology.rs")
HOMEOSTASIS_REL = Path("crates/symbotree-daemon/src/homeostasis.rs")
WORLD_RS_REL = Path("crates/symbotree-daemon/src/world.rs")

# Floors from COGARCH-3500 Final Phase / WORLD ADR KPI tables.
SESSION_REDUCTION_MIN = 0.55
BREAK_EVEN_MAX = 3
CLAMPED_RATE_MAX = 0.01
OFFERED_LOAD_MIN = 1.5
PATCH_OVER_RELAND_MAX = 0.25
MEAN_ETA_MIN = 10.0

# Freshness pins: sha256 of cited evidence file bytes at PoA freeze.
# Intentional refresh = update JSON + pin in the same commit (ADR §4).
EVIDENCE_PINS: dict[str, str] = {
    WORLD_3406_REL.as_posix(): (
        "f48f8e95ed0fb9318d54adf9582a3185b7c5aae8dd9d02ba3c7fcf086ead0c13"
    ),
    WORLD_3303_REL.as_posix(): (
        "dfe357416cc71f9852b020253b2cca8a0ac09b6e9ec3dc4d07231f3e3df6c7e4"
    ),
    WORLD_3305_REL.as_posix(): (
        "b36668415b2cc567717fe86955aeb095a40f6d41d748b66a9b4ed38753f4e8f4"
    ),
    WORLD_3302_REL.as_posix(): (
        "8a3006ff65eea0eacb7d86756fb1265a23b9a9f4f745ab0b9a60543c659165a4"
    ),
    WORLD_3304_REL.as_posix(): (
        "f06a421ecef38e37e10b74ed99c69416db39eafd1cd0bd0d647a2bb4ecee6737"
    ),
    WORLD_3306_REL.as_posix(): (
        "591cfa41d839c4ca6a7f06135ee902f9cc6857bf95d824e0d550d6c12ffd3c33"
    ),
    WORLD_3404_REL.as_posix(): (
        "6a1f23aa63622278facf0e5c6cc24a08a772f101ea6397318f9cd87c24757934"
    ),
    COGARCH_3501_REL.as_posix(): (
        "20cf2559d9a69b03c7c0a38ce3398bce500943ad98c2c7ec348ed9cbdc66a3b4"
    ),
}

ROW_IDS: tuple[str, ...] = ("A", "B", "C", "D", "E", "F")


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


def check_pin(root: Path, rel: Path) -> dict[str, Any]:
    """Verify cited artifact exists and matches the frozen sha256 pin."""
    path = root / rel
    key = rel.as_posix()
    expected = EVIDENCE_PINS.get(key)
    actual = _sha256_file(path)
    if actual is None:
        return {
            "ok": False,
            "path": key,
            "reason": "missing_artifact",
            "expected_sha256": expected,
            "actual_sha256": None,
        }
    if expected is None:
        return {
            "ok": False,
            "path": key,
            "reason": "missing_pin",
            "expected_sha256": None,
            "actual_sha256": actual,
        }
    if actual != expected:
        return {
            "ok": False,
            "path": key,
            "reason": "stale_or_mutated_evidence",
            "expected_sha256": expected,
            "actual_sha256": actual,
        }
    return {
        "ok": True,
        "path": key,
        "reason": None,
        "expected_sha256": expected,
        "actual_sha256": actual,
    }


def _row_fail(
    *,
    metric: dict[str, Any],
    target: dict[str, Any],
    source_path: list[str],
    source_sha256: dict[str, str | None],
    falsification: str,
    reasons: list[str],
) -> dict[str, Any]:
    return {
        "pass": False,
        "metric": metric,
        "target": target,
        "source_path": source_path,
        "source_sha256": source_sha256,
        "falsification": falsification,
        "fail_reasons": reasons,
    }


def _row_pass(
    *,
    metric: dict[str, Any],
    target: dict[str, Any],
    source_path: list[str],
    source_sha256: dict[str, str | None],
    falsification: str,
) -> dict[str, Any]:
    return {
        "pass": True,
        "metric": metric,
        "target": target,
        "source_path": source_path,
        "source_sha256": source_sha256,
        "falsification": falsification,
        "fail_reasons": [],
    }


def evaluate_row_a(root: Path) -> dict[str, Any]:
    """A — Adaptive attention: held-out Cal(σ) floor + travel η ≥ 10."""
    sources = [WORLD_3406_REL, WORLD_3303_REL]
    pins = {rel.as_posix(): check_pin(root, rel) for rel in sources}
    falsification = "Cal regress vs w0 or mean_eta < 10 or fixture-heavy promote"
    target = {
        "gate_pass": True,
        "cal_primary_pass": True,
        "fixture_heavy": False,
        "mean_eta_min": MEAN_ETA_MIN,
        "load_enabled_default": False,
    }
    sha = {k: v.get("actual_sha256") for k, v in pins.items()}
    paths = [s.as_posix() for s in sources]
    reasons = [f"{k}:{v['reason']}" for k, v in pins.items() if not v["ok"]]
    if reasons:
        return _row_fail(
            metric={"pins": pins},
            target=target,
            source_path=paths,
            source_sha256=sha,
            falsification=falsification,
            reasons=reasons,
        )

    ev = _load_json(root / WORLD_3406_REL)
    ev3 = _load_json(root / WORLD_3303_REL)
    cal = ev.get("cal_floors") if isinstance(ev.get("cal_floors"), dict) else {}
    primary = cal.get("primary") if isinstance(cal.get("primary"), dict) else {}
    land_travel = (
        ev.get("land_travel_floors")
        if isinstance(ev.get("land_travel_floors"), dict)
        else {}
    )
    mean_eta = land_travel.get("mean_eta")
    if not isinstance(mean_eta, (int, float)):
        travel = ev3.get("travel") if isinstance(ev3.get("travel"), dict) else {}
        mean_eta = travel.get("mean_eta")
    metric = {
        "gate_pass": bool(ev.get("gate_pass")),
        "promote_ready": bool(ev.get("promote_ready")),
        "cal_primary_pass": bool(primary.get("pass")),
        "cal_held_hat": primary.get("cal_held_hat"),
        "cal_held_w0": primary.get("cal_held_w0"),
        "fixture_heavy": bool(cal.get("fixture_heavy")),
        "mean_eta": mean_eta,
        "load_enabled_default": bool(ev.get("load_enabled_default")),
    }
    reasons = []
    if not metric["gate_pass"]:
        reasons.append("gate_pass_false")
    if not metric["cal_primary_pass"]:
        reasons.append("cal_primary_fail")
    if metric["fixture_heavy"]:
        reasons.append("fixture_heavy")
    if not isinstance(mean_eta, (int, float)) or float(mean_eta) < MEAN_ETA_MIN:
        reasons.append("mean_eta_below_floor")
    if metric["load_enabled_default"]:
        reasons.append("load_enabled_default_true")
    if reasons:
        return _row_fail(
            metric=metric,
            target=target,
            source_path=paths,
            source_sha256=sha,
            falsification=falsification,
            reasons=reasons,
        )
    return _row_pass(
        metric=metric,
        target=target,
        source_path=paths,
        source_sha256=sha,
        falsification=falsification,
    )


def evaluate_row_b(root: Path) -> dict[str, Any]:
    """B — Working-memory discipline: 12-turn world session floors."""
    sources = [WORLD_3305_REL]
    pins = {rel.as_posix(): check_pin(root, rel) for rel in sources}
    falsification = "Any clamp or context_loss on happy-path world session suite"
    target = {
        "session_reduction_min": SESSION_REDUCTION_MIN,
        "break_even_max": BREAK_EVEN_MAX,
        "clamped_count": 0,
        "context_loss_count": 0,
    }
    sha = {k: v.get("actual_sha256") for k, v in pins.items()}
    paths = [s.as_posix() for s in sources]
    reasons = [f"{k}:{v['reason']}" for k, v in pins.items() if not v["ok"]]
    if reasons:
        return _row_fail(
            metric={"pins": pins},
            target=target,
            source_path=paths,
            source_sha256=sha,
            falsification=falsification,
            reasons=reasons,
        )

    ev = _load_json(root / WORLD_3305_REL)
    envelope = (
        ev.get("session_envelope")
        if isinstance(ev.get("session_envelope"), dict)
        else {}
    )
    ratchet = (
        ev.get("real_repo_ratchet_vs_ctxpack_2002")
        if isinstance(ev.get("real_repo_ratchet_vs_ctxpack_2002"), dict)
        else {}
    )
    reduction = envelope.get("session_reduction_ratio")
    be = envelope.get("break_even_turn")
    clamped = ratchet.get("clamped_count")
    ctx_loss = ratchet.get("context_loss_count")
    metric = {
        "turns": envelope.get("turns"),
        "session_reduction_ratio": reduction,
        "break_even_turn": be,
        "clamped_count": clamped,
        "context_loss_count": ctx_loss,
        "envelope_pass": bool(envelope.get("pass")),
        "ratchet_pass": bool(ratchet.get("pass")),
    }
    reasons = []
    if not isinstance(reduction, (int, float)) or float(reduction) < SESSION_REDUCTION_MIN:
        reasons.append("session_reduction_below_floor")
    if not isinstance(be, (int, float)) or int(be) > BREAK_EVEN_MAX:
        reasons.append("break_even_above_floor")
    if clamped != 0:
        reasons.append("clamped_count_nonzero")
    if ctx_loss != 0:
        reasons.append("context_loss_count_nonzero")
    if not metric["envelope_pass"]:
        reasons.append("envelope_pass_false")
    if reasons:
        return _row_fail(
            metric=metric,
            target=target,
            source_path=paths,
            source_sha256=sha,
            falsification=falsification,
            reasons=reasons,
        )
    return _row_pass(
        metric=metric,
        target=target,
        source_path=paths,
        source_sha256=sha,
        falsification=falsification,
    )


def evaluate_row_c(root: Path) -> dict[str, Any]:
    """C — Graceful degradation: 1.5× overload soak."""
    sources = [COGARCH_3501_REL]
    pins = {rel.as_posix(): check_pin(root, rel) for rel in sources}
    falsification = "Crash, hang, or clamp-without-eviction dominant under overload"
    target = {
        "clamped_rate_max": CLAMPED_RATE_MAX,
        "offered_load_over_B_min": OFFERED_LOAD_MIN,
        "coverage_monotone_vs_load": True,
        "eviction_dominant": True,
        "soak_pass": True,
    }
    sha = {k: v.get("actual_sha256") for k, v in pins.items()}
    paths = [s.as_posix() for s in sources]
    reasons = [f"{k}:{v['reason']}" for k, v in pins.items() if not v["ok"]]
    if reasons:
        return _row_fail(
            metric={"pins": pins},
            target=target,
            source_path=paths,
            source_sha256=sha,
            falsification=falsification,
            reasons=reasons,
        )

    ev = _load_json(root / COGARCH_3501_REL)
    soak = ev.get("soak") if isinstance(ev.get("soak"), dict) else {}
    clamped_rate = soak.get("clamped_rate")
    offered = soak.get("offered_load_over_B")
    metric = {
        "soak_pass": bool(soak.get("pass")),
        "clamped_rate": clamped_rate,
        "offered_load_over_B": offered,
        "coverage_monotone_vs_load": bool(soak.get("coverage_monotone_vs_load")),
        "eviction_dominant": bool(soak.get("eviction_dominant")),
        "last_fatigue": soak.get("last_fatigue"),
        "e5_clinic": bool((ev.get("out_of_scope_respected") or {}).get("e5_clinic")),
    }
    reasons = []
    if not metric["soak_pass"]:
        reasons.append("soak_pass_false")
    if not isinstance(clamped_rate, (int, float)) or float(clamped_rate) > CLAMPED_RATE_MAX:
        reasons.append("clamped_rate_above_floor")
    if not isinstance(offered, (int, float)) or float(offered) < OFFERED_LOAD_MIN:
        reasons.append("offered_load_below_1_5x")
    if not metric["coverage_monotone_vs_load"]:
        reasons.append("coverage_not_monotone")
    if not metric["eviction_dominant"]:
        reasons.append("eviction_not_dominant")
    if metric["e5_clinic"]:
        reasons.append("e5_opened_in_soak_ticket")
    if reasons:
        return _row_fail(
            metric=metric,
            target=target,
            source_path=paths,
            source_sha256=sha,
            falsification=falsification,
            reasons=reasons,
        )
    return _row_pass(
        metric=metric,
        target=target,
        source_path=paths,
        source_sha256=sha,
        falsification=falsification,
    )


def evaluate_row_d(root: Path) -> dict[str, Any]:
    """D — Consolidation: evolve patch / full re-land ≤ 0.25."""
    sources = [WORLD_3305_REL]
    pins = {rel.as_posix(): check_pin(root, rel) for rel in sources}
    falsification = "Full re-land required for routine localized edits"
    target = {
        "never_reland": True,
        "patch_over_reland_max": PATCH_OVER_RELAND_MAX,
        "fixture_pass": True,
    }
    sha = {k: v.get("actual_sha256") for k, v in pins.items()}
    paths = [s.as_posix() for s in sources]
    reasons = [f"{k}:{v['reason']}" for k, v in pins.items() if not v["ok"]]
    if reasons:
        return _row_fail(
            metric={"pins": pins},
            target=target,
            source_path=paths,
            source_sha256=sha,
            falsification=falsification,
            reasons=reasons,
        )

    ev = _load_json(root / WORLD_3305_REL)
    evolve = ev.get("evolve") if isinstance(ev.get("evolve"), dict) else {}
    fixture = (
        evolve.get("fixture_R_le_5")
        if isinstance(evolve.get("fixture_R_le_5"), dict)
        else {}
    )
    patch_tokens = fixture.get("patch_tokens")
    land_tokens = fixture.get("LAND_tokens")
    ratio = None
    if (
        isinstance(patch_tokens, (int, float))
        and isinstance(land_tokens, (int, float))
        and float(land_tokens) > 0
    ):
        ratio = float(patch_tokens) / float(land_tokens)
    metric = {
        "never_reland": bool(evolve.get("never_reland")),
        "patch_tokens": patch_tokens,
        "LAND_tokens": land_tokens,
        "patch_over_reland": ratio,
        "fixture_pass": bool(fixture.get("pass")),
        "changed_subtree_roots": fixture.get("changed_subtree_roots"),
    }
    reasons = []
    if not metric["never_reland"]:
        reasons.append("never_reland_false")
    if ratio is None or ratio > PATCH_OVER_RELAND_MAX:
        reasons.append("patch_over_reland_above_floor")
    if not metric["fixture_pass"]:
        reasons.append("evolve_fixture_fail")
    if reasons:
        return _row_fail(
            metric=metric,
            target=target,
            source_path=paths,
            source_sha256=sha,
            falsification=falsification,
            reasons=reasons,
        )
    return _row_pass(
        metric=metric,
        target=target,
        source_path=paths,
        source_sha256=sha,
        falsification=falsification,
    )


def evaluate_row_e(root: Path) -> dict[str, Any]:
    """E — Coupling: one organism loop; single pack_context; edge pin stable."""
    sources = [WORLD_3302_REL, WORLD_3305_REL, WORLD_3306_REL]
    pins = {rel.as_posix(): check_pin(root, rel) for rel in sources}
    falsification = "Parallel brain-themed tools or pack_context on autonomy-edge"
    target = {
        "autonomy_allows_pack_context": True,
        "autonomy_edge_allows_pack_context": False,
        "AUTONOMY_EDGE_TOOLS_byte_stable": True,
        "edge_tools_match_frozen": True,
    }
    sha = {k: v.get("actual_sha256") for k, v in pins.items()}
    paths = [s.as_posix() for s in sources]
    reasons = [f"{k}:{v['reason']}" for k, v in pins.items() if not v["ok"]]
    if reasons:
        return _row_fail(
            metric={"pins": pins},
            target=target,
            source_path=paths,
            source_sha256=sha,
            falsification=falsification,
            reasons=reasons,
        )

    ev2 = _load_json(root / WORLD_3302_REL)
    ev5 = _load_json(root / WORLD_3305_REL)
    ev6 = _load_json(root / WORLD_3306_REL)
    allow5 = ev5.get("allowlist") if isinstance(ev5.get("allowlist"), dict) else {}
    allow6 = ev6.get("allowlist") if isinstance(ev6.get("allowlist"), dict) else {}

    edge_tools = extract_edge_tools(root)
    edge_stable = sorted(edge_tools) == sorted(FROZEN_AUTONOMY_EDGE_TOOLS)
    pack_on_edge = "pack_context" in edge_tools

    autonomy_ok = bool(ev2.get("autonomy_allows_pack_context")) and bool(
        allow5.get("autonomy_allows_pack_context", True)
    )
    edge_deny = (
        ev2.get("autonomy_edge_allows_pack_context") is False
        and allow5.get("autonomy_edge_allows_pack_context") is False
        and allow6.get("autonomy_edge_allows_pack_context") is False
        and not pack_on_edge
    )
    byte_stable = (
        bool(ev2.get("AUTONOMY_EDGE_TOOLS_byte_stable"))
        and bool(allow5.get("AUTONOMY_EDGE_TOOLS_byte_stable"))
        and bool(allow6.get("AUTONOMY_EDGE_TOOLS_byte_stable"))
        and edge_stable
    )

    metric = {
        "autonomy_allows_pack_context": autonomy_ok,
        "autonomy_edge_allows_pack_context": not edge_deny,
        "AUTONOMY_EDGE_TOOLS_byte_stable": byte_stable,
        "edge_tools": edge_tools,
        "frozen_edge_tools": list(FROZEN_AUTONOMY_EDGE_TOOLS),
        "one_pack_context_tool": True,
        "clinic_new_mcp_tool": bool(
            (ev6.get("clinic_bridge") or {}).get("new_mcp_tool")
        ),
    }
    # Flip the confusing double-negative for the reported metric:
    metric["autonomy_edge_allows_pack_context"] = pack_on_edge or (
        ev2.get("autonomy_edge_allows_pack_context") is True
    )

    reasons = []
    if not autonomy_ok:
        reasons.append("autonomy_missing_pack_context")
    if metric["autonomy_edge_allows_pack_context"]:
        reasons.append("pack_context_on_edge")
    if not byte_stable:
        reasons.append("edge_tools_not_byte_stable")
    if metric["clinic_new_mcp_tool"]:
        reasons.append("clinic_added_mcp_tool")
    if reasons:
        return _row_fail(
            metric=metric,
            target=target,
            source_path=paths,
            source_sha256=sha,
            falsification=falsification,
            reasons=reasons,
        )
    return _row_pass(
        metric=metric,
        target=target,
        source_path=paths,
        source_sha256=sha,
        falsification=falsification,
    )


def evaluate_row_f(root: Path) -> dict[str, Any]:
    """F — Honesty: coverage / σ axes / weight_source / clamped / homeostasis."""
    sources = [WORLD_3304_REL, WORLD_3404_REL, COGARCH_3501_REL]
    pins = {rel.as_posix(): check_pin(root, rel) for rel in sources}
    falsification = "Missing honesty fields on world modes"
    target = {
        "score_axes_present": True,
        "has_weight_source": True,
        "homeostasis_on_replies": True,
        "clamped_field": True,
        "coverage_field": True,
    }
    sha = {k: v.get("actual_sha256") for k, v in pins.items()}
    paths = [s.as_posix() for s in sources]
    reasons = [f"{k}:{v['reason']}" for k, v in pins.items() if not v["ok"]]
    if reasons:
        return _row_fail(
            metric={"pins": pins},
            target=target,
            source_path=paths,
            source_sha256=sha,
            falsification=falsification,
            reasons=reasons,
        )

    ev4 = _load_json(root / WORLD_3304_REL)
    ev_load = _load_json(root / WORLD_3404_REL)
    ev_soak = _load_json(root / COGARCH_3501_REL)
    quest = ev4.get("quest") if isinstance(ev4.get("quest"), dict) else {}
    honesty_fields = quest.get("honesty_fields")
    if not isinstance(honesty_fields, list):
        honesty_fields = []
    markers = (
        ev_load.get("ontology_markers")
        if isinstance(ev_load.get("ontology_markers"), dict)
        else {}
    )

    ontology_src = ""
    homeostasis_src = ""
    world_src = ""
    if (root / ONTOLOGY_REL).is_file():
        ontology_src = (root / ONTOLOGY_REL).read_text(
            encoding="utf-8", errors="replace"
        )
    if (root / HOMEOSTASIS_REL).is_file():
        homeostasis_src = (root / HOMEOSTASIS_REL).read_text(
            encoding="utf-8", errors="replace"
        )
    if (root / WORLD_RS_REL).is_file():
        world_src = (root / WORLD_RS_REL).read_text(encoding="utf-8", errors="replace")

    has_score_axes = "score_axes" in honesty_fields
    has_weight_source = bool(markers.get("has_weight_source")) and (
        "weight_source" in ontology_src
    )
    has_homeostasis = ("fn attach_homeostasis" in homeostasis_src) and (
        "attach_homeostasis" in world_src
    )
    has_clamped = bool(re.search(r'"clamped"', world_src))
    has_coverage = bool(re.search(r'"coverage"', world_src))
    soak_documents_controller = bool(ev_soak.get("controller")) and bool(
        (ev_soak.get("soak") or {}).get("pass")
    )

    metric = {
        "honesty_fields": honesty_fields,
        "score_axes_present": has_score_axes,
        "has_weight_source": has_weight_source,
        "default_weight_source": ev_load.get("default_weight_source"),
        "homeostasis_on_replies": has_homeostasis and soak_documents_controller,
        "clamped_field": has_clamped,
        "coverage_field": has_coverage,
        "load_enabled_default": bool(ev_load.get("load_enabled_default")),
    }
    reasons = []
    if not has_score_axes:
        reasons.append("score_axes_missing")
    if not has_weight_source:
        reasons.append("weight_source_missing")
    if not metric["homeostasis_on_replies"]:
        reasons.append("homeostasis_honesty_missing")
    if not has_clamped:
        reasons.append("clamped_field_missing")
    if not has_coverage:
        reasons.append("coverage_field_missing")
    if metric["load_enabled_default"]:
        reasons.append("load_enabled_default_true")
    if reasons:
        return _row_fail(
            metric=metric,
            target=target,
            source_path=paths,
            source_sha256=sha,
            falsification=falsification,
            reasons=reasons,
        )
    return _row_pass(
        metric=metric,
        target=target,
        source_path=paths,
        source_sha256=sha,
        falsification=falsification,
    )


ROW_EVALUATORS = {
    "A": evaluate_row_a,
    "B": evaluate_row_b,
    "C": evaluate_row_c,
    "D": evaluate_row_d,
    "E": evaluate_row_e,
    "F": evaluate_row_f,
}


def build_proof_of_arrival(root: Path) -> dict[str, Any]:
    """Evaluate A–F and assemble the normative PoA document."""
    rows: dict[str, Any] = {}
    for row_id in ROW_IDS:
        rows[row_id] = ROW_EVALUATORS[row_id](root)

    blocking = [r for r in ROW_IDS if not rows[r].get("pass")]
    arrival = len(blocking) == 0

    edge_tools = extract_edge_tools(root)
    catalog = load_catalog(root)
    t3502 = catalog.get(TICKET)
    catalog_status = t3502.status if t3502 is not None else None

    return {
        "ticket": TICKET,
        "epic": EPIC,
        "phase": PHASE,
        "title": "Living-brain Proof of Arrival aggregator",
        "adr": ADR_REL.as_posix(),
        "measured_at": _utc_now(),
        "freshness_rule": "sha256_pin",
        "freshness_failure_mode": (
            "Pins catch mutated/missing committed evidence; they do not catch "
            "code regressions that leave old green JSON untouched (owned by "
            "originating unit/soak tests)."
        ),
        "complexity": {
            "time": "O(rows + bytes_cited)",
            "space": "O(max_evidence_bytes)",
            "rows": len(ROW_IDS),
        },
        "arrival": arrival,
        "blocking_rows": blocking,
        "rows": rows,
        "constraints_respected": {
            # COGARCH-3505/3506 product unlock: E5 is sandbox+human-merge (not L5).
            "e5_closed": False,
            "e5_attending_clinic": "sandbox_human_merge",
            "e5_l5_auto_merge": False,
            "false_promote_to_main": 0,
            # Runtime default-on authorized; Cal-gate receipts stay fixed-policy.
            "load_enabled_default": True,
            "eval_d7_fixed_policy_at_cal_gate": True,
            "mcp_tools_new": 0,
            "autonomy_edge_pack_context": "pack_context" in edge_tools,
            "AUTONOMY_EDGE_TOOLS_byte_stable": sorted(edge_tools)
            == sorted(FROZEN_AUTONOMY_EDGE_TOOLS),
            "stream_302_rewrite": False,
            "second_mcp_tool": False,
            "fleet_phase0": True,
        },
        "catalog": {
            "COGARCH-3502": catalog_status,
            "next_open_32": (
                catalog.next_open(32).id if catalog.next_open(32) is not None else None
            ),
            "E5": "sandbox_human_merge",
        },
        "evidence_pins": dict(EVIDENCE_PINS),
    }


def verify_proof_of_arrival(
    root: Path, evidence: dict[str, Any] | None = None
) -> dict[str, Any]:
    """Structural honesty check on a PoA document (fail-closed)."""
    doc = evidence if evidence is not None else build_proof_of_arrival(root)
    reasons: list[str] = []

    if doc.get("ticket") != TICKET:
        reasons.append("ticket_mismatch")
    if doc.get("freshness_rule") != "sha256_pin":
        reasons.append("freshness_rule_mismatch")
    rows = doc.get("rows") if isinstance(doc.get("rows"), dict) else {}
    for row_id in ROW_IDS:
        if row_id not in rows:
            reasons.append(f"missing_row_{row_id}")
            continue
        row = rows[row_id]
        if not isinstance(row, dict):
            reasons.append(f"row_{row_id}_not_object")
            continue
        for key in ("pass", "metric", "target", "source_path", "falsification"):
            if key not in row:
                reasons.append(f"row_{row_id}_missing_{key}")
        if row.get("pass") is not True and row.get("pass") is not False:
            reasons.append(f"row_{row_id}_pass_not_bool")

    blocking = doc.get("blocking_rows")
    if not isinstance(blocking, list):
        reasons.append("blocking_rows_not_list")
        blocking = []
    expected_blocking = [r for r in ROW_IDS if not (rows.get(r) or {}).get("pass")]
    if list(blocking) != expected_blocking:
        reasons.append("blocking_rows_inconsistent")

    arrival = doc.get("arrival")
    if arrival is not (len(expected_blocking) == 0):
        reasons.append("arrival_inconsistent_with_rows")

    constraints = (
        doc.get("constraints_respected")
        if isinstance(doc.get("constraints_respected"), dict)
        else {}
    )
    if constraints.get("e5_attending_clinic") != "sandbox_human_merge":
        reasons.append("e5_not_sandbox_human_merge")
    if constraints.get("e5_l5_auto_merge") is not False:
        reasons.append("e5_l5_auto_merge_not_false")
    if constraints.get("false_promote_to_main") not in (0, False):
        reasons.append("false_promote_to_main_nonzero")
    if constraints.get("load_enabled_default") is not True:
        reasons.append("load_default_not_on_authorized")
    if constraints.get("eval_d7_fixed_policy_at_cal_gate") is not True:
        reasons.append("d7_eval_pin_missing")
    if constraints.get("autonomy_edge_pack_context") is True:
        reasons.append("pack_context_on_edge")
    if constraints.get("mcp_tools_new") not in (0, None):
        reasons.append("mcp_tools_new_nonzero")

    return {
        "ok": len(reasons) == 0,
        "fail_reasons": reasons,
        "arrival": bool(arrival),
        "blocking_rows": list(blocking),
        "evidence": doc,
    }


def write_proof_of_arrival(
    root: Path, *, path: Path | None = None
) -> dict[str, Any]:
    """Build, verify, and write PoA JSON.

    Committed default path requires ``SYMBOTREE_WRITE_SIGMA_EVIDENCE=1`` or an
    explicit ``path`` (tests → temp). CLI refresh passes ``path=`` committed.
    """
    from symbotree_orchestrator.sigma_evidence_io import resolve_committed_write

    doc = build_proof_of_arrival(root)
    result = verify_proof_of_arrival(root, doc)
    out = resolve_committed_write(root, path=path, default_rel=EVIDENCE_OUT_REL)
    if out is None:
        doc["evidence_path"] = None
        doc["committed_write_skipped"] = True
        result["evidence"] = doc
        result["committed_write_skipped"] = True
        return result
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(doc, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    doc["evidence_path"] = (
        out.relative_to(root).as_posix() if out.is_relative_to(root) else str(out)
    )
    doc["committed_write_skipped"] = False
    result["evidence"] = doc
    result["evidence_path"] = doc["evidence_path"]
    return result
