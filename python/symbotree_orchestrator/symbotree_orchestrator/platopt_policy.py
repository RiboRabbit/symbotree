"""PLATOPT-3205 blast-radius & heal policy governor.

Loads the machine-readable policy artifact and refuses out-of-policy apply
requests (file/intent/component caps, denied components, hard forbids).

No new MCP tool surface — operators and tests call ``evaluate_apply`` /
``assert_apply_in_policy`` before ``run_closed_loop`` apply-sandbox. L5
auto-merge stays out of scope.
"""

from __future__ import annotations

import json
from pathlib import Path
from typing import Any

#: Preferred committed path (PLATOPT-3205 DoD).
POLICY_REL = Path(".symbotree/platopt-policy.json")

#: Fallback when the preferred path is absent (docs mirror / equivalent).
POLICY_FALLBACK_REL = Path("docs/project-files/13-platopt/platopt-policy.json")

REQUIRED_TOP_KEYS = (
    "schema_version",
    "ticket",
    "blast_radius",
    "allowed_components",
    "classifications",
    "hard_denies",
)

REQUIRED_BLAST_KEYS = (
    "max_files_per_apply",
    "max_intents_per_apply",
    "max_components_per_apply",
)

#: Flag names on an apply request that map 1:1 onto hard_denies entries.
FLAG_TO_DENY: dict[str, str] = {
    "public_edge_widen": "public_edge_widen",
    "widen_autonomy_edge": "public_edge_widen",
    "allow_tools_all_on_public_edge": "allow_tools_all_on_public_edge",
    "sybotree_allow_tools_all_edge": "allow_tools_all_on_public_edge",
    "symbotree_allow_tools_all_on_edge": "allow_tools_all_on_public_edge",
    "force_push_main": "force_push_main",
    "stream_302_reopen": "stream_302_reopen",
    "reopen_stream_302": "stream_302_reopen",
    "pack_context_schema_reopen": "pack_context_schema_reopen",
    "reopen_pack_context_schema": "pack_context_schema_reopen",
    "cinf_ciops_reopen": "cinf_ciops_reopen",
    "reopen_cinf_ciops": "cinf_ciops_reopen",
    "l5_unattended_merge": "l5_unattended_merge",
    "l5_auto_merge": "l5_unattended_merge",
}

DEFAULT_HARD_DENIES = (
    "public_edge_widen",
    "allow_tools_all_on_public_edge",
    "force_push_main",
    "stream_302_reopen",
    "pack_context_schema_reopen",
    "cinf_ciops_reopen",
    "l5_unattended_merge",
)


def resolve_policy_path(root: Path) -> Path | None:
    """Return the first existing policy path under *root*, preferred first."""
    for rel in (POLICY_REL, POLICY_FALLBACK_REL):
        candidate = root / rel
        if candidate.is_file():
            return candidate
    return None


def load_platopt_policy(root: Path) -> dict[str, Any]:
    """Load and lightly validate the PLATOPT blast-radius policy JSON."""
    path = resolve_policy_path(root)
    if path is None:
        raise FileNotFoundError(
            f"platopt policy not found at {POLICY_REL} or {POLICY_FALLBACK_REL}"
        )
    data = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(data, dict):
        raise TypeError("platopt policy root must be a JSON object")
    missing = [k for k in REQUIRED_TOP_KEYS if k not in data]
    if missing:
        raise ValueError(f"platopt policy missing keys: {missing}")
    blast = data.get("blast_radius") or {}
    if not isinstance(blast, dict):
        raise TypeError("blast_radius must be an object")
    missing_blast = [k for k in REQUIRED_BLAST_KEYS if k not in blast]
    if missing_blast:
        raise ValueError(f"blast_radius missing keys: {missing_blast}")
    data["_resolved_path"] = path.relative_to(root).as_posix()
    return data


def check_policy_artifact(root: Path) -> dict[str, Any]:
    """Structural check used by docs/tests / validate script."""
    path = resolve_policy_path(root)
    if path is None:
        return {
            "ok": False,
            "skipped": False,
            "missing": [POLICY_REL.as_posix(), POLICY_FALLBACK_REL.as_posix()],
            "detail": "no platopt policy artifact",
        }
    try:
        policy = load_platopt_policy(root)
    except (OSError, TypeError, ValueError, json.JSONDecodeError) as exc:
        return {
            "ok": False,
            "skipped": False,
            "path": path.relative_to(root).as_posix(),
            "detail": str(exc),
        }

    denies = set(policy.get("hard_denies") or [])
    missing_denies = [d for d in DEFAULT_HARD_DENIES if d not in denies]
    comps = policy.get("allowed_components") or []
    classes = policy.get("classifications") or {}
    l5 = policy.get("l5_auto_merge")
    ok = (
        not missing_denies
        and len(comps) >= 10
        and "bug_fix" in classes
        and "performance_optimize" in classes
        and l5 is False
        and policy.get("ticket") == "PLATOPT-3205"
    )
    return {
        "ok": ok,
        "skipped": False,
        "path": policy.get("_resolved_path"),
        "schema_version": policy.get("schema_version"),
        "allowed_component_count": len(comps),
        "hard_denies": sorted(denies),
        "missing_denies": missing_denies,
        "l5_auto_merge": l5,
        "detail": "policy artifact valid" if ok else "policy artifact incomplete",
    }


def _as_list(value: Any) -> list[Any]:
    if value is None:
        return []
    if isinstance(value, list):
        return value
    return [value]


def _normalize_path(path: str) -> str:
    return path.replace("\\", "/").lstrip("./")


def _path_denied(policy: dict[str, Any], path: str) -> str | None:
    norm = _normalize_path(path)
    for prefix in policy.get("path_deny_prefixes") or []:
        pref = _normalize_path(str(prefix))
        if norm == pref or norm.startswith((pref.rstrip("/") + "/", pref)):
            return f"path_deny_prefix:{pref}"
    lower = norm.lower()
    for needle in policy.get("path_deny_substrings") or []:
        if str(needle).lower() in lower:
            return f"path_deny_substring:{needle}"
    return None


def evaluate_apply(
    policy: dict[str, Any],
    request: dict[str, Any] | None = None,
    **kwargs: Any,
) -> dict[str, Any]:
    """Evaluate an apply request against the blast-radius policy.

    ``request`` (or kwargs) may include:

    * ``files`` — paths touched by the apply
    * ``intents`` — SurgeryIntent / heal intent ids
    * ``components`` — owning components
    * ``classification`` — heal class (bug_fix / performance_optimize / …)
    * ``flags`` — dict of hard-deny attempt flags (truthy → refuse)
    * individual flag kwargs matching ``FLAG_TO_DENY``
    """
    req = dict(request or {})
    req.update(kwargs)

    files = [_normalize_path(str(p)) for p in _as_list(req.get("files"))]
    intents = _as_list(req.get("intents"))
    components = [str(c).strip().lower() for c in _as_list(req.get("components")) if str(c).strip()]
    classification = str(req.get("classification") or "").strip().lower() or None

    flags: dict[str, Any] = {}
    raw_flags = req.get("flags")
    if isinstance(raw_flags, dict):
        flags.update(raw_flags)
    for key in FLAG_TO_DENY:
        if key in req:
            flags[key] = req[key]

    blast = policy.get("blast_radius") or {}
    max_files = int(blast.get("max_files_per_apply", 0))
    max_intents = int(blast.get("max_intents_per_apply", 0))
    max_components = int(blast.get("max_components_per_apply", 0))
    allowed_components = {str(c).lower() for c in (policy.get("allowed_components") or [])}
    classes = policy.get("classifications") or {}
    hard_denies = set(policy.get("hard_denies") or DEFAULT_HARD_DENIES)

    reasons: list[str] = []

    if max_files and len(files) > max_files:
        reasons.append(f"max_files_per_apply:{len(files)}>{max_files}")
    if max_intents and len(intents) > max_intents:
        reasons.append(f"max_intents_per_apply:{len(intents)}>{max_intents}")
    unique_components = sorted(set(components))
    if max_components and len(unique_components) > max_components:
        reasons.append(
            f"max_components_per_apply:{len(unique_components)}>{max_components}"
        )

    for comp in unique_components:
        if comp not in allowed_components:
            reasons.append(f"denied_component:{comp}")

    if classification:
        meta = classes.get(classification)
        if meta is None:
            reasons.append(f"unknown_classification:{classification}")
        elif isinstance(meta, dict) and meta.get("closed_loop_apply") is False:
            reasons.append(f"classification_not_applyable:{classification}")

    for flag_name, deny_id in FLAG_TO_DENY.items():
        if flags.get(flag_name) and deny_id in hard_denies:
            reasons.append(f"hard_deny:{deny_id}")

    # Policy itself forbids L5 even if the request omits the flag.
    if policy.get("l5_auto_merge") is True:
        reasons.append("hard_deny:l5_unattended_merge:policy_misconfigured")

    for path in files:
        hit = _path_denied(policy, path)
        if hit:
            reasons.append(hit)

    # Deduplicate while preserving order.
    seen: set[str] = set()
    ordered: list[str] = []
    for r in reasons:
        if r not in seen:
            seen.add(r)
            ordered.append(r)

    allowed = not ordered
    return {
        "allowed": allowed,
        "ok": allowed,
        "reasons": ordered,
        "files": files,
        "intent_count": len(intents),
        "components": unique_components,
        "classification": classification,
        "policy_path": policy.get("_resolved_path"),
        "detail": "in policy" if allowed else f"refused: {'; '.join(ordered)}",
    }


def assert_apply_in_policy(
    root: Path,
    request: dict[str, Any] | None = None,
    **kwargs: Any,
) -> dict[str, Any]:
    """Load policy and evaluate; raise ``PermissionError`` when refused.

    Closed-loop / operator refuse path — call before ``run_closed_loop`` apply.
    """
    policy = load_platopt_policy(root)
    result = evaluate_apply(policy, request, **kwargs)
    if not result["allowed"]:
        raise PermissionError(result["detail"])
    return result


def run_closed_loop_preflight(
    root: Path,
    *,
    files: list[str] | None = None,
    intents: list[Any] | None = None,
    components: list[str] | None = None,
    classification: str | None = None,
    force_push_main: bool = False,
    **extra_flags: Any,
) -> dict[str, Any]:
    """Operator helper: preflight an intended ``run_closed_loop`` apply.

    Returns the evaluate_apply result (does not raise). Truthy hard-deny flags
    always refuse. ``force_push_main`` defaults false and refuses when true.
    """
    flags = dict(extra_flags)
    flags["force_push_main"] = force_push_main
    try:
        policy = load_platopt_policy(root)
    except (OSError, TypeError, ValueError, json.JSONDecodeError) as exc:
        return {
            "allowed": False,
            "ok": False,
            "reasons": [f"policy_load_error:{exc}"],
            "detail": str(exc),
        }
    return evaluate_apply(
        policy,
        {
            "files": files or [],
            "intents": intents or [],
            "components": components or [],
            "classification": classification,
            "flags": flags,
        },
    )
