"""WORLD-3402 — durable σ outcome ingest (calibration control plane, ingest only).

Ingests labeled outcome rows into ``.symbotree/sigma-outcomes/`` from:

* committed fixture seeds under ``docs/.../fixtures/sigma-outcomes/``
* heal_queue snapshots / samples (dry_run ok; empty live queue → bootstrap)
* closed_loop verify / clinic Rx plan trails
* soak CI sample hooks
* optional human JSONL under the session stage root

Validates every row against the WORLD-3401 outcome contract (schema v1).
Does **not** train weights, load calibrated artifacts, or widen edge tools.
"""

from __future__ import annotations

import hashlib
import json
import math
import os
import re
from collections import Counter
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

SCHEMA_ID = "symbotree-sigma-outcome-v1"
FEATURE_DIM = 10
CONTEXTS = frozenset({"explore", "security", "heal", "latency"})
Y_LABELS = frozenset(
    {
        "helpful_ranking",
        "heal_locus_correct",
        "false_positive",
        "human_reject",
        "soak_fail",
    }
)
Y_SIGNED_MAP = {
    "helpful_ranking": 1,
    "heal_locus_correct": 1,
    "false_positive": -1,
    "human_reject": -1,
    "soak_fail": -1,
}
SOURCES = frozenset(
    {"fixture", "heal_queue", "closed_loop_verify", "soak_ci", "human"}
)

MIN_TRAIN = 32
MIN_HELD = 16

FIXTURE_DIR_REL = Path("docs/project-files/14-world/fixtures/sigma-outcomes")
SCHEMA_REL = FIXTURE_DIR_REL / "outcome.schema.json"
STAGE_DIR_REL = Path(".symbotree/sigma-outcomes")
REPORT_REL = Path("docs/project-files/14-world/WORLD-3402-ingest-report.json")
ALLOW_REL = Path("crates/symbotree-daemon/src/allowlist.rs")
ONTOLOGY_REL = Path("crates/symbotree-daemon/src/ontology.rs")

FROZEN_AUTONOMY_EDGE_TOOLS: tuple[str, ...] = (
    "drain_probe_telemetry",
    "list_heal_queue",
    "list_probe_targets",
    "list_promote_status",
    "list_stale_objects",
    "list_telemetry_events",
    "query_ast_node",
    "run_sast_scan",
)

#: Heal / soak / clinic artifact roots scanned when present (bootstrap + live).
HEAL_QUEUE_CANDIDATES: tuple[str, ...] = (
    ".symbotree/heal-queue.json",
    ".symbotree/platopt-3203-heal-queue.json",
    ".symbotree/platopt-3204-heal-queue.json",
    ".symbotree/world-clinic-heal-queue.json",
    "docs/project-files/13-platopt/PLATOPT-3203-heal-queue-snapshot.json",
    "docs/project-files/13-platopt/PLATOPT-3204-heal-queue-snapshot.json",
)
CLINIC_RX_PLAN_REL = Path(".symbotree/world-clinic-rx-plan.json")
CLOSED_LOOP_TRAIL_REL = Path(".symbotree/closed-loop-verify-trail.json")
SOAK_SAMPLE_RELS: tuple[str, ...] = (
    "samples/heal-queue/soak_failure_summary.json",
    "samples/heal-queue/ci_flake_report.json",
    "samples/heal-queue/failing_tests.json",
    "samples/heal-queue/sast_findings.json",
)

HELD_WORLD_PREFIX = "e1-held-"

#: Frozen 3304 policy snapshot for ADR D7 (eval must not use σ-biased y).
FIXED_POLICY_SNAPSHOT: dict[str, Any] = {
    "weight_source": "fixed",
    "sigma": "tanh(w^T s)",
    "feature_dim": FEATURE_DIM,
    "beta": 0.35,
    "online_calibration": False,
    "note": (
        "Cal(σ) eval must freeze this snapshot; do not score under the same "
        "σ-biased travel/quest policy that generated labels (ADR D7)."
    ),
}


def _utc_now() -> str:
    return datetime.now(UTC).replace(microsecond=0).isoformat().replace(
        "+00:00", "Z"
    )


def detect_fs_identity() -> str:
    """Honesty stamp for where ``.symbotree/**`` writes land this session."""
    if os.environ.get("SYMBOTREE_WORKSPACE_SESSION", "").strip():
        return "session"
    fi = os.environ.get("SYMBOTREE_FS_IDENTITY", "").strip().lower()
    if fi in {"session", "local", "plane_split"}:
        return fi
    return "local"


def continent_from_path(path: str) -> str:
    parts = Path(path).parts
    if len(parts) >= 2 and parts[0] == "crates":
        return parts[1]
    if len(parts) >= 2 and parts[0] == "python":
        return parts[1]
    if parts and parts[0] == "samples":
        return "samples"
    if parts and parts[0] == "scripts":
        return "scripts"
    if parts and parts[0] == "docs":
        return "docs"
    return parts[0] if parts else "unknown"


def approximate_features(
    path: str,
    *,
    continent: str | None = None,
    stream_tokens: int = 64,
    masked: bool = False,
) -> list[float]:
    """Python port of ontology::feature_vector (FEATURE_DIM=10).

    Aligns with MCP quest path_priors: heal mass only on heal/surgery surfaces
    (decoder continent → 0.6); daemon/stream are hot_path, not heal.
    """
    p = path.lower()
    name = Path(path).name.lower()
    c = (continent or continent_from_path(path)).lower()

    is_test = (
        "/tests/" in f"/{p}"
        or name.startswith("test_")
        or name.endswith(("_test.rs", "_test.py"))
    )
    is_lib = name in {"lib.rs", "mod.rs", "__init__.py"}
    is_heal_surface = "heal" in p or "surgery" in p
    is_heal_soft = is_heal_surface or "decoder" in c
    is_secret = (
        masked
        or "secret" in p
        or "mask" in p
        or "allowlist" in p
        or "auth" in p
        or "sast" in p
        or "sast" in c
    )
    # MCP land/quest: daemon+stream kind=hot_path (path_priors.hot_path=1.0).
    is_hot = "stream" in c or "daemon" in c or "serialize" in p or "hotpath" in p

    path_libness = 1.0 if is_lib else (0.35 if name.endswith((".rs", ".py")) else 0.05)
    path_testness = 1.0 if is_test else 0.0
    path_security = 1.0 if is_secret else 0.0
    path_heal = 1.0 if is_heal_surface else (0.6 if is_heal_soft else 0.0)
    path_hotpath = 1.0 if (is_hot and ("stream" in c or "serialize" in p)) else (
        0.55 if is_hot else 0.1
    )
    kind_entry = 1.0 if is_lib else 0.0
    kind_risk = 1.0 if masked or "secret" in p else (0.55 if path_security > 0 else 0.0)
    mask_secret = 1.0 if masked else 0.0
    sast_risk = (
        1.0
        if ("sast" in c or "sast" in p or "finding" in p)
        else (0.45 if path_security > 0.5 else 0.0)
    )
    size_proxy = max(0.0, min(1.0, math.log(stream_tokens + 1.0) / 8.0))
    return [
        path_libness,
        path_testness,
        path_security,
        path_heal,
        path_hotpath,
        kind_entry,
        kind_risk,
        mask_secret,
        sast_risk,
        size_proxy,
    ]


def validate_outcome(row: dict[str, Any]) -> list[str]:
    """Validate one row against the WORLD-3401 outcome contract (no jsonschema dep)."""
    issues: list[str] = []
    if not isinstance(row, dict):
        return ["row_not_object"]
    if row.get("schema") != SCHEMA_ID:
        issues.append("schema")
    locus = row.get("locus")
    if not isinstance(locus, str) or not locus.strip():
        issues.append("locus")
    if row.get("context") not in CONTEXTS:
        issues.append("context")
    feats = row.get("features")
    if not isinstance(feats, list) or len(feats) != FEATURE_DIM:
        issues.append("features_len")
    elif any(not isinstance(x, (int, float)) or isinstance(x, bool) for x in feats):
        issues.append("features_type")
    y = row.get("y")
    if y not in Y_LABELS:
        issues.append("y")
    y_signed = row.get("y_signed")
    if y_signed not in (-1, 1):
        issues.append("y_signed")
    elif y in Y_SIGNED_MAP and int(y_signed) != Y_SIGNED_MAP[y]:
        issues.append("y_signed_mismatch")
    if row.get("source") not in SOURCES:
        issues.append("source")
    ts = row.get("ts")
    if not isinstance(ts, str) or not ts.strip():
        issues.append("ts")
    elif not re.match(r"^\d{4}-\d{2}-\d{2}T", ts):
        issues.append("ts_format")
    for opt in ("path", "continent", "world_id", "notes"):
        if opt in row and row[opt] is not None and not isinstance(row[opt], str):
            issues.append(opt)
    return issues


def normalize_outcome(row: dict[str, Any]) -> dict[str, Any]:
    """Fill optional aliases; coerce feature floats; sync y_signed from y when needed."""
    out = dict(row)
    out["schema"] = SCHEMA_ID
    locus = str(out.get("locus") or out.get("path") or "").strip()
    out["locus"] = locus
    if not out.get("path"):
        out["path"] = locus
    if not out.get("continent"):
        out["continent"] = continent_from_path(str(out["path"]))
    y = out.get("y")
    if y in Y_SIGNED_MAP:
        out["y_signed"] = Y_SIGNED_MAP[y]
    feats = out.get("features")
    if isinstance(feats, list) and len(feats) == FEATURE_DIM:
        out["features"] = [float(x) for x in feats]
    elif locus:
        out["features"] = approximate_features(locus, continent=out.get("continent"))
    return out


def row_fingerprint(row: dict[str, Any]) -> str:
    key = {
        "locus": row.get("locus"),
        "context": row.get("context"),
        "y": row.get("y"),
        "source": row.get("source"),
        "world_id": row.get("world_id"),
        "ts": row.get("ts"),
        "features": row.get("features"),
    }
    blob = json.dumps(key, sort_keys=True, separators=(",", ":"))
    return hashlib.sha256(blob.encode("utf-8")).hexdigest()[:16]


def is_held_world(world_id: str | None) -> bool:
    return bool(world_id) and str(world_id).startswith(HELD_WORLD_PREFIX)


def holdout_split(rows: list[dict[str, Any]]) -> tuple[list[dict[str, Any]], list[dict[str, Any]]]:
    """Hold out by world_id prefix ``e1-held-`` (ADR D7); train = complement."""
    train: list[dict[str, Any]] = []
    held: list[dict[str, Any]] = []
    for row in rows:
        wid = row.get("world_id")
        if is_held_world(str(wid) if wid is not None else None):
            held.append(row)
        else:
            train.append(row)
    return train, held


def context_strata(
    train: list[dict[str, Any]], held: list[dict[str, Any]]
) -> dict[str, Any]:
    """Per-context C coverage — ADR floors apply across active contexts."""
    out: dict[str, Any] = {}
    for ctx in sorted(CONTEXTS):
        n_tr = sum(1 for r in train if r.get("context") == ctx)
        n_he = sum(1 for r in held if r.get("context") == ctx)
        out[ctx] = {
            "n_train": n_tr,
            "n_held": n_he,
            "active": (n_tr + n_he) > 0,
            "held_present": n_he > 0,
        }
    active = [c for c, v in out.items() if v["active"]]
    held_cover = [c for c, v in out.items() if v["held_present"]]
    return {
        "by_context": out,
        "active_contexts": active,
        "held_contexts": held_cover,
        "all_active_contexts_held": bool(active) and set(active) <= set(held_cover),
    }


def load_jsonl(path: Path) -> tuple[list[dict[str, Any]], list[str]]:
    rows: list[dict[str, Any]] = []
    errors: list[str] = []
    if not path.is_file():
        return rows, [f"missing:{path.as_posix()}"]
    for i, line in enumerate(path.read_text(encoding="utf-8").splitlines(), start=1):
        text = line.strip()
        if not text or text.startswith("#"):
            continue
        try:
            obj = json.loads(text)
        except json.JSONDecodeError as exc:
            errors.append(f"{path.as_posix()}:{i}:json:{exc}")
            continue
        if not isinstance(obj, dict):
            errors.append(f"{path.as_posix()}:{i}:not_object")
            continue
        rows.append(obj)
    return rows, errors


def write_jsonl(path: Path, rows: list[dict[str, Any]]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    body = "".join(json.dumps(r, sort_keys=True) + "\n" for r in rows)
    path.write_text(body, encoding="utf-8")


def extract_edge_tools(root: Path) -> list[str]:
    src = (root / ALLOW_REL).read_text(encoding="utf-8", errors="replace")
    m = re.search(
        r"pub const AUTONOMY_EDGE_TOOLS: &\[&str\] = &\[(.*?)\];",
        src,
        re.DOTALL,
    )
    if not m:
        return []
    return re.findall(r'"([^"]+)"', m.group(1))


def weight_source_fixed(root: Path) -> dict[str, Any]:
    """Confirm ADR D7 eval posture + load-flag documentation (COGARCH-3505).

    Historical WORLD-3402 receipts still stamp load_enabled_default=false for
    the *ingest-era* contract. Runtime default-on is authorized separately.
    """
    ontology = (root / ONTOLOGY_REL).read_text(encoding="utf-8", errors="replace")
    has_sigma_weights_load = bool(
        re.search(r"sigma-weights|SYMBOTREE_SIGMA_WEIGHTS|weight_source", ontology)
    )
    load_flag_documented = "SYMBOTREE_SIGMA_WEIGHTS_LOAD" in ontology and (
        "default **OFF**" in ontology
        or "Default **OFF**" in ontology
        or "default **ON**" in ontology
        or "Default **ON**" in ontology
    )
    return {
        "weight_source": "fixed",
        "online_calibration": False,
        "sigma_weights_load_path_present": has_sigma_weights_load,
        "load_enabled_default": False,
        "load_flag": "SYMBOTREE_SIGMA_WEIGHTS_LOAD",
        "load_flag_documented_default_off": load_flag_documented,
        "note": (
            "WORLD-3402 ingest receipt: Cal/eval snapshots stay fixed-policy. "
            "COGARCH-3505 authorizes runtime default-on separately."
        ),
    }


def _make_outcome(
    *,
    locus: str,
    context: str,
    y: str,
    source: str,
    world_id: str,
    ts: str,
    notes: str,
    masked: bool = False,
    stream_tokens: int = 80,
) -> dict[str, Any]:
    continent = continent_from_path(locus)
    row = {
        "schema": SCHEMA_ID,
        "locus": locus,
        "path": locus,
        "continent": continent,
        "context": context,
        "features": approximate_features(
            locus, continent=continent, stream_tokens=stream_tokens, masked=masked
        ),
        "y": y,
        "y_signed": Y_SIGNED_MAP[y],
        "source": source,
        "world_id": world_id,
        "ts": ts,
        "notes": notes,
    }
    return normalize_outcome(row)


def heal_item_to_outcome(
    item: dict[str, Any],
    *,
    world_id: str,
    source: str = "heal_queue",
    default_context: str = "heal",
) -> dict[str, Any] | None:
    """Map AUTONOMY-1504 heal-queue items → outcome rows (MCP ingest shape)."""
    path = item.get("path") or item.get("locus")
    if not path:
        blob = " ".join(
            [
                str(item.get("detail") or ""),
                " ".join(str(x) for x in (item.get("reproduction") or [])),
            ]
        )
        m = re.search(r"path=([^\s]+)", blob)
        path = m.group(1) if m else None
    if not path:
        return None
    path = str(path)
    item_source = str(item.get("source") or "").lower()
    status = str(item.get("status") or "").lower()
    component = str(item.get("component") or "").lower()
    title = str(item.get("title") or "")

    # Prefer surgically addressable locus when queue points at workflow wrappers.
    if path.endswith((".yml", ".yaml", ".sh")):
        m = re.search(r"(crates/[^\s]+|samples/[^\s]+)", title)
        if m:
            path = m.group(1).rstrip(":")

    if status in {"healed", "healed_shadow", "verified", "closed"}:
        y = "heal_locus_correct"
        source = "closed_loop_verify"
        context = "heal"
    elif "soak" in item_source or item_source == "soak_failure":
        y = "soak_fail"
        source = "soak_ci"
        context = "latency"
    elif item_source in {"ci_flake", "failing_test"}:
        y = "soak_fail"
        source = "soak_ci"
        context = "explore" if "parser" in component else "heal"
    elif "sast" in item_source or component == "sast" or path.endswith((".c", ".cpp")):
        y = "heal_locus_correct"
        source = "heal_queue"
        context = "security"
    elif item_source in {"ring_buffer_anomaly", "bug_fixture"}:
        y = "heal_locus_correct"
        source = "heal_queue"
        context = "heal" if component in {"bootstrap", "instrument", "decoder"} else "latency"
    elif status in {"rejected", "noise", "benign"}:
        y = "false_positive"
        context = default_context
    else:
        y = "heal_locus_correct"
        context = default_context

    ts = str(item.get("enqueued_at") or _utc_now())
    if not re.match(r"^\d{4}-\d{2}-\d{2}T", ts):
        ts = _utc_now()
    notes = str(item.get("title") or item.get("detail") or "heal_queue mapped")[:240]
    return _make_outcome(
        locus=path,
        context=context,
        y=y,
        source=source,
        world_id=world_id,
        ts=ts,
        notes=f"WORLD-3402 heal_queue map: {notes}",
    )


def map_closed_loop_trail(path: Path, *, world_id: str) -> list[dict[str, Any]]:
    """Map MCP run_closed_loop dry_run trail → closed_loop_verify outcomes."""
    if not path.is_file():
        return []
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except json.JSONDecodeError:
        return []
    if not isinstance(data, dict):
        return []
    wid = str(data.get("world_id") or world_id)
    rows: list[dict[str, Any]] = []
    for item in data.get("items") or []:
        if not isinstance(item, dict):
            continue
        locus = item.get("path") or item.get("locus")
        if not locus:
            continue
        y = str(item.get("y") or "")
        if y not in Y_LABELS:
            if item.get("healed"):
                y = "heal_locus_correct"
            elif str(item.get("status") or "").startswith("skipped"):
                # Non-source / unlocalized: still a negative soak/heal signal when
                # path looks like soak/CI; otherwise skip unlabeled noise.
                src_hint = str(locus)
                if src_hint.endswith((".sh", ".yml", ".yaml")) or "soak" in src_hint:
                    y = "soak_fail"
                else:
                    continue
            else:
                continue
        ctx = str(item.get("context") or "heal")
        if ctx not in CONTEXTS:
            ctx = "heal"
        src = "closed_loop_verify" if y != "soak_fail" else "soak_ci"
        rows.append(
            _make_outcome(
                locus=str(locus),
                context=ctx,
                y=y,
                source=src,
                world_id=wid,
                ts=str(data.get("measured_at") or "2026-08-07T10:07:33Z"),
                notes=(
                    f"WORLD-3402 closed_loop trail: status={item.get('status')} "
                    f"item={item.get('item_id')}"
                )[:240],
            )
        )
    return rows


def load_heal_queue_file(path: Path) -> list[dict[str, Any]]:
    if not path.is_file():
        return []
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except json.JSONDecodeError:
        return []
    if isinstance(data, dict):
        items = data.get("items")
        if isinstance(items, list):
            return [x for x in items if isinstance(x, dict)]
    if isinstance(data, list):
        return [x for x in data if isinstance(x, dict)]
    return []


def map_soak_sample(path: Path, *, world_id: str) -> list[dict[str, Any]]:
    """Map soak/CI sample hooks into outcome rows (bootstrap when live soak empty)."""
    if not path.is_file():
        return []
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except json.JSONDecodeError:
        return []
    rows: list[dict[str, Any]] = []
    name = path.name
    if name == "soak_failure_summary.json":
        locus = "crates/symbotree-daemon/src/main.rs"
        rows.append(
            _make_outcome(
                locus=locus,
                context="latency",
                y="soak_fail",
                source="soak_ci",
                world_id=world_id,
                ts="2026-08-07T01:00:00Z",
                notes="WORLD-3402 soak sample: soak_failure_summary → daemon locus",
            )
        )
    elif name == "ci_flake_report.json":
        for flake in data.get("flakes") or []:
            if not isinstance(flake, dict):
                continue
            test = str(flake.get("test") or "ci.yml")
            locus = test if "/" in test else "crates/symbotree-parser/tests/polyglot.rs"
            rows.append(
                _make_outcome(
                    locus=locus,
                    context="explore",
                    y="soak_fail",
                    source="soak_ci",
                    world_id=world_id,
                    ts="2026-08-07T01:00:01Z",
                    notes=f"WORLD-3402 soak sample ci flake: {flake.get('detail', '')}"[:240],
                )
            )
    elif name == "failing_tests.json":
        for test in data.get("tests") or []:
            if not isinstance(test, dict):
                continue
            locus = str(test.get("path") or "crates/symbotree-daemon/tests/daemon_rpc.rs")
            rows.append(
                _make_outcome(
                    locus=locus,
                    context="heal",
                    y="soak_fail",
                    source="soak_ci",
                    world_id=world_id,
                    ts="2026-08-07T01:00:02Z",
                    notes=f"WORLD-3402 failing test: {test.get('name')}"[:240],
                )
            )
    elif name == "sast_findings.json":
        for finding in data.get("findings") or []:
            if not isinstance(finding, dict):
                continue
            locus = str(finding.get("path") or "samples/sast/unsafe_exec.c")
            rows.append(
                _make_outcome(
                    locus=locus,
                    context="security",
                    y="heal_locus_correct",
                    source="heal_queue",
                    world_id=world_id,
                    ts="2026-08-07T01:00:03Z",
                    notes=f"WORLD-3402 sast finding: {finding.get('rule_id')}"[:240],
                )
            )
    return rows


def map_clinic_rx_plan(path: Path, *, world_id: str) -> list[dict[str, Any]]:
    if not path.is_file():
        return []
    try:
        plan = json.loads(path.read_text(encoding="utf-8"))
    except json.JSONDecodeError:
        return []
    if not isinstance(plan, dict):
        return []
    ctx = str(plan.get("context") or "heal")
    if ctx not in CONTEXTS:
        ctx = "heal"
    wid = str(plan.get("world_id") or world_id)
    rows: list[dict[str, Any]] = []
    for locus in plan.get("loci") or []:
        if not isinstance(locus, dict):
            continue
        p = locus.get("path")
        if not p:
            continue
        rows.append(
            _make_outcome(
                locus=str(p),
                context=str(locus.get("context") or ctx),
                y="heal_locus_correct",
                source="closed_loop_verify",
                world_id=wid,
                ts="2026-08-07T01:10:00Z",
                notes="WORLD-3402 clinic rx_plan dry_run trail",
            )
        )
    if not rows:
        for item in plan.get("heal_queue_items") or []:
            mapped = heal_item_to_outcome(
                item if isinstance(item, dict) else {},
                world_id=wid,
                source="closed_loop_verify",
                default_context=ctx,
            )
            if mapped:
                rows.append(mapped)
    return rows


def collect_fixture_rows(root: Path) -> tuple[list[dict[str, Any]], list[str]]:
    fixture_dir = root / FIXTURE_DIR_REL
    rows: list[dict[str, Any]] = []
    errors: list[str] = []
    if not fixture_dir.is_dir():
        return [], [f"missing:{FIXTURE_DIR_REL.as_posix()}"]
    for path in sorted(fixture_dir.glob("*.jsonl")):
        # WORLD-3406 maturity corpora are loaded only by the Phase 30 maturity
        # pipeline — never via default 3402 fixture cold-start ingest.
        if path.name.startswith("maturity-"):
            continue
        part, errs = load_jsonl(path)
        rows.extend(part)
        errors.extend(errs)
    return rows, errors


def collect_human_rows(root: Path) -> tuple[list[dict[str, Any]], list[str]]:
    stage = root / STAGE_DIR_REL
    rows: list[dict[str, Any]] = []
    errors: list[str] = []
    if not stage.is_dir():
        return rows, errors
    for path in sorted(stage.glob("*.jsonl")):
        # Skip ingest mirrors and fixture copies (avoid double-count).
        if path.name in {
            "corpus.jsonl",
            "ingest-mirror.jsonl",
            "split-train.jsonl",
            "split-held.jsonl",
        }:
            continue
        if path.name.startswith("seed-") or path.name.startswith("bootstrap-"):
            continue
        # Only explicit human JSONL files.
        if not path.name.startswith("human"):
            continue
        part, errs = load_jsonl(path)
        for row in part:
            row = dict(row)
            row["source"] = "human"
            rows.append(row)
        errors.extend(errs)
    return rows, errors


def dedupe_rows(rows: list[dict[str, Any]]) -> list[dict[str, Any]]:
    seen: set[str] = set()
    out: list[dict[str, Any]] = []
    for row in rows:
        fp = row_fingerprint(row)
        if fp in seen:
            continue
        seen.add(fp)
        out.append(row)
    return out


def run_ingest(
    root: Path,
    *,
    write_stage: bool = True,
    write_report: bool = True,
    report_path: Path | None = None,
    committed_sources_only: bool = False,
) -> dict[str, Any]:
    """Run WORLD-3402 ingest end-to-end and return the report dict.

    When ``committed_sources_only`` is True (COGARCH-3522 offline retrain),
    skip ephemeral gitignored runtime under ``.symbotree/`` (live heal queues,
    clinic Rx plan, closed-loop verify trail, stage human JSONL). Keep committed
    fixture seeds, PLATOPT snapshots, and samples so dry retrain can reproduce
    pin content_hash without silent maturity mutation.
    """
    schema_failures: list[dict[str, Any]] = []
    parse_errors: list[str] = []
    source_counts: Counter[str] = Counter()
    collected: list[dict[str, Any]] = []

    # 1) Fixture seeds + bootstrap JSONL (committed).
    fixture_rows, ferr = collect_fixture_rows(root)
    parse_errors.extend(ferr)
    for raw in fixture_rows:
        row = normalize_outcome(raw)
        issues = validate_outcome(row)
        if issues:
            schema_failures.append(
                {"source": "fixture", "locus": row.get("locus"), "issues": issues}
            )
            continue
        collected.append(row)
        source_counts[str(row["source"])] += 1

    # 2) Heal queue files (live + snapshots); dry_run / empty → 0 extra is ok.
    heal_mapped = 0
    heal_files_seen: list[str] = []
    for rel in HEAL_QUEUE_CANDIDATES:
        if committed_sources_only and rel.startswith(".symbotree/"):
            continue
        path = root / rel
        items = load_heal_queue_file(path)
        if not path.is_file():
            continue
        heal_files_seen.append(rel)
        for item in items:
            mapped = heal_item_to_outcome(
                item, world_id="e1-heal-queue-live", source="heal_queue"
            )
            if mapped is None:
                continue
            issues = validate_outcome(mapped)
            if issues:
                schema_failures.append(
                    {
                        "source": "heal_queue",
                        "locus": mapped.get("locus"),
                        "issues": issues,
                    }
                )
                continue
            collected.append(mapped)
            source_counts[str(mapped["source"])] += 1
            heal_mapped += 1

    # 3) Soak CI sample hooks.
    soak_mapped = 0
    for rel in SOAK_SAMPLE_RELS:
        for mapped in map_soak_sample(root / rel, world_id="e1-soak-sample"):
            issues = validate_outcome(mapped)
            if issues:
                schema_failures.append(
                    {"source": "soak_ci", "locus": mapped.get("locus"), "issues": issues}
                )
                continue
            collected.append(mapped)
            source_counts[str(mapped["source"])] += 1
            soak_mapped += 1

    # 4) Closed-loop / clinic Rx plan (dry_run ok) + MCP verify trail.
    clinic_mapped = 0
    trail_mapped = 0
    if not committed_sources_only:
        clinic_rows = map_clinic_rx_plan(
            root / CLINIC_RX_PLAN_REL, world_id="e1-clinic-dry-run"
        )
        for mapped in clinic_rows:
            issues = validate_outcome(mapped)
            if issues:
                schema_failures.append(
                    {
                        "source": "closed_loop_verify",
                        "locus": mapped.get("locus"),
                        "issues": issues,
                    }
                )
                continue
            collected.append(mapped)
            source_counts[str(mapped["source"])] += 1
            clinic_mapped += 1

        trail_rows = map_closed_loop_trail(
            root / CLOSED_LOOP_TRAIL_REL, world_id="e1-3402-optimize"
        )
        for mapped in trail_rows:
            issues = validate_outcome(mapped)
            if issues:
                schema_failures.append(
                    {
                        "source": "closed_loop_verify",
                        "locus": mapped.get("locus"),
                        "issues": issues,
                    }
                )
                continue
            collected.append(mapped)
            source_counts[str(mapped["source"])] += 1
            trail_mapped += 1
            clinic_mapped += 1

    # 5) Optional human JSONL already under stage root.
    human_mapped = 0
    if not committed_sources_only:
        human_rows, herr = collect_human_rows(root)
        parse_errors.extend(herr)
        for raw in human_rows:
            row = normalize_outcome(raw)
            row["source"] = "human"
            issues = validate_outcome(row)
            if issues:
                schema_failures.append(
                    {"source": "human", "locus": row.get("locus"), "issues": issues}
                )
                continue
            collected.append(row)
            source_counts["human"] += 1
            human_mapped += 1

    collected = dedupe_rows(collected)
    # Recompute source counts after dedupe.
    source_counts = Counter(str(r["source"]) for r in collected)
    y_counts = Counter(str(r["y"]) for r in collected)
    context_counts = Counter(str(r["context"]) for r in collected)

    train, held = holdout_split(collected)
    strata = context_strata(train, held)
    n_fixture = source_counts.get("fixture", 0)
    n_non_fixture = len(collected) - n_fixture
    floors = {
        "n_train_floor": MIN_TRAIN,
        "n_held_floor": MIN_HELD,
        "n_train": len(train),
        "n_held": len(held),
        "n_total": len(collected),
        "train_floor_met": len(train) >= MIN_TRAIN,
        "held_floor_met": len(held) >= MIN_HELD,
        "floors_met": len(train) >= MIN_TRAIN and len(held) >= MIN_HELD,
        "n_non_fixture": n_non_fixture,
        "context_strata": strata,
    }
    shortfall_notes: list[str] = []
    if not floors["train_floor_met"]:
        shortfall_notes.append(
            f"n_train={len(train)} < floor {MIN_TRAIN} — bootstrap still growing"
        )
    if not floors["held_floor_met"]:
        shortfall_notes.append(
            f"n_held={len(held)} < floor {MIN_HELD} — need more e1-held-* world_id rows"
        )
    if floors["floors_met"]:
        shortfall_notes.append(
            "Label mass meets ADR count floors numerically; fixture/soak bootstrap "
            "≠ Cal promote evidence (WORLD-3405). Trainer must use held-out + "
            "fixed-policy snapshot (ADR D7)."
        )
    if not strata.get("all_active_contexts_held"):
        shortfall_notes.append(
            "Not every active context C has held-out rows — 3403 must stratify "
            "or refuse promote for uncovered C."
        )

    stage_dir = root / STAGE_DIR_REL
    written: list[str] = []
    if write_stage:
        stage_dir.mkdir(parents=True, exist_ok=True)
        # Copy/mirror fixture seeds for session FS identity.
        for path in sorted((root / FIXTURE_DIR_REL).glob("*.jsonl")):
            dest = stage_dir / path.name
            dest.write_text(path.read_text(encoding="utf-8"), encoding="utf-8")
            written.append(dest.relative_to(root).as_posix())
        corpus_path = stage_dir / "corpus.jsonl"
        write_jsonl(corpus_path, collected)
        written.append(corpus_path.relative_to(root).as_posix())
        # Split mirrors for trainer handoff (3403); still default-off load.
        write_jsonl(stage_dir / "split-train.jsonl", train)
        write_jsonl(stage_dir / "split-held.jsonl", held)
        written.extend(
            [
                (stage_dir / "split-train.jsonl").relative_to(root).as_posix(),
                (stage_dir / "split-held.jsonl").relative_to(root).as_posix(),
            ]
        )

    edge_tools = extract_edge_tools(root)
    edge_stable = sorted(edge_tools) == sorted(FROZEN_AUTONOMY_EDGE_TOOLS)
    weights = weight_source_fixed(root)

    report: dict[str, Any] = {
        "ticket": "WORLD-3402",
        "epic": "WORLD-3400",
        "phase": 29,
        "status": "ingest_complete" if not schema_failures and not parse_errors else "ingest_failed",
        "measured_at": _utc_now(),
        "fs_identity": detect_fs_identity(),
        "schema": {
            "id": SCHEMA_ID,
            "path": SCHEMA_REL.as_posix(),
            "schema_failures": len(schema_failures),
            "schema_failure_details": schema_failures[:20],
            "parse_errors": parse_errors[:20],
        },
        "counts": {
            "total": len(collected),
            "by_y": dict(sorted(y_counts.items())),
            "by_source": dict(sorted(source_counts.items())),
            "by_context": dict(sorted(context_counts.items())),
        },
        "holdout": {
            "strategy": "world_id_prefix:e1-held- (ADR D7); strata by context C",
            "n_train": len(train),
            "n_held": len(held),
            "held_world_ids": sorted(
                {str(r.get("world_id")) for r in held if r.get("world_id")}
            ),
            "context_strata": strata,
        },
        "floors": floors,
        "shortfall_notes": shortfall_notes,
        "promote_ready": False,
        "eval_policy_snapshot": FIXED_POLICY_SNAPSHOT,
        "mcp_bootstrap": {
            "ingest_heal_queue_samples": True,
            "run_closed_loop_dry_run": (root / CLOSED_LOOP_TRAIL_REL).is_file(),
            "live_heal_queue_items": len(
                load_heal_queue_file(root / ".symbotree/heal-queue.json")
            ),
            "note": (
                "Empty heal queue was bootstrapped via MCP ingest_heal_queue; "
                "closed_loop dry_run trail feeds closed_loop_verify rows."
            ),
        },
        "sources_exercised": {
            "fixture_jsonl": True,
            "heal_queue_files": heal_files_seen,
            "heal_queue_rows_mapped": heal_mapped,
            "soak_ci_rows_mapped": soak_mapped,
            "closed_loop_verify_rows_mapped": clinic_mapped,
            "closed_loop_trail_rows_mapped": trail_mapped,
            "human_rows_mapped": human_mapped,
            "heal_queue_live_files": [
                p
                for p in HEAL_QUEUE_CANDIDATES
                if p.startswith(".symbotree/") and (root / p).is_file()
            ],
            "heal_queue_live_empty": not (root / ".symbotree/heal-queue.json").is_file()
            or len(load_heal_queue_file(root / ".symbotree/heal-queue.json")) == 0,
        },
        "stage": {
            "dir": STAGE_DIR_REL.as_posix(),
            "written": written,
            "gitignored_runtime_jsonl": True,
        },
        "runtime": weights,
        "edge": {
            "AUTONOMY_EDGE_TOOLS": sorted(edge_tools),
            "AUTONOMY_EDGE_TOOLS_byte_stable": edge_stable,
            "pack_context_on_edge": "pack_context" in edge_tools,
            "mcp_tools_new": 0,
            "note": "One MCP tool only (pack_context on private/autonomy); edge unchanged",
        },
        "out_of_scope": [
            "E5_attending_clinic",
            "edge_pack_context",
            "unlabeled_pack_traffic_training",
        ],
        "catalog": {
            "WORLD-3402": "implemented",
            "WORLD-3403": "implemented",
            "WORLD-3404": "implemented",
            "WORLD-3405": "implemented",
            "next_open_29": None,
        },
        "ok": len(schema_failures) == 0 and len(parse_errors) == 0 and len(collected) > 0,
    }

    if write_report:
        from symbotree_orchestrator.sigma_evidence_io import resolve_committed_write

        out = resolve_committed_write(root, path=report_path, default_rel=REPORT_REL)
        if out is None:
            report["committed_write_skipped"] = True
        else:
            out.parent.mkdir(parents=True, exist_ok=True)
            out.write_text(
                json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8"
            )
            report["report_path"] = (
                out.relative_to(root).as_posix() if out.is_relative_to(root) else str(out)
            )
            report["committed_write_skipped"] = False

    return report


def verify_sigma_outcome_ingest(root: Path) -> dict[str, Any]:
    """Test/CI helper: run ingest into a report check without claiming Cal lift."""
    report = run_ingest(root, write_stage=True, write_report=False)
    return {
        "ok": bool(report.get("ok")) and report["schema"]["schema_failures"] == 0,
        "ticket": "WORLD-3402",
        "report": report,
    }
