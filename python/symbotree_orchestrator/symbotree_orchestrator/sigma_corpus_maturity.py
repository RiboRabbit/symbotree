"""WORLD-3406 — non-fixture Cal evidence maturity + dry re-eval (not E5).

Grows labeled outcomes beyond fixture-heavy Phase 29 corpus, authorizes one
offline retrain when fixture share < 0.40 and ADR count floors hold, then
re-runs WORLD-3405 Cal KPI gate logic against the new held evidence.

Does **not**:
* enable calibrated runtime weights by default
* set promote_ready=true unless ADR D4 floors pass on non-fixture-heavy held
* claim Cal promote from fixture-heavy WORLD-3403 alone
* open E5 / attending clinic
* widen AUTONOMY_EDGE_TOOLS / edge pack_context
* overwrite the frozen WORLD-3403 training report (Phase 29 authority echo)
"""

from __future__ import annotations

import json
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.sigma_cal_gate import (
    decide_promote,
    evaluate_cal_floors,
    evaluate_land_travel_floors,
    evaluate_sign_flip,
)
from symbotree_orchestrator.sigma_evidence_io import (
    resolve_committed_write,
    sigma_evidence_write_enabled,
)
from symbotree_orchestrator.sigma_outcome_ingest import (
    FEATURE_DIM,
    FIXED_POLICY_SNAPSHOT,
    FIXTURE_DIR_REL,
    FROZEN_AUTONOMY_EDGE_TOOLS,
    MIN_HELD,
    MIN_TRAIN,
    STAGE_DIR_REL,
    context_strata,
    dedupe_rows,
    extract_edge_tools,
    holdout_split,
    load_jsonl,
    normalize_outcome,
    run_ingest,
    validate_outcome,
    write_jsonl,
)
from symbotree_orchestrator.sigma_weight_load import (
    EXPECTED_CONTENT_HASH as HASH_3403,
)
from symbotree_orchestrator.sigma_weight_load import (
    LOAD_FLAG,
    OVERRIDE_ENV,
)
from symbotree_orchestrator.sigma_weight_trainer import (
    ARTIFACT_REL as ARTIFACT_V1_REL,
)
from symbotree_orchestrator.sigma_weight_trainer import (
    run_trainer,
)

TICKET = "WORLD-3406"
EPIC = "WORLD-3400"
PHASE = 30

#: ADR honesty: fixture share of train+held must be strictly below this.
FIXTURE_SHARE_MAX = 0.40

MATURITY_CORPUS_REL = FIXTURE_DIR_REL / "maturity-3406-corpus.jsonl"
CORPUS_EVIDENCE_REL = Path(
    "docs/project-files/14-world/WORLD-3406-corpus-maturity.json"
)
TRAINING_REPORT_REL = Path(
    "docs/project-files/14-world/WORLD-3406-training-report.json"
)
GATE_EVIDENCE_REL = Path(
    "docs/project-files/14-world/WORLD-3406-cal-kpi-gate-evidence.json"
)
#: Separate artifact so Phase 29 ``sigma-weights-v1.json`` / 3403 echo stay intact.
ARTIFACT_REL = Path(".symbotree/sigma-weights-maturity-v1.json")
REPORT_3403_REL = Path("docs/project-files/14-world/WORLD-3403-training-report.json")

STAGE_CORPUS = "corpus-maturity.jsonl"
STAGE_TRAIN = "split-train-maturity.jsonl"
STAGE_HELD = "split-held-maturity.jsonl"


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


def load_maturity_rows(root: Path) -> tuple[list[dict[str, Any]], list[str]]:
    """Load committed WORLD-3406 maturity JSONL (never source=fixture)."""
    path = root / MATURITY_CORPUS_REL
    if not path.is_file():
        return [], [f"missing:{MATURITY_CORPUS_REL.as_posix()}"]
    raw, errs = load_jsonl(path)
    rows: list[dict[str, Any]] = []
    for item in raw:
        row = normalize_outcome(item)
        if str(row.get("source")) == "fixture":
            errs.append(f"maturity_row_marked_fixture:{row.get('locus')}")
            continue
        issues = validate_outcome(row)
        if issues:
            errs.append(f"schema:{row.get('locus')}:{','.join(issues)}")
            continue
        rows.append(row)
    return rows, errs


def build_mature_corpus(
    root: Path,
    *,
    write_stage: bool = True,
    committed_sources_only: bool = False,
) -> dict[str, Any]:
    """Merge base 3402 ingest with maturity labels; stage maturity splits only.

    ``committed_sources_only`` (COGARCH-3522) forwards to ingest so offline
    retrain ignores ephemeral ``.symbotree/`` clinic/trail/live heal pollution.
    """
    # Base ingest restores Phase 29 splits; do not rewrite 3402 report here.
    base_report = run_ingest(
        root,
        write_stage=True,
        write_report=False,
        committed_sources_only=committed_sources_only,
    )
    stage = root / STAGE_DIR_REL
    base_path = stage / "corpus.jsonl"
    base_raw, base_err = load_jsonl(base_path)
    base_rows = [normalize_outcome(r) for r in base_raw]

    maturity_rows, mat_err = load_maturity_rows(root)
    schema_errors = list(base_err) + list(mat_err)

    merged = dedupe_rows(base_rows + maturity_rows)
    train, held = holdout_split(merged)
    strata = context_strata(train, held)

    by_source: dict[str, int] = {}
    for row in merged:
        src = str(row.get("source") or "unknown")
        by_source[src] = by_source.get(src, 0) + 1
    n_fixture = by_source.get("fixture", 0)
    n_total = len(merged)
    fixture_ratio = (n_fixture / n_total) if n_total else 1.0
    fixture_heavy = fixture_ratio >= FIXTURE_SHARE_MAX

    held_fixture = sum(1 for r in held if r.get("source") == "fixture")
    held_ratio = (held_fixture / len(held)) if held else 1.0
    held_fixture_heavy = held_ratio >= FIXTURE_SHARE_MAX

    floors_met = (
        len(train) >= MIN_TRAIN
        and len(held) >= MIN_HELD
        and not fixture_heavy
        and FEATURE_DIM == 10
    )

    written: list[str] = []
    if write_stage:
        stage.mkdir(parents=True, exist_ok=True)
        write_jsonl(stage / STAGE_CORPUS, merged)
        write_jsonl(stage / STAGE_TRAIN, train)
        write_jsonl(stage / STAGE_HELD, held)
        written = [
            (stage / STAGE_CORPUS).relative_to(root).as_posix(),
            (stage / STAGE_TRAIN).relative_to(root).as_posix(),
            (stage / STAGE_HELD).relative_to(root).as_posix(),
        ]

    return {
        "ticket": TICKET,
        "epic": EPIC,
        "phase": PHASE,
        "status": "corpus_maturity_complete",
        "measured_at": _utc_now(),
        "ok": len(schema_errors) == 0 and n_total > 0,
        "schema_errors": schema_errors[:20],
        "base_ingest_ok": bool(base_report.get("ok")),
        "base_n_total": int((base_report.get("counts") or {}).get("total") or len(base_rows)),
        "maturity_rows_loaded": len(maturity_rows),
        "maturity_corpus": MATURITY_CORPUS_REL.as_posix(),
        "counts": {
            "n_total": n_total,
            "n_train": len(train),
            "n_held": len(held),
            "n_fixture": n_fixture,
            "n_non_fixture": n_total - n_fixture,
            "by_source": dict(sorted(by_source.items())),
        },
        "fixture_ratio": fixture_ratio,
        "fixture_share_max": FIXTURE_SHARE_MAX,
        "fixture_heavy": fixture_heavy,
        "held_fixture_ratio": held_ratio,
        "held_fixture_heavy": held_fixture_heavy,
        "non_fixture_heavy": not fixture_heavy,
        "non_fixture_heavy_held": not held_fixture_heavy,
        "floors": {
            "n_train_floor": MIN_TRAIN,
            "n_held_floor": MIN_HELD,
            "n_train": len(train),
            "n_held": len(held),
            "train_floor_met": len(train) >= MIN_TRAIN,
            "held_floor_met": len(held) >= MIN_HELD,
            "fixture_share_met": not fixture_heavy,
            "floors_met": floors_met,
            "feature_dim": FEATURE_DIM,
            "context_strata": strata,
        },
        "holdout": {
            "strategy": "world_id_prefix:e1-held- (ADR D7); strata by context C",
            "held_world_ids": sorted(
                {str(r.get("world_id")) for r in held if r.get("world_id")}
            ),
        },
        "eval_policy_snapshot": FIXED_POLICY_SNAPSHOT,
        "stage": {"dir": STAGE_DIR_REL.as_posix(), "written": written},
        "train": train,
        "held": held,
    }


def authorize_dry_retrain(corpus: dict[str, Any]) -> dict[str, Any]:
    """Authorize one offline retrain only when corpus maturity floors pass."""
    floors = corpus.get("floors") if isinstance(corpus.get("floors"), dict) else {}
    authorized = bool(floors.get("floors_met")) and bool(corpus.get("ok"))
    reasons: list[str] = []
    if not corpus.get("ok"):
        reasons.append("corpus_build_not_ok")
    if not floors.get("train_floor_met"):
        reasons.append("n_train_below_floor")
    if not floors.get("held_floor_met"):
        reasons.append("n_held_below_floor")
    if corpus.get("fixture_heavy"):
        reasons.append("fixture_share_not_below_max")
    if floors.get("feature_dim") != FEATURE_DIM:
        reasons.append("feature_dim_freeze_broken")
    return {
        "retrain_authorized": authorized,
        "reasons_if_blocked": reasons,
        "fixture_ratio": corpus.get("fixture_ratio"),
        "n_train": floors.get("n_train"),
        "n_held": floors.get("n_held"),
    }


def run_authorized_retrain(
    root: Path,
    corpus: dict[str, Any],
    auth: dict[str, Any],
    *,
    write_docs: bool | None = None,
    report_path: Path | None = None,
    artifact_path: Path | None = None,
    write_artifact: bool | None = None,
) -> dict[str, Any] | None:
    """Run one dry retrain into WORLD-3406 report + optional maturity artifact.

    Docs report write is gated: pass ``report_path`` (tests → temp), or set
    ``SYMBOTREE_WRITE_SIGMA_EVIDENCE=1`` / ``write_docs=True`` for committed refresh.

    Maturity artifact write is also gated (COGARCH-3508/3517/3518): the calibrated
    pin at ``.symbotree/sigma-weights-maturity-v1.json`` must not be silently
    overwritten. Pass ``artifact_path`` (tests → temp) or set
    ``write_artifact=True`` explicitly for ops refresh; default is no write to
    the pinned maturity path.
    """
    if not auth.get("retrain_authorized"):
        return None
    train = corpus.get("train")
    held = corpus.get("held")
    if not isinstance(train, list) or not isinstance(held, list):
        return None
    catalog = load_catalog(root)
    t3406 = catalog.get(TICKET)
    if write_docs is None:
        write_docs = sigma_evidence_write_enabled()
    out_report = report_path
    if out_report is None and write_docs:
        out_report = root / TRAINING_REPORT_REL
    if write_artifact is None:
        # Only write an artifact when a non-default path is supplied (tmp/ops),
        # never clobber the calibrated maturity pin by default.
        write_artifact = artifact_path is not None
    out_artifact = artifact_path
    return run_trainer(
        root,
        write_artifact=write_artifact,
        write_report=out_report is not None,
        artifact_path=out_artifact,
        report_path=out_report,
        train=train,
        held=held,
        ticket=TICKET,
        phase=PHASE,
        retrain_authorized=True,
        catalog_extra={
            "WORLD-3406": t3406.status if t3406 else "implemented",
            "next_open_30": None,
            "E5": "closed",
            "content_hash_3403_echo": HASH_3403,
        },
    )


def _hash_echo_3406(root: Path, training: dict[str, Any] | None) -> dict[str, Any]:
    report_3403 = _load_json(root / REPORT_3403_REL)
    old_hash = (report_3403.get("artifact") or {}).get("content_hash") or HASH_3403
    new_hash = None
    if training:
        new_hash = (training.get("artifact") or {}).get("content_hash")
    art = _load_json(root / ARTIFACT_REL)
    art_hash = art.get("content_hash")
    return {
        "content_hash_3403": old_hash,
        "content_hash_3406": new_hash,
        "artifact_content_hash": art_hash,
        "content_hash_changed": bool(new_hash) and new_hash != old_hash,
        "content_hash_match_3406": bool(new_hash)
        and (art_hash is None or art_hash == new_hash),
        "retrain_authorized": bool(training and training.get("retrain_authorized")),
        "artifact_path": ARTIFACT_REL.as_posix(),
        "phase29_artifact_untouched_path": ARTIFACT_V1_REL.as_posix(),
        "expected_content_hash_3403_echo": HASH_3403,
    }


def build_gate_evidence(
    root: Path,
    *,
    corpus: dict[str, Any],
    auth: dict[str, Any],
    training: dict[str, Any] | None,
) -> dict[str, Any]:
    """Re-run WORLD-3405 Cal KPI gate logic against maturity held evidence."""
    hash_echo = _hash_echo_3406(root, training)
    land_travel = evaluate_land_travel_floors(root)
    sign_flip = evaluate_sign_flip(root)
    edge_tools = extract_edge_tools(root)
    edge_stable = sorted(edge_tools) == sorted(FROZEN_AUTONOMY_EDGE_TOOLS)
    edge = {
        "AUTONOMY_EDGE_TOOLS": sorted(edge_tools),
        "AUTONOMY_EDGE_TOOLS_byte_stable": edge_stable,
        "pack_context_on_edge": "pack_context" in edge_tools,
        "mcp_tools_new": 0,
        "note": "One MCP tool only; edge allowlist unchanged (WORLD-3406)",
    }

    if training is None:
        cal = {
            "n_train": (corpus.get("floors") or {}).get("n_train"),
            "n_held": (corpus.get("floors") or {}).get("n_held"),
            "n_train_floor": MIN_TRAIN,
            "n_held_floor": MIN_HELD,
            "train_floor_met": bool((corpus.get("floors") or {}).get("train_floor_met")),
            "held_floor_met": bool((corpus.get("floors") or {}).get("held_floor_met")),
            "primary": {
                "metric": "held_log_loss",
                "pass": False,
                "strictly_better_than_w0": False,
                "note": "retrain_not_authorized_or_skipped",
            },
            "secondary": {
                "metric": "pairwise_accuracy",
                "pass_for_promote": False,
                "tie": False,
                "strictly_better_than_w0": False,
                "note": "retrain_not_authorized_or_skipped",
            },
            "fixture_heavy": bool(corpus.get("fixture_heavy")),
            "n_fixture": (corpus.get("counts") or {}).get("n_fixture"),
            "n_total": (corpus.get("counts") or {}).get("n_total"),
            "by_source": (corpus.get("counts") or {}).get("by_source"),
            "non_fixture_heavy_held": bool(corpus.get("non_fixture_heavy_held")),
            "eval_policy_fixed": True,
            "eval_policy_snapshot": FIXED_POLICY_SNAPSHOT,
        }
        decision = {
            "gate_pass": False,
            "promote_ready": False,
            "fail_closed_reasons": [
                "retrain_not_authorized",
                *list(auth.get("reasons_if_blocked") or []),
            ],
        }
    else:
        cal = evaluate_cal_floors(training)
        # Strengthen held honesty: corpus + held must both be non-fixture-heavy.
        cal["fixture_heavy"] = bool(
            cal.get("fixture_heavy") or corpus.get("fixture_heavy")
        )
        cal["non_fixture_heavy_held"] = bool(
            (not cal["fixture_heavy"]) and corpus.get("non_fixture_heavy_held")
        )
        cal["fixture_ratio"] = corpus.get("fixture_ratio")
        cal["held_fixture_ratio"] = corpus.get("held_fixture_ratio")
        decision = decide_promote(cal, land_travel, sign_flip, edge, {
            "content_hash_match": bool(hash_echo.get("content_hash_match_3406")),
        })
        # Replace Phase-29-only hash reason with 3406 wording when present.
        reasons = []
        for r in decision["fail_closed_reasons"]:
            if r == "content_hash_mismatch_vs_3403_authority":
                reasons.append("content_hash_mismatch_vs_3406_training_report")
            else:
                reasons.append(r)
        decision["fail_closed_reasons"] = reasons
        decision["gate_pass"] = len(reasons) == 0
        decision["promote_ready"] = decision["gate_pass"]

    catalog = load_catalog(root)
    t3406 = catalog.get(TICKET)
    next_open_30 = catalog.next_open(30)
    e5 = catalog.get("WORLD-3500") or catalog.get("E5")

    promote_ready = bool(decision["promote_ready"])
    # Product DoD: even on gate_pass, load stays default-off (ops opt-in).
    load_enabled_default = False
    default_weight_source = "fixed"

    honesty_notes = [
        "WORLD-3406 grows non-fixture labels then optionally dry-retrains; Phase 29 stays closed.",
        f"content_hash_3403 echo={HASH_3403}",
        (
            f"content_hash_3406={hash_echo.get('content_hash_3406')}"
            if hash_echo.get("content_hash_3406")
            else "content_hash_3406=null (retrain not run)"
        ),
        f"{LOAD_FLAG} remains default OFF; default_weight_source=fixed.",
        "E5 attending clinic remains closed; open only after gate_pass on non-fixture-heavy held.",
        "Do not claim Cal promote from fixture-heavy WORLD-3403 alone.",
    ]
    if corpus.get("fixture_heavy"):
        honesty_notes.append(
            f"Fixture-heavy after maturity attempt "
            f"({corpus.get('counts', {}).get('n_fixture')}/"
            f"{corpus.get('counts', {}).get('n_total')})."
        )
    else:
        honesty_notes.append(
            f"Fixture ratio={corpus.get('fixture_ratio'):.4f} "
            f"(<{FIXTURE_SHARE_MAX}); held_fixture_ratio="
            f"{corpus.get('held_fixture_ratio'):.4f}."
        )
    if training and not (cal.get("primary") or {}).get("pass"):
        honesty_notes.append(
            "Pooled held Cal(σ) does not strictly beat w0 — gate_pass=false."
        )
    if training and (cal.get("secondary") or {}).get("tie"):
        honesty_notes.append("Pairwise = tie → no secondary lift / no promote.")
    if decision["gate_pass"]:
        honesty_notes.append(
            "gate_pass=true on non-fixture-heavy held evidence; promote_ready "
            "may stamp true for evidence only — load_enabled_default stays "
            "false (ops opt-in). Do not open E5 from this ticket alone."
        )

    evidence = {
        "ticket": TICKET,
        "epic": EPIC,
        "phase": PHASE,
        "status": "corpus_maturity_and_dry_reeval_complete",
        "measured_at": _utc_now(),
        "ok": True,
        "adr": "docs/project-files/14-world/WORLD-3401-e1-calibration-adr.md",
        "gate_pass": decision["gate_pass"],
        "promote_ready": promote_ready,
        "fail_closed_reasons": decision["fail_closed_reasons"],
        "default_weight_source": default_weight_source,
        "load_enabled_default": load_enabled_default,
        "load_flag": LOAD_FLAG,
        "override_env": OVERRIDE_ENV,
        "load_path_default_off": True,
        "fixture_ratio": corpus.get("fixture_ratio"),
        "held_fixture_ratio": corpus.get("held_fixture_ratio"),
        "corpus": {
            k: v
            for k, v in corpus.items()
            if k not in {"train", "held"}
        },
        "retrain": auth,
        "cal_floors": cal,
        "land_travel_floors": land_travel,
        "sign_flip": sign_flip,
        "artifact_authority": hash_echo,
        "training_report": TRAINING_REPORT_REL.as_posix() if training else None,
        "training_report_3403_echo": REPORT_3403_REL.as_posix(),
        "edge": edge,
        "honesty_notes": honesty_notes,
        "catalog": {
            "WORLD-3402": "implemented",
            "WORLD-3403": "implemented",
            "WORLD-3404": "implemented",
            "WORLD-3405": "implemented",
            "WORLD-3406": t3406.status if t3406 else "implemented",
            "next_open_29": None,
            "next_open_30": next_open_30.id if next_open_30 else None,
            "E5": "closed" if e5 is None or e5.status in {None, "parked", "closed"} else e5.status,
        },
        "out_of_scope": [
            "E5_attending_clinic",
            "edge_pack_context",
            "default_calibrated_on",
            "per_pack_sgd",
            "hot_reload_without_honesty_stamp",
            "widen_AUTONOMY_EDGE_TOOLS",
            "claim_promote_from_3403_fixture_heavy",
        ],
        "pack_context_session": {
            "preferred": True,
            "note": (
                "Prefer MCP pack_context for ontology.rs / world.rs; "
                "CLOUD-1608 local ok if private-plane session staging blocked."
            ),
        },
    }
    return evidence


def run_maturity_pipeline(
    root: Path,
    *,
    write_evidence: bool | None = None,
    evidence_dir: Path | None = None,
) -> dict[str, Any]:
    """End-to-end WORLD-3406: mature corpus → maybe dry retrain → re-gate.

    ``write_evidence`` defaults to ``SYMBOTREE_WRITE_SIGMA_EVIDENCE`` opt-in.
    Pass ``evidence_dir`` (tests → temp) to redirect corpus/gate/report JSON
    **and** the maturity artifact without touching the calibrated pin at
    ``.symbotree/sigma-weights-maturity-v1.json`` (COGARCH-3508/3517/3518).
    """
    if write_evidence is None:
        write_evidence = sigma_evidence_write_enabled() or evidence_dir is not None

    corpus = build_mature_corpus(root, write_stage=True)
    auth = authorize_dry_retrain(corpus)
    report_path = None
    artifact_path = None
    if evidence_dir is not None:
        report_path = evidence_dir / TRAINING_REPORT_REL.name
        artifact_path = evidence_dir / ARTIFACT_REL.name
    elif write_evidence:
        report_path = root / TRAINING_REPORT_REL
        # Still do not silently overwrite the calibrated maturity pin; ops
        # maturity refresh is a separate authorize ticket (not CI default).
        artifact_path = None
    training = run_authorized_retrain(
        root,
        corpus,
        auth,
        write_docs=report_path is not None,
        report_path=report_path,
        artifact_path=artifact_path,
        write_artifact=artifact_path is not None,
    )
    gate = build_gate_evidence(root, corpus=corpus, auth=auth, training=training)

    corpus_evidence = {
        k: v for k, v in corpus.items() if k not in {"train", "held"}
    }
    corpus_evidence["retrain"] = auth
    corpus_evidence["gate_pass"] = gate["gate_pass"]
    corpus_evidence["promote_ready"] = gate["promote_ready"]
    corpus_evidence["load_enabled_default"] = False
    corpus_evidence["default_weight_source"] = "fixed"
    corpus_evidence["content_hash_3403"] = HASH_3403
    corpus_evidence["content_hash_3406"] = (gate.get("artifact_authority") or {}).get(
        "content_hash_3406"
    )
    corpus_evidence["edge"] = gate["edge"]
    corpus_evidence["catalog"] = gate["catalog"]
    corpus_evidence["out_of_scope"] = gate["out_of_scope"]
    corpus_evidence["ticket"] = TICKET
    corpus_evidence["epic"] = EPIC
    corpus_evidence["phase"] = PHASE

    committed_write_skipped = False
    if write_evidence:
        targets: list[tuple[Path, dict[str, Any]]] = []
        if evidence_dir is not None:
            targets = [
                (evidence_dir / CORPUS_EVIDENCE_REL.name, corpus_evidence),
                (evidence_dir / GATE_EVIDENCE_REL.name, gate),
            ]
        else:
            for rel, payload in (
                (CORPUS_EVIDENCE_REL, corpus_evidence),
                (GATE_EVIDENCE_REL, gate),
            ):
                out = resolve_committed_write(root, path=None, default_rel=rel)
                if out is None:
                    committed_write_skipped = True
                    continue
                targets.append((out, payload))
        for path, payload in targets:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(
                json.dumps(payload, indent=2, sort_keys=True) + "\n",
                encoding="utf-8",
            )
        if evidence_dir is not None:
            gate["corpus_evidence_path"] = str(evidence_dir / CORPUS_EVIDENCE_REL.name)
            gate["evidence_path"] = str(evidence_dir / GATE_EVIDENCE_REL.name)
        elif not committed_write_skipped:
            gate["corpus_evidence_path"] = CORPUS_EVIDENCE_REL.as_posix()
            gate["evidence_path"] = GATE_EVIDENCE_REL.as_posix()
        if training and report_path is not None:
            gate["training_report_path"] = (
                report_path.relative_to(root).as_posix()
                if report_path.is_relative_to(root)
                else str(report_path)
            )
    else:
        committed_write_skipped = True

    return {
        "ok": True,
        "ticket": TICKET,
        "committed_write_skipped": committed_write_skipped,
        "corpus": corpus_evidence,
        "retrain": auth,
        "training": (
            {
                "ok": training.get("ok"),
                "content_hash": (training.get("artifact") or {}).get("content_hash"),
                "report_path": training.get("report_path"),
                "n_train": training.get("n_train"),
                "n_held": training.get("n_held"),
                "held_pooled": training.get("held_pooled"),
                "promote_ready": training.get("promote_ready"),
                "runtime": training.get("runtime"),
                "label_provenance": training.get("label_provenance"),
                "retrain_authorized": training.get("retrain_authorized"),
                "ticket": training.get("ticket"),
            }
            if training
            else None
        ),
        "gate": gate,
    }


def verify_sigma_corpus_maturity(root: Path) -> dict[str, Any]:
    """CI helper: run pipeline and assert fail-closed honesty invariants.

    Does **not** rewrite committed WORLD-3406 docs by default (COGARCH-3503).
    """
    result = run_maturity_pipeline(root, write_evidence=False)
    gate = result["gate"]
    corpus = result["corpus"]
    ok = (
        bool(result.get("ok"))
        and gate.get("load_enabled_default") is False
        and gate.get("default_weight_source") == "fixed"
        and gate.get("edge", {}).get("mcp_tools_new") == 0
        and gate.get("edge", {}).get("pack_context_on_edge") is False
        and gate.get("catalog", {}).get("next_open_29") is None
        and gate.get("catalog", {}).get("E5") == "closed"
        and float(corpus.get("fixture_ratio") or 1.0) < FIXTURE_SHARE_MAX
        # Promote only if gate_pass; never default-on load.
        and (
            (gate.get("gate_pass") is True and gate.get("promote_ready") is True)
            or (gate.get("gate_pass") is False and gate.get("promote_ready") is False)
        )
    )
    return {"ok": ok, "ticket": TICKET, "result": result}
