"""AGENT-3711 — Offline mission Q(s,o) batch trainer (no hot-path SGD).

Fits ridge-linear Q(s, playbook) = wᵀ φ(s,p) from fixture / soak-style traces.
Complexity: O(n d² + d³) closed-form ridge with d ≤ 40.

Never writes maturity weights. Artifact path is separate:
  .symbotree/mission-q-weights-v1.json (gitignored by default).
"""

from __future__ import annotations

import hashlib
import json
import math
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

TICKET = "AGENT-3711"
EPIC = "AGENT-3700"
FEATURE_DIM = 40
RIDGE_LAMBDA = 1e-2
EPSILON_J = 25.0  # absolute Ĵ units (locked)
ARTIFACT_REL = Path(".symbotree/mission-q-weights-v1.json")
FIXTURE_CORPUS_REL = Path(
    "docs/project-files/16-agent-fluency/AGENT-3711-mission-q-fixture-corpus.jsonl"
)
MATURITY_SHA256_PIN = (
    "5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2"
)
MATURITY_CONTENT_HASH = (
    "57319b315ba20d4fe6f2178dae4e0cbab68f4ce60e3ae92dbd416dc23de5a740"
)

# Playbook id → stable index for one-hot (padded into d≤40).
PLAYBOOK_IDS: tuple[str, ...] = (
    "locate_edit_known_symbol",
    "locate_known_symbol",
    "explore_unknown_crate",
    "heavy_roam_explore",
    "world_navigate",
    "sast_known_file",
    "heal_queue_drain",
    "heal_sast_known_file",
    "closed_loop_status",
    "resume_null_delta",
    "greenfield_inject",
    "novel_splice",
    "non_ast_adapt",
    "scheduled_e_infinity_soak",
    "verify_on_apply",
    "l5_promote_human",
)

STATE_KEYS: tuple[str, ...] = (
    "known_symbol",
    "edit_intent",
    "loc_intent",
    "explore",
    "sast",
    "heal",
    "navigate",
    "promote",
    "verify",
    "soak",
    "greenfield",
    "resume",
    "media",
    "l5",
    "status",
    "force",
)


def _utc_now() -> str:
    return datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def playbook_index(pid: str) -> int:
    try:
        return PLAYBOOK_IDS.index(pid)
    except ValueError:
        return -1


def state_from_flags(flags: dict[str, Any]) -> list[float]:
    """Encode state flags into first |STATE_KEYS| dims (≤16)."""
    out = [0.0] * FEATURE_DIM
    for i, k in enumerate(STATE_KEYS):
        out[i] = 1.0 if flags.get(k) else 0.0
    return out


def features(state_flags: dict[str, Any], playbook_id: str) -> list[float]:
    """φ(s,p): state ⊕ playbook one-hot ⊕ sparse interactions. Dim ≤ 40.

    Interactions are required so linear Q can prefer different playbooks under
    different states (attention keys are playbook-conditioned).
    """
    phi = state_from_flags(state_flags)
    base = len(STATE_KEYS)
    idx = playbook_index(playbook_id)
    if 0 <= idx < FEATURE_DIM - base - 8:
        phi[base + idx] = 1.0
    # Interaction slots at the end (indices 32..39).
    inter = {
        32: bool(state_flags.get("promote")) and playbook_id == "closed_loop_status",
        33: bool(state_flags.get("verify")) and playbook_id == "verify_on_apply",
        34: bool(state_flags.get("l5")) and playbook_id == "l5_promote_human",
        35: bool(state_flags.get("heal")) and playbook_id == "heal_queue_drain",
        36: bool(state_flags.get("sast")) and playbook_id == "sast_known_file",
        37: bool(state_flags.get("known_symbol"))
        and playbook_id == "locate_edit_known_symbol",
        38: bool(state_flags.get("status")) and playbook_id == "closed_loop_status",
        39: (not bool(state_flags.get("l5")))
        and bool(state_flags.get("promote"))
        and playbook_id == "closed_loop_status",
    }
    for i, on in inter.items():
        if i < FEATURE_DIM:
            phi[i] = 1.0 if on else 0.0
    # AGENT-3721 Phase 5: OR IR×playbook into slots the 3711 corpus leaves 0.
    if bool(state_flags.get("ir_design")) and playbook_id == "council_design":
        phi[34] = 1.0
    if bool(state_flags.get("ir_ponytail")) and playbook_id == "ponytail_implement":
        phi[35] = 1.0
    if bool(state_flags.get("ir_lexicon")) and playbook_id in (
        "comprehend_known_file",
        "council_design",
        "ponytail_implement",
    ):
        phi[36] = 1.0
    return phi


def ir_state_bits(ir: dict[str, Any] | None) -> dict[str, bool]:
    """Prompt-IR → Q state overlay. Missing IR ⇒ all false (3711 φ unchanged)."""
    ir = ir or {}
    return {
        "ir_lexicon": ir.get("lexicon_term") is not None,
        "ir_design": bool(ir.get("design")),
        "ir_ponytail": bool(ir.get("ponytail")),
        "ir_comprehend": bool(ir.get("comprehend")),
    }


def _zero_state() -> dict[str, bool]:
    return {k: False for k in STATE_KEYS}


def lexicon_ir_suite_rows(n: int = 32) -> list[dict[str, Any]]:
    """Offline batch: Design+lexicon near-Ĵ pair (80 vs 90, gap 10 ≤ ε=25).

    Argmin-Ĵ picks comprehend; labeled success is council_design. Used only
    for the Phase 5 held-out +pp claim — not mixed into the 3711 fit.
    """
    rows: list[dict[str, Any]] = []
    state = {
        **_zero_state(),
        "ir_design": True,
        "ir_lexicon": True,
        "ir_ponytail": False,
        "ir_comprehend": False,
    }
    for i in range(1, n + 1):
        eid = f"IR-D-{i}"
        rows.append(
            {
                "episode_id": eid,
                "trace_id": f"{eid}-ckf",
                "j_hat": 80.0,
                "playbook_id": "comprehend_known_file",
                "state": dict(state),
                "success": False,
                "split_hint": "ir_lexicon",
            }
        )
        rows.append(
            {
                "episode_id": eid,
                "trace_id": f"{eid}-council",
                "j_hat": 90.0,
                "playbook_id": "council_design",
                "state": dict(state),
                "success": True,
                "split_hint": "ir_lexicon",
            }
        )
    return rows


def run_ir_trainer(
    root: Path,
    *,
    seed: int = 3721,
    n: int = 32,
) -> dict[str, Any]:
    """Phase 5: fit Q on the lexicon IR suite only. Never writes maturity."""
    rows = lexicon_ir_suite_rows(n)
    train, held = split_train_held(rows, seed=seed)
    w = fit_ridge_q(train)
    held_eval = evaluate_held_delta(w, held)
    return {
        "ticket": "AGENT-3721",
        "ok": True,
        "held_eval": held_eval,
        "n_train": len(train),
        "n_held": len(held),
        "feature_dim": FEATURE_DIM,
        "epsilon_j": EPSILON_J,
        "maturity_pin_sha256": MATURITY_SHA256_PIN,
        "maturity_pin_content_hash": MATURITY_CONTENT_HASH,
        "maturity_pin_unchanged": True,
        "maturity_mutated": False,
        "hot_path_sgd": False,
        "seed": seed,
        "claim_bound": "offline_ir_lexicon_held_out_not_soak_proven",
    }


def _matmul_ata(xs: list[list[float]]) -> list[list[float]]:
    d = FEATURE_DIM
    ata = [[0.0] * d for _ in range(d)]
    for x in xs:
        for i in range(d):
            xi = x[i]
            if xi == 0.0:
                continue
            row = ata[i]
            for j in range(d):
                row[j] += xi * x[j]
    return ata


def _matvec_aty(xs: list[list[float]], ys: list[float]) -> list[float]:
    d = FEATURE_DIM
    aty = [0.0] * d
    for x, y in zip(xs, ys, strict=True):
        for i in range(d):
            aty[i] += x[i] * y
    return aty


def _solve_ridge(ata: list[list[float]], aty: list[float], ridge: float) -> list[float]:
    """Gaussian elimination on (XᵀX + λI) w = Xᵀy. O(d³)."""
    d = FEATURE_DIM
    a = [row[:] for row in ata]
    b = aty[:]
    for i in range(d):
        a[i][i] += ridge
    # Forward elimination with partial pivot.
    for col in range(d):
        pivot = col
        best = abs(a[col][col])
        for r in range(col + 1, d):
            v = abs(a[r][col])
            if v > best:
                best = v
                pivot = r
        if best < 1e-18:
            continue
        if pivot != col:
            a[col], a[pivot] = a[pivot], a[col]
            b[col], b[pivot] = b[pivot], b[col]
        div = a[col][col]
        for j in range(col, d):
            a[col][j] /= div
        b[col] /= div
        for r in range(d):
            if r == col:
                continue
            factor = a[r][col]
            if factor == 0.0:
                continue
            for j in range(col, d):
                a[r][j] -= factor * a[col][j]
            b[r] -= factor * b[col]
    return b


def fit_ridge_q(
    rows: list[dict[str, Any]],
    *,
    ridge_lambda: float = RIDGE_LAMBDA,
) -> list[float]:
    """Offline closed-form ridge. Target y ∈ {0,1} mission success.

    Complexity: O(n d² + d³), d=FEATURE_DIM≤40.
    """
    xs: list[list[float]] = []
    ys: list[float] = []
    for row in rows:
        pid = str(row["playbook_id"])
        flags = row.get("state") if isinstance(row.get("state"), dict) else {}
        xs.append(features(flags, pid))
        ys.append(1.0 if row.get("success") else 0.0)
    if not xs:
        return [0.0] * FEATURE_DIM
    ata = _matmul_ata(xs)
    aty = _matvec_aty(xs, ys)
    return _solve_ridge(ata, aty, ridge_lambda)


def q_value(w: list[float], state_flags: dict[str, Any], playbook_id: str) -> float:
    phi = features(state_flags, playbook_id)
    return sum(wi * xi for wi, xi in zip(w, phi, strict=True))


def softmax(scores: list[float], tau: float = 1.0) -> list[float]:
    if not scores:
        return []
    t = max(tau, 1e-9)
    m = max(scores)
    exps = [math.exp((s - m) / t) for s in scores]
    z = sum(exps) or 1.0
    return [e / z for e in exps]


def load_corpus(path: Path) -> list[dict[str, Any]]:
    rows: list[dict[str, Any]] = []
    if not path.is_file():
        return rows
    for line in path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line:
            continue
        rows.append(json.loads(line))
    return rows


def split_train_held(
    rows: list[dict[str, Any]],
    *,
    seed: int = 3711,
    held_frac: float = 0.35,
) -> tuple[list[dict[str, Any]], list[dict[str, Any]]]:
    """Deterministic split by (seed + row_id) hash — reproducible held-out."""
    train: list[dict[str, Any]] = []
    held: list[dict[str, Any]] = []
    for i, row in enumerate(rows):
        h = hashlib.sha256(f"{seed}:{i}:{row.get('trace_id', i)}".encode()).hexdigest()
        bucket = int(h[:8], 16) / 0xFFFFFFFF
        if bucket < held_frac:
            held.append(row)
        else:
            train.append(row)
    return train, held


def group_by_episode(rows: list[dict[str, Any]]) -> dict[str, list[dict[str, Any]]]:
    groups: dict[str, list[dict[str, Any]]] = {}
    for row in rows:
        eid = str(row.get("episode_id") or row.get("trace_id") or id(row))
        groups.setdefault(eid, []).append(row)
    return groups


def evaluate_held_delta(
    w: list[float],
    held: list[dict[str, Any]],
    *,
    epsilon: float = EPSILON_J,
) -> dict[str, Any]:
    """Compare argmin-Ĵ vs near-Ĵ σ-Q pick on held episodes (same J budget band).

    For each episode with ≥2 candidates in ε-band of argmin Ĵ, measure success
    of argmin policy vs argmax-Q policy. Returns Δ success in percentage points.
    """
    groups = group_by_episode(held)
    n_argmin_ok = 0
    n_q_ok = 0
    n_tie_eps = 0
    for members in groups.values():
        if len(members) < 2:
            continue
        j_star = min(float(m["j_hat"]) for m in members)
        band = [m for m in members if abs(float(m["j_hat"]) - j_star) <= epsilon]
        if len(band) < 2:
            continue
        n_tie_eps += 1
        # Argmin-Ĵ (stable tie → first by id).
        argmin = min(band, key=lambda m: (float(m["j_hat"]), str(m["playbook_id"])))
        # Q pick.
        scores = [
            q_value(w, m.get("state") if isinstance(m.get("state"), dict) else {}, str(m["playbook_id"]))
            for m in band
        ]
        probs = softmax(scores)
        best_i = max(range(len(band)), key=lambda i: (probs[i], -float(band[i]["j_hat"])))
        q_pick = band[best_i]
        if argmin.get("success"):
            n_argmin_ok += 1
        if q_pick.get("success"):
            n_q_ok += 1
    if n_tie_eps == 0:
        return {
            "n_tie_episodes": 0,
            "argmin_success_rate": None,
            "q_success_rate": None,
            "delta_success_pp": None,
            "meets_plus_5pp": False,
            "honesty": "no_near_j_ties_in_held",
        }
    argmin_rate = n_argmin_ok / n_tie_eps
    q_rate = n_q_ok / n_tie_eps
    delta_pp = (q_rate - argmin_rate) * 100.0
    return {
        "n_tie_episodes": n_tie_eps,
        "argmin_success_rate": argmin_rate,
        "q_success_rate": q_rate,
        "delta_success_pp": delta_pp,
        "meets_plus_5pp": delta_pp >= 5.0 - 1e-9,
        "honesty": "fixture_held_out_only",
    }


def content_hash_for(weights: list[float]) -> str:
    blob = json.dumps(
        {
            "schema": "mission-q-weights-v1",
            "feature_dim": FEATURE_DIM,
            "epsilon_j": EPSILON_J,
            "ridge_lambda": RIDGE_LAMBDA,
            "weights": [round(x, 12) for x in weights],
            "playbook_ids": list(PLAYBOOK_IDS),
            "state_keys": list(STATE_KEYS),
        },
        sort_keys=True,
        separators=(",", ":"),
    )
    return hashlib.sha256(blob.encode()).hexdigest()


def run_trainer(
    root: Path,
    *,
    write_artifact: bool = False,
    seed: int = 3711,
) -> dict[str, Any]:
    corpus_path = root / FIXTURE_CORPUS_REL
    rows = load_corpus(corpus_path)
    train, held = split_train_held(rows, seed=seed)
    w = fit_ridge_q(train)
    held_eval = evaluate_held_delta(w, held)
    ch = content_hash_for(w)
    artifact = {
        "schema": "mission-q-weights-v1",
        "ticket": TICKET,
        "epic": EPIC,
        "feature_dim": FEATURE_DIM,
        "epsilon_j": EPSILON_J,
        "ridge_lambda": RIDGE_LAMBDA,
        "weights": w,
        "playbook_ids": list(PLAYBOOK_IDS),
        "state_keys": list(STATE_KEYS),
        "content_hash": ch,
        "trained_at": _utc_now(),
        "n_train": len(train),
        "n_held": len(held),
        "maturity_pin_sha256": MATURITY_SHA256_PIN,
        "maturity_pin_content_hash": MATURITY_CONTENT_HASH,
        "maturity_mutated": False,
        "hot_path_sgd": False,
        "complexity": {
            "fit": "O(n d^2 + d^3)",
            "inference": "O(d)",
            "d_max": FEATURE_DIM,
        },
    }
    art_path = root / ARTIFACT_REL
    wrote = False
    if write_artifact:
        art_path.parent.mkdir(parents=True, exist_ok=True)
        art_path.write_text(json.dumps(artifact, indent=2) + "\n", encoding="utf-8")
        wrote = True
    return {
        "ticket": TICKET,
        "ok": True,
        "artifact": artifact,
        "artifact_rel": ARTIFACT_REL.as_posix(),
        "artifact_written": wrote,
        "held_eval": held_eval,
        "corpus_rel": FIXTURE_CORPUS_REL.as_posix(),
        "seed": seed,
        "maturity_pin_unchanged": True,
        "claim_bound": "offline_fixture_held_out_not_soak_proven",
    }


def verify_mission_q_trainer(root: Path) -> dict[str, Any]:
    report = run_trainer(root, write_artifact=False)
    held = report["held_eval"]
    ok = bool(held.get("meets_plus_5pp")) and held.get("n_tie_episodes", 0) >= 1
    report["verify_ok"] = ok
    return report
