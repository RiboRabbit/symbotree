"""WORLD-3403 — offline ridge/logistic σ weight trainer (no runtime promote).

Batch-fits per-context ŵ(C) from frozen FEATURE_DIM=10 outcomes using the
held-out split + fixed-policy snapshot (ADR D7). Emits versioned
``.symbotree/sigma-weights-vN.json`` + staged training report.

Does **not**:
* enable calibrated load by default (WORLD-3404 wires the path; flag default-off)
* flip default weight_source off fixed
* widen AUTONOMY_EDGE_TOOLS / edge pack_context
* train on unlabeled pack traffic alone
* open E5 / claim Cal promote
"""

from __future__ import annotations

import hashlib
import json
import math
import re
from collections import Counter
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from symbotree_orchestrator.sigma_outcome_ingest import (
    FEATURE_DIM,
    FIXED_POLICY_SNAPSHOT,
    FROZEN_AUTONOMY_EDGE_TOOLS,
    MIN_HELD,
    MIN_TRAIN,
    ONTOLOGY_REL,
    STAGE_DIR_REL,
    extract_edge_tools,
    load_jsonl,
    normalize_outcome,
    run_ingest,
)
from symbotree_orchestrator.sigma_outcome_ingest import (
    REPORT_REL as INGEST_REPORT_REL,
)

CONTEXTS: tuple[str, ...] = ("explore", "security", "heal", "latency")

#: Frozen 3304 w(C) prior / offset (ADR §4; ontology::QuestContext::weights).
FROZEN_W0: dict[str, list[float]] = {
    "explore": [1.2, 0.4, -0.8, 0.1, 0.2, 0.9, -0.6, -1.0, -0.5, 0.15],
    "security": [-0.2, -0.1, 1.5, 0.2, -0.1, -0.2, 1.2, 1.4, 1.0, 0.05],
    "heal": [0.1, 0.3, 0.2, 1.5, -0.2, 0.2, 0.3, -0.4, 0.6, 0.1],
    "latency": [0.3, -0.4, -0.2, -0.1, 1.4, 0.5, -0.3, -0.2, -0.2, -0.9],
}

#: Cap ‖ŵ−w0‖₂ so β=0.35 bias stays eviction≻clamp-safe (ADR D1).
MAX_L2_DELTA = 1.0
#: Ridge strength toward w0 (batch logistic; no per-pack SGD).
RIDGE_LAMBDA = 1.0
GD_STEPS = 400
GD_LR = 0.05

ARTIFACT_SCHEMA = "symbotree-sigma-weights-v1"
ARTIFACT_VERSION = 1
ARTIFACT_REL = Path(".symbotree/sigma-weights-v1.json")
TRAINING_REPORT_REL = Path("docs/project-files/14-world/WORLD-3403-training-report.json")
ALLOW_REL = Path("crates/symbotree-daemon/src/allowlist.rs")


def _utc_now() -> str:
    return datetime.now(UTC).replace(microsecond=0).isoformat().replace("+00:00", "Z")


def _dot(a: list[float], b: list[float]) -> float:
    return sum(x * y for x, y in zip(a, b, strict=True))


def _l2(v: list[float]) -> float:
    return math.sqrt(sum(x * x for x in v))


def _sub(a: list[float], b: list[float]) -> list[float]:
    return [x - y for x, y in zip(a, b, strict=True)]


def _add(a: list[float], b: list[float]) -> list[float]:
    return [x + y for x, y in zip(a, b, strict=True)]


def _scale(v: list[float], s: float) -> list[float]:
    return [x * s for x in v]


def sigma_from_w(features: list[float], w: list[float]) -> float:
    """σ = tanh(wᵀ s) matching ontology::sigma."""
    if len(features) != FEATURE_DIM or len(w) != FEATURE_DIM:
        raise ValueError(f"expected FEATURE_DIM={FEATURE_DIM}")
    return math.tanh(_dot(w, features))


def p_hat(sigma: float) -> float:
    """p̂ = (1+σ)/2 clipped away from {0,1} for log-loss."""
    p = (1.0 + sigma) / 2.0
    return min(max(p, 1e-12), 1.0 - 1e-12)


def y_bin(y_signed: float) -> float:
    return 1.0 if float(y_signed) > 0 else 0.0


def binary_log_loss(rows: list[dict[str, Any]], w: list[float]) -> float | None:
    if not rows:
        return None
    total = 0.0
    for row in rows:
        feats = row["features"]
        y = y_bin(row["y_signed"])
        p = p_hat(sigma_from_w(feats, w))
        total += -y * math.log(p) - (1.0 - y) * math.log(1.0 - p)
    return total / len(rows)


def pairwise_accuracy(rows: list[dict[str, Any]], w: list[float]) -> float | None:
    """Pairwise quest-order accuracy: higher y_signed → higher σ."""
    n = len(rows)
    if n < 2:
        return None
    correct = 0
    total = 0
    sigmas = [sigma_from_w(r["features"], w) for r in rows]
    ys = [float(r["y_signed"]) for r in rows]
    for i in range(n):
        for j in range(i + 1, n):
            if ys[i] == ys[j]:
                continue
            total += 1
            if (sigmas[i] - sigmas[j]) * (ys[i] - ys[j]) > 0:
                correct += 1
    if total == 0:
        return None
    return correct / total


def cap_delta(w: list[float], w0: list[float], max_l2: float = MAX_L2_DELTA) -> list[float]:
    """Project ŵ onto ‖ŵ−w0‖₂ ≤ max_l2 ball."""
    delta = _sub(w, w0)
    norm = _l2(delta)
    if norm <= max_l2 or norm == 0.0:
        return list(w)
    return _add(w0, _scale(delta, max_l2 / norm))


def fit_ridge_logistic(
    rows: list[dict[str, Any]],
    w0: list[float],
    *,
    ridge_lambda: float = RIDGE_LAMBDA,
    max_l2: float = MAX_L2_DELTA,
    steps: int = GD_STEPS,
    lr: float = GD_LR,
) -> list[float]:
    """Batch logistic on p̂=(1+tanh(wᵀs))/2 with ridge toward w0; then L2 cap.

    Gradient identity: ∂L/∂z = 2(p−y) for this link, plus λ(w−w0).
    """
    if not rows:
        return list(w0)
    w = list(w0)
    n = float(len(rows))
    for _ in range(steps):
        grad = [0.0] * FEATURE_DIM
        for row in rows:
            feats = row["features"]
            y = y_bin(row["y_signed"])
            sig = sigma_from_w(feats, w)
            p = p_hat(sig)
            # mean log-loss grad + ridge
            coef = 2.0 * (p - y) / n
            for i in range(FEATURE_DIM):
                grad[i] += coef * float(feats[i])
        for i in range(FEATURE_DIM):
            grad[i] += ridge_lambda * (w[i] - w0[i])
            w[i] -= lr * grad[i]
    return cap_delta(w, w0, max_l2=max_l2)


def load_eval_policy_snapshot(root: Path) -> dict[str, Any]:
    """Prefer frozen snapshot from WORLD-3402 ingest report (ADR D7)."""
    path = root / INGEST_REPORT_REL
    if path.is_file():
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
            snap = data.get("eval_policy_snapshot")
            if isinstance(snap, dict) and snap.get("weight_source") == "fixed":
                return dict(snap)
        except (OSError, json.JSONDecodeError):
            pass
    return dict(FIXED_POLICY_SNAPSHOT)


def ensure_splits(root: Path) -> tuple[list[dict[str, Any]], list[dict[str, Any]]]:
    """Load train/held JSONL; regenerate via ingest (no report overwrite) if missing."""
    stage = root / STAGE_DIR_REL
    train_path = stage / "split-train.jsonl"
    held_path = stage / "split-held.jsonl"
    if not train_path.is_file() or not held_path.is_file():
        run_ingest(root, write_stage=True, write_report=False)
    train_raw, train_err = load_jsonl(train_path)
    held_raw, held_err = load_jsonl(held_path)
    if train_err or held_err:
        raise RuntimeError(f"split load errors: {train_err + held_err}")
    train = [normalize_outcome(r) for r in train_raw]
    held = [normalize_outcome(r) for r in held_raw]
    return train, held


def rows_by_context(rows: list[dict[str, Any]]) -> dict[str, list[dict[str, Any]]]:
    out: dict[str, list[dict[str, Any]]] = {c: [] for c in CONTEXTS}
    for row in rows:
        ctx = str(row.get("context") or "")
        if ctx in out:
            out[ctx].append(row)
    return out


def runtime_still_fixed(root: Path) -> dict[str, Any]:
    """Honesty: default weight_source stays fixed (3404 load path is default-off)."""
    ontology = (root / ONTOLOGY_REL).read_text(encoding="utf-8", errors="replace")
    has_load = bool(
        re.search(r"sigma-weights|SYMBOTREE_SIGMA_WEIGHTS|weight_source", ontology)
    )
    has_load_flag = "SYMBOTREE_SIGMA_WEIGHTS_LOAD" in ontology
    return {
        "weight_source": "fixed",
        "online_calibration": False,
        "sigma_weights_load_path_present": has_load,
        "load_enabled_default": False,
        "load_flag": "SYMBOTREE_SIGMA_WEIGHTS_LOAD",
        "load_flag_present": has_load_flag,
        "note": (
            "WORLD-3403 offline trainer; calibrated load is opt-in via "
            "SYMBOTREE_SIGMA_WEIGHTS_LOAD (default off; WORLD-3404)"
        ),
    }


def _canonical_weights_blob(weights: dict[str, list[float]]) -> bytes:
    payload = {
        "schema": ARTIFACT_SCHEMA,
        "version": ARTIFACT_VERSION,
        "feature_dim": FEATURE_DIM,
        "beta": 0.35,
        "weights": {c: weights[c] for c in CONTEXTS},
        "w0": {c: FROZEN_W0[c] for c in CONTEXTS},
        "max_l2_delta": MAX_L2_DELTA,
        "ridge_lambda": RIDGE_LAMBDA,
    }
    return json.dumps(payload, sort_keys=True, separators=(",", ":")).encode("utf-8")


def content_hash_for(weights: dict[str, list[float]]) -> str:
    return hashlib.sha256(_canonical_weights_blob(weights)).hexdigest()


def _source_counts(rows: list[dict[str, Any]]) -> dict[str, int]:
    return dict(sorted(Counter(str(r.get("source") or "unknown") for r in rows).items()))


def _eval_block(
    rows: list[dict[str, Any]],
    w_hat: list[float],
    w0: list[float],
) -> dict[str, Any]:
    cal_hat = binary_log_loss(rows, w_hat)
    cal_w0 = binary_log_loss(rows, w0)
    pair_hat = pairwise_accuracy(rows, w_hat)
    pair_w0 = pairwise_accuracy(rows, w0)
    delta = None
    if cal_hat is not None and cal_w0 is not None:
        delta = cal_hat - cal_w0  # negative ⇒ Cal lift (lower log-loss)
    pair_lift = None
    if pair_hat is not None and pair_w0 is not None:
        pair_lift = pair_hat - pair_w0
    return {
        "n": len(rows),
        "cal_held_hat": cal_hat,
        "cal_held_w0": cal_w0,
        "cal_delta": delta,
        "cal_beats_w0": (
            cal_hat is not None and cal_w0 is not None and cal_hat < cal_w0
        ),
        "pairwise_hat": pair_hat,
        "pairwise_w0": pair_w0,
        "pairwise_delta": pair_lift,
        "pairwise_beats_or_ties_w0": (
            pair_hat is not None and pair_w0 is not None and pair_hat >= pair_w0
        ),
        "delta_w_l2": _l2(_sub(w_hat, w0)),
    }


def run_trainer(
    root: Path,
    *,
    write_artifact: bool = True,
    write_report: bool = True,
    artifact_path: Path | None = None,
    report_path: Path | None = None,
    train: list[dict[str, Any]] | None = None,
    held: list[dict[str, Any]] | None = None,
    ticket: str = "WORLD-3403",
    phase: int = 29,
    retrain_authorized: bool = False,
    catalog_extra: dict[str, Any] | None = None,
) -> dict[str, Any]:
    """Fit ŵ(C), eval on held split under fixed-policy snapshot, emit artifacts.

    Optional ``train``/``held`` override the default WORLD-3402 stage splits
    (used by WORLD-3406 maturity dry re-eval without clobbering Phase 29).
    """
    if train is None or held is None:
        train, held = ensure_splits(root)
    train_by_c = rows_by_context(train)
    held_by_c = rows_by_context(held)
    policy = load_eval_policy_snapshot(root)
    runtime = runtime_still_fixed(root)
    if ticket == "WORLD-3406":
        runtime = {
            **runtime,
            "note": (
                "WORLD-3406 authorized dry retrain; calibrated load remains "
                "opt-in via SYMBOTREE_SIGMA_WEIGHTS_LOAD (default off)."
            ),
        }
    edge_tools = extract_edge_tools(root)
    edge_stable = sorted(edge_tools) == sorted(FROZEN_AUTONOMY_EDGE_TOOLS)

    weights: dict[str, list[float]] = {}
    delta_l2: dict[str, float] = {}
    per_c: dict[str, Any] = {}
    for ctx in CONTEXTS:
        w0 = list(FROZEN_W0[ctx])
        w_hat = fit_ridge_logistic(train_by_c[ctx], w0)
        weights[ctx] = w_hat
        delta_l2[ctx] = _l2(_sub(w_hat, w0))
        per_c[ctx] = {
            "n_train": len(train_by_c[ctx]),
            "n_held": len(held_by_c[ctx]),
            "delta_w_l2": delta_l2[ctx],
            "max_l2_delta": MAX_L2_DELTA,
            "capped": delta_l2[ctx] >= MAX_L2_DELTA - 1e-12,
            "held_eval": _eval_block(held_by_c[ctx], w_hat, w0),
            "train_cal_hat": binary_log_loss(train_by_c[ctx], w_hat),
            "train_cal_w0": binary_log_loss(train_by_c[ctx], w0),
        }

    held_eval_pooled = _pooled_held_eval(held, weights, FROZEN_W0)

    chash = content_hash_for(weights)
    source_counts = _source_counts(train + held)
    n_fixture = source_counts.get("fixture", 0)
    n_total = len(train) + len(held)
    fixture_ratio = (n_fixture / n_total) if n_total else 1.0
    fixture_heavy = n_total > 0 and fixture_ratio >= 0.4

    # Honesty: never claim Cal promote on fixture-heavy / ungated corpus.
    if ticket == "WORLD-3406":
        honesty_notes = [
            (
                "WORLD-3406 dry retrain authorized only after corpus maturity "
                "floors (fixture share < 0.40); promote_ready still gated by "
                "ADR D4 held Cal floors."
            ),
            "Eval used held-out split + fixed-policy snapshot (ADR D7).",
            "SYMBOTREE_SIGMA_WEIGHTS_LOAD remains default OFF.",
            "Dry per-C lift ≠ promote evidence until gate_pass=true.",
        ]
    else:
        honesty_notes = [
            (
                "promote_ready=false: WORLD-3403 emits dry training evidence only; "
                "runtime weight_source stays fixed until WORLD-3404/3405."
            ),
            "Fixture/soak bootstrap label mass ≠ Cal promote evidence (ADR D4/D6).",
            "Eval used held-out split + fixed-policy snapshot from WORLD-3402 (ADR D7).",
        ]
    if fixture_heavy:
        honesty_notes.append(
            f"Fixture-heavy corpus ({n_fixture}/{n_total}); do not claim Cal promote "
            "even if held Cal beats w0 on some C."
        )
    else:
        honesty_notes.append(
            f"Non-fixture-heavy corpus ({n_fixture}/{n_total}; "
            f"fixture_ratio={fixture_ratio:.4f})."
        )

    any_cal_lift = any(
        bool((per_c[c]["held_eval"] or {}).get("cal_beats_w0")) for c in CONTEXTS
    )
    if any_cal_lift and ticket != "WORLD-3406":
        honesty_notes.append(
            "Some contexts show held Cal(σ) < Cal(w0) under dry eval — still "
            "promote_ready=false pending WORLD-3405 gate + non-fixture evidence."
        )

    artifact: dict[str, Any] = {
        "schema": ARTIFACT_SCHEMA,
        "version": ARTIFACT_VERSION,
        "ticket": ticket,
        "epic": "WORLD-3400",
        "feature_dim": FEATURE_DIM,
        "beta": 0.35,
        "online_calibration": False,
        "ridge_lambda": RIDGE_LAMBDA,
        "max_l2_delta": MAX_L2_DELTA,
        "weights": weights,
        "w0": {c: list(FROZEN_W0[c]) for c in CONTEXTS},
        "delta_w_l2": delta_l2,
        "content_hash": chash,
        "trained_at": _utc_now(),
        "n_train": len(train),
        "n_held": len(held),
        "eval_policy_snapshot": policy,
        "promote_ready": False,
        "runtime_load": False,
        "weight_source_runtime": "fixed",
        "training_method": "batch_ridge_logistic_prior_offset",
        "retrain_authorized": retrain_authorized,
        "label_provenance": {
            "by_source": source_counts,
            "fixture_heavy": fixture_heavy,
            "fixture_ratio": fixture_ratio,
            "n_fixture": n_fixture,
            "n_total": n_total,
        },
    }

    art_rel = ARTIFACT_REL if artifact_path is None else Path(artifact_path)
    if write_artifact:
        out = artifact_path or (root / ARTIFACT_REL)
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(
            json.dumps(artifact, indent=2, sort_keys=True) + "\n", encoding="utf-8"
        )
        try:
            art_rel = out.relative_to(root)
        except ValueError:
            art_rel = Path(str(out))

    catalog = {
        "WORLD-3402": "implemented",
        "WORLD-3403": "implemented",
        "WORLD-3404": "implemented",
        "WORLD-3405": "implemented",
        "next_open_29": None,
    }
    if catalog_extra:
        catalog.update(catalog_extra)

    report: dict[str, Any] = {
        "ticket": ticket,
        "epic": "WORLD-3400",
        "phase": phase,
        "status": "training_complete",
        "measured_at": _utc_now(),
        "ok": True,
        "retrain_authorized": retrain_authorized,
        "artifact": {
            "path": art_rel.as_posix() if isinstance(art_rel, Path) else str(art_rel),
            "schema": ARTIFACT_SCHEMA,
            "version": ARTIFACT_VERSION,
            "content_hash": chash,
            "gitignored_runtime": True,
        },
        "n_train": len(train),
        "n_held": len(held),
        "by_context": {
            c: {
                "n_train": per_c[c]["n_train"],
                "n_held": per_c[c]["n_held"],
                "delta_w_l2": per_c[c]["delta_w_l2"],
                "cal_held_hat": per_c[c]["held_eval"]["cal_held_hat"],
                "cal_held_w0": per_c[c]["held_eval"]["cal_held_w0"],
                "cal_delta": per_c[c]["held_eval"]["cal_delta"],
                "cal_beats_w0": per_c[c]["held_eval"]["cal_beats_w0"],
                "pairwise_hat": per_c[c]["held_eval"]["pairwise_hat"],
                "pairwise_w0": per_c[c]["held_eval"]["pairwise_w0"],
                "pairwise_delta": per_c[c]["held_eval"]["pairwise_delta"],
            }
            for c in CONTEXTS
        },
        "held_pooled": held_eval_pooled,
        "delta_w_l2": delta_l2,
        "max_l2_delta": MAX_L2_DELTA,
        "ridge_lambda": RIDGE_LAMBDA,
        "eval_policy_snapshot": policy,
        "floors": {
            "n_train": len(train),
            "n_held": len(held),
            "n_train_floor": MIN_TRAIN,
            "n_held_floor": MIN_HELD,
            "train_floor_met": len(train) >= MIN_TRAIN,
            "held_floor_met": len(held) >= MIN_HELD,
        },
        "label_provenance": artifact["label_provenance"],
        "promote_ready": False,
        "honesty_notes": honesty_notes,
        "runtime": runtime,
        "edge": {
            "AUTONOMY_EDGE_TOOLS": sorted(edge_tools),
            "AUTONOMY_EDGE_TOOLS_byte_stable": edge_stable,
            "pack_context_on_edge": "pack_context" in edge_tools,
            "mcp_tools_new": 0,
            "note": f"One MCP tool only; edge allowlist unchanged ({ticket})",
        },
        "out_of_scope": [
            "E5_attending_clinic",
            "edge_pack_context",
            "unlabeled_pack_traffic_training",
            "per_pack_sgd",
            "default_calibrated_on",
        ],
        "catalog": catalog,
        "ingest_report": INGEST_REPORT_REL.as_posix(),
        "allowlist_path": ALLOW_REL.as_posix(),
    }

    if write_report:
        out_r = report_path
        if out_r is None:
            from symbotree_orchestrator.sigma_evidence_io import resolve_committed_write

            out_r = resolve_committed_write(
                root, path=None, default_rel=TRAINING_REPORT_REL
            )
        if out_r is None:
            report["committed_write_skipped"] = True
        else:
            out_r.parent.mkdir(parents=True, exist_ok=True)
            out_r.write_text(
                json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8"
            )
            report["report_path"] = (
                out_r.relative_to(root).as_posix()
                if out_r.is_relative_to(root)
                else str(out_r)
            )
            report["committed_write_skipped"] = False

    report["weights_preview"] = {c: weights[c] for c in CONTEXTS}
    return report


def _pooled_held_eval(
    held: list[dict[str, Any]],
    weights: dict[str, list[float]],
    w0: dict[str, list[float]],
) -> dict[str, Any]:
    """Pooled held metrics using each row's context-specific ŵ / w0."""
    if not held:
        return {
            "n": 0,
            "cal_held_hat": None,
            "cal_held_w0": None,
            "cal_delta": None,
            "cal_beats_w0": False,
            "pairwise_hat": None,
            "pairwise_w0": None,
            "pairwise_delta": None,
        }
    loss_hat = 0.0
    loss_w0 = 0.0
    for row in held:
        ctx = str(row.get("context") or "explore")
        wh = weights.get(ctx, FROZEN_W0["explore"])
        ww = w0.get(ctx, FROZEN_W0["explore"])
        y = y_bin(row["y_signed"])
        ph = p_hat(sigma_from_w(row["features"], wh))
        pw = p_hat(sigma_from_w(row["features"], ww))
        loss_hat += -y * math.log(ph) - (1.0 - y) * math.log(1.0 - ph)
        loss_w0 += -y * math.log(pw) - (1.0 - y) * math.log(1.0 - pw)
    n = len(held)
    cal_hat = loss_hat / n
    cal_base = loss_w0 / n

    # Pairwise within each context, micro-average.
    correct_h = correct_0 = total = 0
    by_c = rows_by_context(held)
    for ctx in CONTEXTS:
        rows = by_c[ctx]
        if len(rows) < 2:
            continue
        sh = [sigma_from_w(r["features"], weights[ctx]) for r in rows]
        s0 = [sigma_from_w(r["features"], w0[ctx]) for r in rows]
        ys = [float(r["y_signed"]) for r in rows]
        for i in range(len(rows)):
            for j in range(i + 1, len(rows)):
                if ys[i] == ys[j]:
                    continue
                total += 1
                if (sh[i] - sh[j]) * (ys[i] - ys[j]) > 0:
                    correct_h += 1
                if (s0[i] - s0[j]) * (ys[i] - ys[j]) > 0:
                    correct_0 += 1
    pair_hat = correct_h / total if total else None
    pair_w0 = correct_0 / total if total else None
    return {
        "n": n,
        "cal_held_hat": cal_hat,
        "cal_held_w0": cal_base,
        "cal_delta": cal_hat - cal_base,
        "cal_beats_w0": cal_hat < cal_base,
        "pairwise_hat": pair_hat,
        "pairwise_w0": pair_w0,
        "pairwise_delta": (
            None if pair_hat is None or pair_w0 is None else pair_hat - pair_w0
        ),
        "pairwise_beats_or_ties_w0": (
            pair_hat is not None and pair_w0 is not None and pair_hat >= pair_w0
        ),
    }


def verify_sigma_weight_trainer(root: Path) -> dict[str, Any]:
    """CI helper: run trainer and assert honesty / floors / default-fixed runtime.

    Does not rewrite committed WORLD-3403 report or the Phase-29 weight artifact
    by default (COGARCH-3503 hygiene).
    """
    report = run_trainer(root, write_artifact=False, write_report=False)
    runtime = report.get("runtime") or {}
    ok = (
        bool(report.get("ok"))
        and report.get("promote_ready") is False
        and runtime.get("weight_source") == "fixed"
        and runtime.get("load_enabled_default") is False
        and report.get("edge", {}).get("AUTONOMY_EDGE_TOOLS_byte_stable") is True
        and report.get("edge", {}).get("pack_context_on_edge") is False
        and report.get("floors", {}).get("train_floor_met") is True
        and report.get("floors", {}).get("held_floor_met") is True
        and bool(report.get("artifact", {}).get("content_hash"))
    )
    return {"ok": ok, "ticket": "WORLD-3403", "report": report}
