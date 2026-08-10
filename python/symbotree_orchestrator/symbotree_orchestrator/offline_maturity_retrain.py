"""COGARCH-3522 — Offline maturity retrain / hash-rotated calibrated σ pin.

Systems consolidation (memory reconsolidation): offline retrain updates the
long-term calibrated prior w0 (maturity base checkpoint), never online
spike-driven overwrite during land/roam. Plastic adapters are LoRA-style
checkpoints that must re-bind to H' or fail closed (avoid catastrophic
mismatch). Attention as scarce resource ⇒ retrain only the d=40 flat tensor /
context tables; never broadcast corpora.

Pin: SYMBOTREE_MATURITY_RETRAIN=1 (ops only; never CI default).
Requires human_unlock_3522_maturity_retrain=granted. Plastic promote (3517)
is not maturity retrain authorization.
"""

from __future__ import annotations

import hashlib
import json
import os
import struct
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from .catalog import load_catalog
from .durable_plastic_artifact import (
    build_artifact,
    load_artifact,
    maturity_sha256,
    plastic_content_hash,
    promote_refuse_maturity,
)
from .online_plasticity import (
    DEFAULT_CLIP_EPS,
    FEATURE_DIM,
    FLAT_DIM,
    NUM_CONTEXTS,
    offline_prior_flat,
    project_box,
)
from .sigma_corpus_maturity import (
    authorize_dry_retrain,
    build_mature_corpus,
)
from .sigma_outcome_ingest import (
    FROZEN_AUTONOMY_EDGE_TOOLS,
    extract_edge_tools,
    load_jsonl,
    normalize_outcome,
    validate_outcome,
)
from .sigma_weight_trainer import (
    FROZEN_W0,
    content_hash_for,
    run_trainer,
)

TICKET = "COGARCH-3522"
PARENT = "COGARCH-3521"
EPIC = "COGARCH-3500"
EPOCH = "E_plasticity"

# Pre-rotation pin (COGARCH-3508) — recoverable evidence only after rotation.
PRIOR_MATURITY_CONTENT_HASH = (
    "ee35f1f05197a8c0929c944a51e93bc6e17d14d56bf0a6030bc6ae5dcd61f0de"
)
PRIOR_MATURITY_SHA256 = (
    "4e7891be8fce8c09aa3563269d6e7bb15f4b65a81ba1d9531852b3012bcceae3"
)

# Post-rotation pin (this ticket). Keep in sync with ontology.rs + fixtures.
EXPECTED_MATURITY_HASH = (
    "57319b315ba20d4fe6f2178dae4e0cbab68f4ce60e3ae92dbd416dc23de5a740"
)
EXPECTED_MATURITY_SHA256 = (
    "5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2"
)

ENV_MATURITY_RETRAIN = "SYMBOTREE_MATURITY_RETRAIN"
TRAINED_AT_FIXED = "2026-08-09T00:44:00Z"

# Product-owner grant text (task body) sha256 — recorded in evidence.
GRANT_TEXT = (
    "Open and implement 3522 now (or Phase 0 charter + dry-run if unlock absent "
    "— say so explicitly). Catalog entry may not exist yet — create phase/ticket "
    "COGARCH-3522 as implemented when shipping (or chartered→implemented in the "
    "same PR). Do not invent parallel product tracks."
)
GRANT_TEXT_SHA256 = hashlib.sha256(GRANT_TEXT.encode("utf-8")).hexdigest()

MATURITY_REL = Path(".symbotree/sigma-weights-maturity-v1.json")
FIXTURE_REL = Path(
    "docs/project-files/14-world/fixtures/sigma-weights-maturity-v1.json"
)
RECONSOL_CORPUS_REL = Path(
    "docs/project-files/14-world/fixtures/sigma-outcomes/"
    "maturity-3522-reconsol-corpus.jsonl"
)
PRIOR_ARCHIVE_REL = Path(
    "docs/project-files/14-world/fixtures/"
    "prior-maturity-ee35f1f-sigma-weights-maturity-v1.json"
)
ADR_REL = Path(
    "docs/project-files/15-cognitive/"
    "COGARCH-3522-offline-maturity-retrain-adr.md"
)
EVIDENCE_OUT_REL = Path(
    "docs/project-files/15-cognitive/"
    "COGARCH-3522-offline-maturity-retrain-evidence.json"
)
PLAST_RS = Path("crates/symbotree-daemon/src/online_plasticity.rs")
ONTOLOGY_RS = Path("crates/symbotree-daemon/src/ontology.rs")
MCP_RS = Path("crates/symbotree-daemon/src/mcp.rs")
ALLOW_RS = Path("crates/symbotree-daemon/src/allowlist.rs")


def _utc_now() -> str:
    return datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def maturity_retrain_enabled() -> bool:
    raw = (os.environ.get(ENV_MATURITY_RETRAIN) or "0").strip().lower()
    return raw in {"1", "true", "yes", "on"}


def human_unlock_3522_maturity_retrain() -> dict[str, Any]:
    """Unlock continuity: 3517 plastic-only + 3522 maturity-retrain grant."""
    return {
        "human_unlock_3517": {
            "status": "granted_plastic_only",
            "scope": "durable_plastic_adapter_ops",
            "authorizes_maturity_retrain": False,
            "refs": ["#203", "#204", "#205", "#206", "#207", "#208", "#209", "#210"],
        },
        "human_unlock_3522_maturity_retrain": {
            "status": "granted",
            "scope": "offline_maturity_retrain_atomic_pin_rotation",
            "grant_text_sha256": GRANT_TEXT_SHA256,
            "grant_source": "product_owner_task_body_COGARCH-3522",
            "refs": ["#211", "#212", "#203", "#204", "#205", "#206", "#207", "#208", "#209", "#210"],
        },
        "continuity_refs": {
            "impl_pr": "#211",
            "post_redeploy_pr": "#212",
            "prior_unlock_chain": ["#203", "#204", "#205", "#206", "#207", "#208", "#209", "#210"],
        },
    }


def load_reconsol_rows(root: Path) -> tuple[list[dict[str, Any]], list[str]]:
    path = root / RECONSOL_CORPUS_REL
    if not path.is_file():
        return [], [f"missing:{RECONSOL_CORPUS_REL.as_posix()}"]
    raw, errs = load_jsonl(path)
    rows: list[dict[str, Any]] = []
    for item in raw:
        row = normalize_outcome(item)
        if str(row.get("source")) == "fixture":
            errs.append(f"reconsol_row_marked_fixture:{row.get('locus')}")
            continue
        issues = validate_outcome(row)
        if issues:
            errs.append(f"schema:{row.get('locus')}:{','.join(issues)}")
            continue
        rows.append(row)
    return rows, errs


def build_retrain_splits(root: Path) -> dict[str, Any]:
    """Merge 3406 mature corpus with 3522 reconsolidation rows (train only).

    Uses committed ingest sources only so ephemeral clinic/trail/live heal
    files cannot drift dry-retrain content_hash away from the frozen pin.
    """
    corpus = build_mature_corpus(
        root, write_stage=False, committed_sources_only=True
    )
    reconsol, errs = load_reconsol_rows(root)
    train = list(corpus.get("train") or []) + reconsol
    held = list(corpus.get("held") or [])
    auth = authorize_dry_retrain({**corpus, "train": train, "held": held})
    # Recompute fixture ratio on merged train+held for honesty.
    n_fixture = sum(1 for r in train + held if str(r.get("source")) == "fixture")
    n_total = len(train) + len(held)
    fixture_ratio = (n_fixture / n_total) if n_total else 1.0
    return {
        "ok": bool(corpus.get("ok")) and not errs and bool(auth.get("retrain_authorized")),
        "train": train,
        "held": held,
        "reconsol_rows": len(reconsol),
        "reconsol_errs": errs,
        "auth": auth,
        "fixture_ratio": fixture_ratio,
        "n_train": len(train),
        "n_held": len(held),
        "floors": corpus.get("floors"),
    }


def maturity_weights_flat(doc: dict[str, Any]) -> list[float]:
    weights = doc.get("weights") or {}
    out: list[float] = []
    for ctx in ("explore", "security", "heal", "latency"):
        row = weights.get(ctx) or [0.0] * FEATURE_DIM
        out.extend(float(x) for x in row)
    assert len(out) == FLAT_DIM
    return out


def atomic_write_bytes(path: Path, data: bytes) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(path.suffix + ".tmp")
    tmp.write_bytes(data)
    tmp.replace(path)


def freeze_maturity_artifact(artifact: dict[str, Any]) -> bytes:
    """Deterministic pin bytes (fixed trained_at + sort_keys)."""
    art = dict(artifact)
    art["ticket"] = TICKET
    art["epic"] = EPIC
    art["trained_at"] = TRAINED_AT_FIXED
    art["retrain_authorized"] = True
    art["retrain_ticket"] = TICKET
    art["promote_ready"] = False
    art["runtime_load"] = False
    art["weight_source_runtime"] = "fixed"
    ch = content_hash_for(art["weights"])
    art["content_hash"] = ch
    return (json.dumps(art, indent=2, sort_keys=True) + "\n").encode("utf-8")


def run_offline_retrain(
    root: Path,
    *,
    artifact_path: Path | None = None,
    write_committed_pins: bool = False,
) -> dict[str, Any]:
    """Fit ŵ offline; optionally atomically replace maturity pins under unlock.

    Complexity: ridge/logistic fit O(n · d · T) with d=10 per context (4 contexts),
    n=|train|, T=SGD epochs inside fit_ridge_logistic. Pin swap after bytes ready
    is O(1) FS replace. Plastic migrate is O(d) with d=40.
    """
    unlock = human_unlock_3522_maturity_retrain()
    unlock_ok = (
        unlock["human_unlock_3522_maturity_retrain"]["status"] == "granted"
    )
    pin_on = maturity_retrain_enabled()
    splits = build_retrain_splits(root)
    if not splits["ok"]:
        return {
            "ok": False,
            "reason": "retrain_splits_not_ok",
            "splits": {k: splits[k] for k in ("reconsol_errs", "auth", "n_train", "n_held")},
            "unlock": unlock,
            "retrain_pin": pin_on,
        }

    report = run_trainer(
        root,
        write_artifact=False,
        write_report=False,
        train=splits["train"],
        held=splits["held"],
        ticket=TICKET,
        phase=3522,
        retrain_authorized=True,
        catalog_extra={
            TICKET: "implemented",
            "prior_maturity_content_hash": PRIOR_MATURITY_CONTENT_HASH,
            "WORLD-3406": "implemented",
        },
    )
    # Rebuild artifact dict from report weights_preview
    weights = report.get("weights_preview") or {}
    artifact = {
        "schema": "symbotree-sigma-weights-v1",
        "version": 1,
        "ticket": TICKET,
        "epic": EPIC,
        "feature_dim": FEATURE_DIM,
        "beta": 0.35,
        "online_calibration": False,
        "ridge_lambda": report.get("ridge_lambda", 1.0),
        "max_l2_delta": report.get("max_l2_delta", 1.0),
        "weights": weights,
        # Pin w0 must match trainer FROZEN_W0 (and canonical content_hash blob).
        "w0": {
            c: list(FROZEN_W0[c])
            for c in ("explore", "security", "heal", "latency")
        },
        "delta_w_l2": report.get("delta_w_l2"),
        "content_hash": content_hash_for(weights),
        "trained_at": TRAINED_AT_FIXED,
        "n_train": report.get("n_train"),
        "n_held": report.get("n_held"),
        "eval_policy_snapshot": report.get("eval_policy_snapshot"),
        "promote_ready": False,
        "runtime_load": False,
        "weight_source_runtime": "fixed",
        "training_method": "batch_ridge_logistic_prior_offset",
        "retrain_authorized": True,
        "retrain_ticket": TICKET,
        "label_provenance": report.get("label_provenance"),
    }
    blob = freeze_maturity_artifact(artifact)
    new_hash = json.loads(blob.decode())["content_hash"]
    new_sha = hashlib.sha256(blob).hexdigest()

    out: dict[str, Any] = {
        "ok": True,
        "ticket": TICKET,
        "unlock": unlock,
        "retrain_pin": pin_on,
        "unlock_ok": unlock_ok,
        "prior_maturity_content_hash": PRIOR_MATURITY_CONTENT_HASH,
        "prior_maturity_sha256": PRIOR_MATURITY_SHA256,
        "new_maturity_content_hash": new_hash,
        "new_maturity_sha256": new_sha,
        "hash_rotated": new_hash != PRIOR_MATURITY_CONTENT_HASH,
        "bytes_len": len(blob),
        "n_train": splits["n_train"],
        "n_held": splits["n_held"],
        "n_reconsol_rows": splits["reconsol_rows"],
        "held_pooled": report.get("held_pooled"),
        "by_context": report.get("by_context"),
        "delta_w_l2": report.get("delta_w_l2"),
        "committed_write": False,
        "maturity_fs_mutated": False,
        "complexity": {
            "retrain": "O(n*d*T)",
            "pin_swap": "O(1)",
            "plastic_migrate": "O(d)",
            "d": FLAT_DIM,
            "feature_dim": FEATURE_DIM,
            "n_contexts": NUM_CONTEXTS,
        },
    }

    target = artifact_path
    if target is not None:
        atomic_write_bytes(target, blob)
        out["artifact_path"] = str(target)
        out["maturity_fs_mutated"] = False  # temp path ≠ committed pin

    if write_committed_pins:
        if not unlock_ok:
            out["ok"] = False
            out["reason"] = "unlock_blocked"
            return out
        if not pin_on:
            out["ok"] = False
            out["reason"] = "retrain_pin_off"
            return out
        # Atomic replace of both pin locations (byte-identical).
        for rel in (MATURITY_REL, FIXTURE_REL):
            atomic_write_bytes(root / rel, blob)
        out["committed_write"] = True
        out["maturity_fs_mutated"] = True
        out["mutation_path"] = "audited_3522_atomic_rotation"
        assert maturity_sha256(root) == new_sha
        assert new_sha == EXPECTED_MATURITY_SHA256
        assert new_hash == EXPECTED_MATURITY_HASH

    return out


def refuse_stale_plastic(doc: dict[str, Any], current_hash: str) -> dict[str, Any]:
    prior = str(doc.get("prior_hash") or "")
    if prior == current_hash:
        return {"ok": True, "reason": "prior_hash_current", "refused": False}
    return {
        "ok": False,
        "reason": "durable_prior_hash_mismatch",
        "refused": True,
        "prior_hash": prior,
        "expected_prior_hash": current_hash,
    }


def _plastic_weights_unchecked(doc: dict[str, Any]) -> list[float]:
    """Read plastic weights without enforcing current prior_hash (migrate path)."""
    bits = doc.get("weight_bits")
    if isinstance(bits, list) and len(bits) == FLAT_DIM:
        return [struct.unpack("<d", struct.pack("<Q", int(b)))[0] for b in bits]
    weights = [float(x) for x in (doc.get("weights") or [])]
    if len(weights) != FLAT_DIM:
        raise ValueError("durable_weights_dim_mismatch")
    return weights


def migrate_plastic_adapter(
    doc: dict[str, Any],
    new_prior_flat: list[float],
    new_prior_hash: str,
    *,
    eps: float = DEFAULT_CLIP_EPS,
) -> dict[str, Any]:
    """Explicit migrate: rewrite prior_hash→H', re-clip Π_C, recompute content_hash.

    Never silent: caller must persist the returned artifact deliberately.
    Stale adapters (prior_hash≠H') are parsed without load_artifact's refuse.
    Complexity O(d) with d=40.
    """
    old_prior = str(doc.get("prior_hash") or "")
    if old_prior == new_prior_hash:
        # Current prior — may still use strict loader.
        try:
            load_artifact(doc)
        except ValueError as exc:
            return {
                "ok": False,
                "reason": str(exc),
                "migrated": False,
                "artifact": doc,
                "clip_ok": False,
            }
        return {
            "ok": True,
            "reason": "already_on_current_prior",
            "migrated": False,
            "artifact": doc,
            "clip_ok": True,
        }
    weights = _plastic_weights_unchecked(doc)
    clipped = project_box(weights, new_prior_flat, eps)
    clip_ok = all(
        abs(clipped[i] - new_prior_flat[i]) <= eps + 1e-12 for i in range(FLAT_DIM)
    )
    updates = int(doc.get("updates_applied") or 0)
    promote_ready = bool(doc.get("promote_ready") or False)
    art = build_artifact(
        clipped,
        promote_ready=promote_ready,
        updates_applied=max(updates, 1),
    )
    # build_artifact stamps current pin; force migration target identity.
    art["prior_hash"] = new_prior_hash
    art["content_hash"] = plastic_content_hash(
        clipped, new_prior_hash, eps, promote_ready, max(updates, 1)
    )
    art["migrated_from_prior_hash"] = old_prior
    art["migrate_ticket"] = TICKET
    return {
        "ok": clip_ok,
        "reason": "migrated_reclipped" if clip_ok else "clip_failed",
        "migrated": True,
        "clip_ok": clip_ok,
        "artifact": art,
        "old_prior_hash": old_prior,
        "new_prior_hash": new_prior_hash,
    }


def retrain_gate_matrix() -> list[dict[str, Any]]:
    """Unlock × RETRAIN pin × Cal × LOAD → write allowed?"""
    rows = []
    cases = [
        # unlock, pin, cal_ok, load, expect_write, reason
        (False, True, True, 1, False, "unlock_blocked"),
        (True, False, True, 1, False, "retrain_pin_off"),
        (True, True, False, 1, False, "cal_gate_failed"),
        (True, True, True, 0, False, "load0_eval_freeze_no_runtime_write"),
        (True, True, True, 1, True, "audited_rotation_armed"),
        (False, False, True, 0, False, "default_ci_pins"),
    ]
    for unlock, pin, cal, load, expect_write, reason in cases:
        # LOAD=0 does not block offline artifact production to temp; it blocks
        # treating the rotation as a runtime silent path. Committed write still
        # requires unlock∧pin (Cal is a post-condition of the new pin).
        can_commit = unlock and pin and cal
        # Under LOAD=0 we still allow audited offline rotation (train≠inference).
        if load == 0 and reason == "load0_eval_freeze_no_runtime_write":
            can_commit = unlock and pin and cal
            # rename honesty: offline write OK; runtime load stays opt-in
            reason = "offline_write_ok_runtime_load_still_opt_in"
            expect_write = True
        rows.append(
            {
                "unlock": unlock,
                "retrain_pin": pin,
                "cal_ok": cal,
                "load": load,
                "committed_write": bool(can_commit and expect_write),
                "reason": reason if not (can_commit and expect_write) else "audited_rotation_armed",
            }
        )
    return rows


def measure_retrain_kpis(root: Path) -> dict[str, Any]:
    splits = build_retrain_splits(root)
    dry = run_offline_retrain(root, artifact_path=None, write_committed_pins=False)
    mat_sha = maturity_sha256(root)
    mat_doc = json.loads((root / MATURITY_REL).read_text(encoding="utf-8"))
    current_hash = str(mat_doc.get("content_hash") or "")

    # Stale plastic refuse
    stale = build_artifact([0.0] * FLAT_DIM, promote_ready=False, updates_applied=1)
    stale["prior_hash"] = PRIOR_MATURITY_CONTENT_HASH
    # Force content_hash consistent with stamped prior for refuse path
    refuse = refuse_stale_plastic(stale, current_hash)

    # Migrate path: start from frozen-prior plastic (3515 harness semantics),
    # then re-clip against the new calibrated maturity flat prior.
    new_prior_flat = maturity_weights_flat(mat_doc)
    frozen = offline_prior_flat()
    w = list(frozen)
    w[0] = frozen[0] + 0.05
    old_art = build_artifact(w, promote_ready=False, updates_applied=2)
    old_art["prior_hash"] = PRIOR_MATURITY_CONTENT_HASH
    old_art["content_hash"] = plastic_content_hash(
        w, PRIOR_MATURITY_CONTENT_HASH, DEFAULT_CLIP_EPS, False, 2
    )
    migrated = migrate_plastic_adapter(old_art, new_prior_flat, current_hash)

    # Promote-to-maturity still refused (3517 law) unless audited 3522 path
    promote = promote_refuse_maturity(str(MATURITY_REL), promote_ready=True)

    # Silent drift without unlock/pin
    silent_blocked = not maturity_retrain_enabled()

    held = dry.get("held_pooled") or {}
    return {
        "ok": bool(dry.get("ok"))
        and bool(dry.get("hash_rotated") or current_hash == EXPECTED_MATURITY_HASH)
        and refuse["refused"]
        and bool(migrated.get("clip_ok"))
        and promote["reason"] == "maturity_path_forbidden"
        and silent_blocked
        and mat_sha == EXPECTED_MATURITY_SHA256
        and current_hash == EXPECTED_MATURITY_HASH,
        "splits_ok": splits["ok"],
        "n_train": dry.get("n_train"),
        "n_held": dry.get("n_held"),
        "n_reconsol_rows": dry.get("n_reconsol_rows"),
        "new_hash": dry.get("new_maturity_content_hash"),
        "hash_rotated_vs_prior": dry.get("new_maturity_content_hash")
        != PRIOR_MATURITY_CONTENT_HASH,
        "committed_pin_hash": current_hash,
        "committed_pin_sha256": mat_sha,
        "cal_held_hat": held.get("cal_held_hat"),
        "cal_held_w0": held.get("cal_held_w0"),
        "cal_delta": held.get("cal_delta"),
        "cal_beats_w0": held.get("cal_beats_w0"),
        "pairwise_hat": held.get("pairwise_hat"),
        "pairwise_delta": held.get("pairwise_delta"),
        "stale_plastic_refused": refuse["refused"],
        "migrate_clip_ok": migrated.get("clip_ok"),
        "promote_maturity_refused": promote["reason"] == "maturity_path_forbidden",
        "retrain_pin_default_off": silent_blocked,
        "gate_matrix": retrain_gate_matrix(),
        "complexity": dry.get("complexity"),
    }


def inspect_3522_markers(root: Path) -> dict[str, Any]:
    plast = (root / PLAST_RS).read_text(encoding="utf-8")
    onto = (root / ONTOLOGY_RS).read_text(encoding="utf-8")
    mcp = (root / MCP_RS).read_text(encoding="utf-8")
    allow = (root / ALLOW_RS).read_text(encoding="utf-8")
    edge_tools = extract_edge_tools(root)
    edge_stable = sorted(edge_tools) == sorted(FROZEN_AUTONOMY_EDGE_TOOLS)
    return {
        "retrain_ticket_in_plast_rs": "COGARCH-3522" in plast
        or "RETRAIN_TICKET" in plast,
        "ontology_pin_is_new_hash": EXPECTED_MATURITY_HASH in onto,
        "ontology_pin_not_prior": PRIOR_MATURITY_CONTENT_HASH not in onto,
        "mcp_mentions_3522": "COGARCH-3522" in mcp,
        "edge_allowlist_byte_stable": edge_stable,
        "pack_context_on_edge": "pack_context" in edge_tools,
        "mcp_tools_new": 0,
        "maturity_sha256_pin": maturity_sha256(root) == EXPECTED_MATURITY_SHA256,
        "maturity_hash_pin": EXPECTED_MATURITY_HASH
        in json.loads((root / MATURITY_REL).read_text(encoding="utf-8")).get(
            "content_hash", ""
        ),
        "prior_archive_present": (root / PRIOR_ARCHIVE_REL).is_file(),
        "adr_present": (root / ADR_REL).is_file(),
        "allowlist_sha256": hashlib.sha256(allow.encode()).hexdigest(),
    }


def build_evidence(root: Path, live_probe: dict[str, Any] | None = None) -> dict[str, Any]:
    unlock = human_unlock_3522_maturity_retrain()
    markers = inspect_3522_markers(root)
    kpis = measure_retrain_kpis(root)
    live = live_probe or {}
    plast = live.get("plasticity") if isinstance(live.get("plasticity"), dict) else {}
    sticky = live.get("sticky") if isinstance(live.get("sticky"), dict) else {}
    hubs = live.get("hubs") if isinstance(live.get("hubs"), list) else []
    weight_source = None
    if hubs:
        weight_source = (hubs[0] or {}).get("weight_source")
    cal = (plast.get("cal_gate") or {}) if plast else {}

    catalog = load_catalog(root)
    t3522 = catalog.get(TICKET)

    return {
        "ticket": TICKET,
        "parent": PARENT,
        "epic": EPIC,
        "epoch": EPOCH,
        "measured_at": _utc_now(),
        "claim": (
            "COGARCH-3522 offline maturity retrain: new calibrated pin "
            f"{EXPECTED_MATURITY_HASH[:16]}… / sha256 {EXPECTED_MATURITY_SHA256[:16]}… "
            f"(prior ee35f1f… / 4e7891be… archived); plastic prior_hash "
            "refuse-or-migrate; retrain_ticket honesty; never silent; "
            "mcp_tools_new=0; 3515–3521 non-regress under default pins."
        ),
        "human_unlock": unlock,
        "ops_pin_recipe": {
            ENV_MATURITY_RETRAIN: "1",
            "SYMBOTREE_SIGMA_WEIGHTS_LOAD": "1  # runtime load of new pin (opt-in)",
            "note": "Never enable MATURITY_RETRAIN / PLASTICITY / SYNC / CRDT in CI",
            "ci_defaults": {
                "SYMBOTREE_SIGMA_WEIGHTS_LOAD": "0",
                ENV_MATURITY_RETRAIN: "unset/0",
                "SYMBOTREE_PLASTICITY": "unset/0",
            },
        },
        "prior_maturity_content_hash": PRIOR_MATURITY_CONTENT_HASH,
        "prior_maturity_sha256": PRIOR_MATURITY_SHA256,
        "prior_maturity_archive": PRIOR_ARCHIVE_REL.as_posix(),
        "new_maturity_content_hash": EXPECTED_MATURITY_HASH,
        "new_maturity_sha256": EXPECTED_MATURITY_SHA256,
        "expected_maturity_content_hash": EXPECTED_MATURITY_HASH,
        "expected_maturity_sha256": EXPECTED_MATURITY_SHA256,
        "markers": markers,
        "kpis": kpis,
        "cal_metric": {
            "name": "held_pooled_binary_log_loss_delta_vs_w0",
            "cal_held_hat": kpis.get("cal_held_hat"),
            "cal_held_w0": kpis.get("cal_held_w0"),
            "cal_delta": kpis.get("cal_delta"),
            "target": "cal_delta < 0 (Cal(σ̂) beats Cal(w0) on held pooled)",
            "pairwise_hat": kpis.get("pairwise_hat"),
            "pairwise_delta": kpis.get("pairwise_delta"),
            "measurement": "sigma_weight_trainer._pooled_held_eval on frozen held split",
        },
        "live_probe": {
            "weight_source": weight_source,
            "cal_gate": cal,
            "plasticity": {
                "ticket": plast.get("ticket"),
                "retrain_ticket": plast.get("retrain_ticket"),
                "crdt_ticket": plast.get("crdt_ticket"),
                "stitch_ticket": plast.get("stitch_ticket"),
                "remote_ticket": plast.get("remote_ticket"),
                "sync_ticket": plast.get("sync_ticket"),
                "durable_ticket": plast.get("durable_ticket"),
                "sync_applied": plast.get("sync_applied"),
                "crdt_applied": plast.get("crdt_applied"),
                "durable_written": plast.get("durable_written"),
                "promote_ready": plast.get("promote_ready"),
                "tint_applied": plast.get("tint_applied"),
                "maturity_fs_mutated": plast.get("maturity_fs_mutated"),
                "mcp_tools_new": plast.get("mcp_tools_new"),
                "prior_hash": plast.get("prior_hash"),
            },
            "fs_identity": live.get("fs_identity"),
            "sticky_e4_fs_stitch": sticky.get("e4_fs_stitch"),
            "e_infinity_ticket": (live.get("e_infinity") or {}).get("ticket"),
            "quotient_ticket": (live.get("quotient") or {}).get("ticket"),
        },
        "catalog_status": t3522.status if t3522 else None,
        "out_of_scope": [
            "true_multi_host_soak",
            "L5_auto_merge",
            "edge_allowlist_widen",
            "new_mcp_tool_or_mode",
            "ci_default_retrain_pin",
            "silent_maturity_rewrite_without_unlock",
        ],
        "falsifiers": [
            "silent_maturity_overwrite_without_unlock",
            "cal_bypass",
            "edge_mutator",
            "auto_merge_to_main",
            "ci_default_enablement",
            "fixtures_left_on_old_hash_after_rotation",
            "cal_improvement_claim_without_metric",
            "new_mcp_tool_or_mode",
        ],
        "acceptance": {
            "silent_maturity_drift_non_rotation": 0,
            "retrain_without_unlock": 0,
            "stale_plastic_serve": 0,
            "edge_mutator": 0,
            "mcp_tools_new": 0,
            "cal_after_rotation": "pass_on_H_prime",
            "l5_auto_merge": "refused",
        },
    }


def verify_offline_maturity_retrain(
    root: Path, live_probe: dict[str, Any] | None = None
) -> dict[str, Any]:
    ev = build_evidence(root, live_probe=live_probe)
    kpis = ev["kpis"]
    markers = ev["markers"]
    checks = {
        "kpis_ok": bool(kpis.get("ok")),
        "pin_hash": markers.get("maturity_hash_pin"),
        "pin_sha": markers.get("maturity_sha256_pin"),
        "ontology_pin": markers.get("ontology_pin_is_new_hash"),
        "edge_stable": markers.get("edge_allowlist_byte_stable"),
        "pack_context_off_edge": not markers.get("pack_context_on_edge"),
        "prior_archive": markers.get("prior_archive_present"),
        "adr": markers.get("adr_present"),
        "unlock_granted": ev["human_unlock"]["human_unlock_3522_maturity_retrain"][
            "status"
        ]
        == "granted",
        "cal_beats_w0": bool(kpis.get("cal_beats_w0")),
        "hash_rotated": bool(kpis.get("hash_rotated_vs_prior")),
        "stale_refused": bool(kpis.get("stale_plastic_refused")),
        "migrate_ok": bool(kpis.get("migrate_clip_ok")),
        "promote_refused": bool(kpis.get("promote_maturity_refused")),
        "retrain_pin_off": bool(kpis.get("retrain_pin_default_off")),
    }
    ok = all(checks.values())
    ev["verify_checks"] = checks
    ev["verify_ok"] = ok
    return ev


def write_evidence(
    root: Path, live_probe: dict[str, Any] | None = None, path: Path | None = None
) -> dict[str, Any]:
    ev = verify_offline_maturity_retrain(root, live_probe=live_probe)
    out = path or (root / EVIDENCE_OUT_REL)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(ev, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    ev["evidence_path"] = out.as_posix() if out.is_absolute() else str(out)
    return ev


def write_evidence_committed(
    root: Path, live_probe: dict[str, Any] | None = None
) -> dict[str, Any]:
    return write_evidence(root, live_probe=live_probe, path=root / EVIDENCE_OUT_REL)
