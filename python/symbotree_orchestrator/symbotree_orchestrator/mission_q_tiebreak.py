"""AGENT-3711 — Near-Ĵ σ softmax tie-break (inference only; default-off).

Gates:
  SYMBOTREE_MISSION_Q_LOAD=1  → may load Q artifact
  SYMBOTREE_SIGMA_WEIGHTS_LOAD must stay 0 in CI (ontology σ separate)
  SYMBOTREE_PLASTICITY unset/0 (no online weight write)

Cal: reuses sigma_cal_gate floors; on fail → refuse Q apply
     (q_refuse_code=mission_q_cal_refuse) and keep argmin-Ĵ.
"""

from __future__ import annotations

import json
import os
from pathlib import Path
from typing import Any

from symbotree_orchestrator.mission_q_trainer import (
    ARTIFACT_REL,
    EPSILON_J,
    MATURITY_CONTENT_HASH,
    MATURITY_SHA256_PIN,
    q_value,
    softmax,
)
from symbotree_orchestrator.sigma_cal_gate import (
    TRAINING_REPORT_REL as CAL_TRAINING_REPORT_REL,
)
from symbotree_orchestrator.sigma_cal_gate import evaluate_cal_floors

MISSION_Q_LOAD_FLAG = "SYMBOTREE_MISSION_Q_LOAD"
LOAD_FLAG = "SYMBOTREE_SIGMA_WEIGHTS_LOAD"
PLASTICITY_FLAG = "SYMBOTREE_PLASTICITY"


def _env_truthy(name: str) -> bool:
    v = os.environ.get(name, "")
    return v == "1" or v.lower() in ("true", "yes", "on")


def load_pins_fail_closed() -> dict[str, Any]:
    """CI / default runtime pins — measurable fail-closed posture."""
    load = os.environ.get(LOAD_FLAG, "0")
    plast = os.environ.get(PLASTICITY_FLAG, "0")
    mq = os.environ.get(MISSION_Q_LOAD_FLAG, "0")
    return {
        "sigma_weights_load": load if load != "" else "0",
        "plasticity": plast if plast != "" else "0",
        "mission_q_load": mq if mq != "" else "0",
        "fail_closed": (load in ("", "0"))
        and (plast in ("", "0"))
        and (mq in ("", "0")),
    }


def default_honesty() -> dict[str, Any]:
    return {
        "q_tiebreak_applied": False,
        "candidates": [],
        "cal_ok": False,
        "load_source": "fail_closed",
        "maturity_pin_sha256": MATURITY_SHA256_PIN,
        "maturity_pin_content_hash": MATURITY_CONTENT_HASH,
        "q_refuse_code": None,
        "epsilon_j": EPSILON_J,
    }


def _load_json(path: Path) -> dict[str, Any]:
    if not path.is_file():
        return {}
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return {}
    return data if isinstance(data, dict) else {}


def evaluate_mission_q_cal(root: Path) -> dict[str, Any]:
    """Reuse existing Cal floors (WORLD-3405); do not invent a second Cal metric.

    Mission Q apply requires primary held log-loss strictly better than w0 plus
    train/held count floors — not full promote_ready (human/PoA separate).
    """
    report = _load_json(root / CAL_TRAINING_REPORT_REL)
    if not report:
        return {
            "cal_ok": False,
            "reason": "cal_training_report_absent",
            "floors": {},
            "promote_ready": False,
        }
    floors = evaluate_cal_floors(report)
    primary_ok = bool((floors.get("primary") or {}).get("pass"))
    counts_ok = bool(floors.get("train_floor_met")) and bool(floors.get("held_floor_met"))
    cal_ok = primary_ok and counts_ok
    return {
        "cal_ok": cal_ok,
        "floors": floors,
        "promote_ready": False,  # never auto-promote from mission Q path
        "reason": None if cal_ok else "mission_q_cal_refuse",
    }


def state_flags_from_goal(
    goal: str,
    *,
    path: str | None,
    name: str | None,
    force_playbook: str | None = None,
) -> dict[str, bool]:
    g = goal.lower()
    known = bool(path and name)
    return {
        "known_symbol": known,
        "edit_intent": any(
            k in g for k in ("edit", "mutate", "change", "fix", "patch", "rewrite")
        ),
        "loc_intent": any(
            k in g for k in ("locate", "find symbol", "query_ast", "where is symbol")
        ),
        "explore": "explore" in g or "atlas" in g or "unknown" in g,
        "sast": "sast" in g or "vuln" in g or "security scan" in g,
        "heal": "heal" in g,
        "navigate": any(k in g for k in ("navigate", "travel", "probe", "path to")),
        "promote": "promote" in g or "closed-loop" in g or "closed loop" in g,
        "verify": "verify" in g,
        "soak": any(k in g for k in ("soak", "cum_hub_cov", "unseen hub", "e-infinity")),
        "greenfield": any(k in g for k in ("greenfield", "new file", "new module")),
        "resume": any(k in g for k in ("resume", "null-delta", "evolve")),
        "media": any(k in g for k in ("json patch", "yaml patch", "non-ast", "rfc6902")),
        "l5": any(k in g for k in ("l5", "promote_ready", "human_unlock_3710")),
        "status": "status" in g or "list_promote" in g,
        "force": bool(force_playbook),
    }


def near_j_band(
    candidates: list[dict[str, Any]],
    *,
    epsilon: float = EPSILON_J,
) -> tuple[float, list[dict[str, Any]]]:
    """Return (j_star, band) where band = {p : |J(p)-J*| ≤ ε}."""
    if not candidates:
        return float("inf"), []
    j_star = min(float(c["j_hat"]) for c in candidates)
    band = [c for c in candidates if abs(float(c["j_hat"]) - j_star) <= epsilon]
    return j_star, band


def select_with_q_tiebreak(
    matching: list[dict[str, Any]],
    *,
    root: Path | None,
    state_flags: dict[str, bool],
    epsilon: float = EPSILON_J,
) -> tuple[dict[str, Any] | None, dict[str, Any]]:
    """Among initiation-matching playbooks, argmin Ĵ then optional σ-Q tie-break.

    Returns (selected_playbook_dict, honesty).
    """
    honesty = default_honesty()
    if not matching:
        return None, honesty

    # Stable argmin-Ĵ baseline.
    ordered = sorted(matching, key=lambda p: (float(p["j_hat"]), str(p["id"])))
    j_star, band = near_j_band(ordered, epsilon=epsilon)
    honesty["candidates"] = [
        {"id": c["id"], "j_hat": float(c["j_hat"]), "q": None, "p_sigma": None}
        for c in band
    ]

    if not _env_truthy(MISSION_Q_LOAD_FLAG):
        honesty["load_source"] = "fail_closed"
        return ordered[0], honesty

    if _env_truthy(PLASTICITY_FLAG):
        # Plasticity armed ⇒ refuse Q apply (no online write path; fail closed).
        honesty["load_source"] = "plasticity_armed_refuse"
        honesty["q_refuse_code"] = "mission_q_plasticity_refuse"
        return ordered[0], honesty

    root = root or Path.cwd()
    art = _load_json(root / ARTIFACT_REL)
    if not art or not isinstance(art.get("weights"), list):
        honesty["load_source"] = "absent_artifact"
        honesty["q_refuse_code"] = "mission_q_artifact_absent"
        return ordered[0], honesty

    cal = evaluate_mission_q_cal(root)
    honesty["cal_ok"] = bool(cal.get("cal_ok"))
    if not honesty["cal_ok"]:
        honesty["load_source"] = "cal_refuse"
        honesty["q_refuse_code"] = "mission_q_cal_refuse"
        return ordered[0], honesty

    w = [float(x) for x in art["weights"]]
    # Pad / truncate to feature dim.
    from symbotree_orchestrator.mission_q_trainer import FEATURE_DIM

    if len(w) < FEATURE_DIM:
        w = w + [0.0] * (FEATURE_DIM - len(w))
    w = w[:FEATURE_DIM]

    scores = [q_value(w, state_flags, str(c["id"])) for c in band]
    probs = softmax(scores)
    for i, c in enumerate(band):
        honesty["candidates"][i]["q"] = scores[i]
        honesty["candidates"][i]["p_sigma"] = probs[i]

    if len(band) < 2:
        honesty["load_source"] = "env_mission_q"
        honesty["q_tiebreak_applied"] = False
        return ordered[0], honesty

    best_i = max(range(len(band)), key=lambda i: (probs[i], -float(band[i]["j_hat"])))
    honesty["q_tiebreak_applied"] = True
    honesty["load_source"] = "env_mission_q"
    honesty["j_star"] = j_star
    return band[best_i], honesty


def job_a_cannot_steal_via_tiebreak(
    *,
    job_a_j: float = 220.0,
    other_j: float,
    epsilon: float = EPSILON_J,
) -> bool:
    """Pure predicate: if |ΔĴ| > ε, other is outside band of Job A argmin."""
    return abs(other_j - job_a_j) > epsilon
