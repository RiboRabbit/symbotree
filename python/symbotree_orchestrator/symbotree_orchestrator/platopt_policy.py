"""PLATOPT-3205 blast-radius & heal policy governor.

Loads the machine-readable policy artifact and refuses out-of-policy apply
requests (file/intent/component caps, denied components, hard forbids).

CLOUD-1610 extends the governor with an ``fs_identity`` requirement: refuse
apply / closed-loop promote when the campaign needs local or session bytes
and MCP identity is ``plane_split`` or missing.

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

#: Normative MCP wire values (CLOUD-1607 / ADR).
FS_IDENTITY_LOCAL = "local"
FS_IDENTITY_PLANE_SPLIT = "plane_split"
FS_IDENTITY_SESSION = "session"
FS_IDENTITY_WIRE = frozenset(
    {FS_IDENTITY_LOCAL, FS_IDENTITY_PLANE_SPLIT, FS_IDENTITY_SESSION}
)

#: Evidence keys copied from MCP tool replies (CLOUD-1610).
FS_IDENTITY_EVIDENCE_KEYS = (
    "fs_identity",
    "plane_root_redacted",
    "agent_workspace_redacted",
    "fs_identity_detection",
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
    "fs_identity_plane_split_apply",
    "fs_identity_missing_apply",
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
    fs_cfg = policy.get("fs_identity") if isinstance(policy.get("fs_identity"), dict) else {}
    allowed_ids = {
        str(x).strip().lower() for x in (fs_cfg.get("allowed_for_local_bytes_apply") or [])
    }
    fs_ok = (
        FS_IDENTITY_LOCAL in allowed_ids
        and FS_IDENTITY_SESSION in allowed_ids
        and FS_IDENTITY_PLANE_SPLIT not in allowed_ids
        and fs_cfg.get("missing_is_refuse") is True
    )
    ok = (
        not missing_denies
        and len(comps) >= 10
        and "bug_fix" in classes
        and "performance_optimize" in classes
        and l5 is False
        and policy.get("ticket") == "PLATOPT-3205"
        and fs_ok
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
        "fs_identity": {
            "present": bool(fs_cfg),
            "allowed_for_local_bytes_apply": sorted(allowed_ids),
            "ok": fs_ok,
        },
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


def normalize_fs_identity(raw: Any) -> str | None:
    """Normalize an MCP / request fs_identity wire value.

    Accepts ``local``, ``plane_split`` (aliases ``split`` / ``plane``), and
    ``session``. Returns ``None`` when missing or unrecognized.
    """
    if raw is None:
        return None
    if isinstance(raw, dict):
        raw = raw.get("fs_identity")
    text = str(raw).strip().lower() if raw is not None else ""
    if not text:
        return None
    if text in ("local",):
        return FS_IDENTITY_LOCAL
    if text in ("plane_split", "split", "plane"):
        return FS_IDENTITY_PLANE_SPLIT
    if text in ("session",):
        return FS_IDENTITY_SESSION
    return None


def extract_fs_identity_from_mcp_reply(reply: dict[str, Any] | None) -> dict[str, Any]:
    """Pull CLOUD-1607 identity fields from an MCP tool reply object."""
    src = reply if isinstance(reply, dict) else {}
    out: dict[str, Any] = {}
    for key in FS_IDENTITY_EVIDENCE_KEYS:
        if key in src and src[key] is not None:
            out[key] = src[key]
    # Nested stamp used by some evidence wrappers.
    nested = src.get("fs_identity")
    if isinstance(nested, dict):
        for key in FS_IDENTITY_EVIDENCE_KEYS:
            if key in nested and key not in out and nested[key] is not None:
                out[key] = nested[key]
        if "fs_identity" in nested and not isinstance(nested.get("fs_identity"), dict):
            out["fs_identity"] = nested.get("fs_identity")
    if "fs_identity" in out:
        out["fs_identity"] = normalize_fs_identity(out["fs_identity"]) or out["fs_identity"]
    return out


def record_fs_identity_evidence(
    evidence: dict[str, Any] | None = None,
    mcp_reply: dict[str, Any] | None = None,
    **overrides: Any,
) -> dict[str, Any]:
    """Merge MCP ``fs_identity`` fields into campaign / heal evidence JSON.

    Always writes an ``fs_identity`` object (may mark ``missing: true``) so
    operators cannot silently omit the honesty stamp (CLOUD-1610).
    """
    doc: dict[str, Any] = dict(evidence or {})
    extracted = extract_fs_identity_from_mcp_reply(mcp_reply)
    for key, value in overrides.items():
        if value is not None:
            extracted[key] = value

    identity = normalize_fs_identity(extracted.get("fs_identity"))
    block: dict[str, Any] = {
        "fs_identity": identity,
        "missing": identity is None,
        "plane_root_redacted": extracted.get("plane_root_redacted"),
        "agent_workspace_redacted": extracted.get("agent_workspace_redacted"),
        "fs_identity_detection": extracted.get("fs_identity_detection"),
        "source": "mcp_reply" if mcp_reply is not None else "explicit",
    }
    # Drop null noise while keeping missing/fs_identity.
    cleaned = {
        k: v
        for k, v in block.items()
        if v is not None or k in ("fs_identity", "missing")
    }
    doc["fs_identity"] = cleaned
    if cleaned.get("plane_root_redacted") is not None:
        doc["plane_root_redacted"] = cleaned["plane_root_redacted"]
    return doc


def _requires_local_or_session_bytes(
    policy: dict[str, Any],
    req: dict[str, Any],
) -> bool:
    """Whether this apply needs agent-local or session-backed bytes."""
    if "requires_local_or_session_bytes" in req:
        return bool(req.get("requires_local_or_session_bytes"))
    if "needs_local_bytes" in req:
        return bool(req.get("needs_local_bytes"))
    if "requires_local_bytes" in req:
        return bool(req.get("requires_local_bytes"))
    fs_cfg = policy.get("fs_identity") if isinstance(policy.get("fs_identity"), dict) else {}
    if "default_requires_local_or_session_bytes" in fs_cfg:
        return bool(fs_cfg.get("default_requires_local_or_session_bytes"))
    return True


def _evaluate_fs_identity(
    policy: dict[str, Any],
    req: dict[str, Any],
) -> list[str]:
    """CLOUD-1610: refuse plane_split / missing when local/session bytes required."""
    if not _requires_local_or_session_bytes(policy, req):
        return []

    fs_cfg = policy.get("fs_identity") if isinstance(policy.get("fs_identity"), dict) else {}
    allowed = {
        str(x).strip().lower()
        for x in (
            fs_cfg.get("allowed_for_local_bytes_apply")
            or [FS_IDENTITY_LOCAL, FS_IDENTITY_SESSION]
        )
    }
    refuse_ids = {
        str(x).strip().lower()
        for x in (fs_cfg.get("refuse_identities") or [FS_IDENTITY_PLANE_SPLIT])
    }
    missing_is_refuse = fs_cfg.get("missing_is_refuse", True)
    hard_denies = set(policy.get("hard_denies") or DEFAULT_HARD_DENIES)

    raw = req.get("fs_identity")
    if raw is None and isinstance(req.get("mcp_reply"), dict):
        raw = extract_fs_identity_from_mcp_reply(req["mcp_reply"]).get("fs_identity")
    identity = normalize_fs_identity(raw)

    reasons: list[str] = []
    if identity is None:
        if missing_is_refuse and "fs_identity_missing_apply" in hard_denies:
            reasons.append("hard_deny:fs_identity_missing_apply")
        elif missing_is_refuse:
            reasons.append("fs_identity_missing")
        return reasons

    if identity in refuse_ids or identity == FS_IDENTITY_PLANE_SPLIT:
        if "fs_identity_plane_split_apply" in hard_denies:
            reasons.append("hard_deny:fs_identity_plane_split_apply")
        else:
            reasons.append("fs_identity_plane_split")
        return reasons

    if identity not in allowed:
        reasons.append(f"fs_identity_not_allowed:{identity}")
    return reasons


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
    * ``fs_identity`` — MCP reply stamp (``local`` \| ``plane_split`` \| ``session``)
    * ``mcp_reply`` — raw MCP tool reply; ``fs_identity`` extracted when unset
    * ``requires_local_or_session_bytes`` — default true; set false for
      remote-plane + committed-fixture campaigns that do not need agent bytes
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

    reasons.extend(_evaluate_fs_identity(policy, req))

    # Deduplicate while preserving order.
    seen: set[str] = set()
    ordered: list[str] = []
    for r in reasons:
        if r not in seen:
            seen.add(r)
            ordered.append(r)

    identity = normalize_fs_identity(req.get("fs_identity"))
    if identity is None and isinstance(req.get("mcp_reply"), dict):
        identity = normalize_fs_identity(
            extract_fs_identity_from_mcp_reply(req["mcp_reply"]).get("fs_identity")
        )

    allowed = not ordered
    return {
        "allowed": allowed,
        "ok": allowed,
        "reasons": ordered,
        "files": files,
        "intent_count": len(intents),
        "components": unique_components,
        "classification": classification,
        "fs_identity": identity,
        "requires_local_or_session_bytes": _requires_local_or_session_bytes(policy, req),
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
    fs_identity: str | None = None,
    mcp_reply: dict[str, Any] | None = None,
    requires_local_or_session_bytes: bool | None = None,
    **extra_flags: Any,
) -> dict[str, Any]:
    """Operator helper: preflight an intended ``run_closed_loop`` apply.

    Returns the evaluate_apply result (does not raise). Truthy hard-deny flags
    always refuse. ``force_push_main`` defaults false and refuses when true.
    CLOUD-1610: pass ``fs_identity`` (or ``mcp_reply``) so plane_split / missing
    refuse when the campaign needs local/session bytes.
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
    request: dict[str, Any] = {
        "files": files or [],
        "intents": intents or [],
        "components": components or [],
        "classification": classification,
        "flags": flags,
    }
    if fs_identity is not None:
        request["fs_identity"] = fs_identity
    if mcp_reply is not None:
        request["mcp_reply"] = mcp_reply
    if requires_local_or_session_bytes is not None:
        request["requires_local_or_session_bytes"] = requires_local_or_session_bytes
    return evaluate_apply(policy, request)
