"""CACHE-4500 gated completion-cache validate — Phase 55 (LOAD=0).

Phase 52/53/54 stay closed. CACHE-4405 stays parked. CACHE-4501 is the
ghost meter (serve nothing). CACHE-4502–4505 stay parked unless 4501
evidence has gate_pass=true. No retrieve_completion tool. No AES-GCM.
AGENT-3735: default evidence is source=mock; live is opt-in and a new file.
"""

from __future__ import annotations

import json
import os
import re
from collections.abc import Mapping
from pathlib import Path
from typing import Any

from symbotree_orchestrator.catalog import (
    is_allowed_successor_next_open,
    load_catalog,
)

EPIC = "CACHE-4500"
PHASE = 55
KERNEL_PHASE = 52
HABIT_PHASE = 53
SEMCACHE_PHASE = 54
CHILD_TICKETS = (
    "CACHE-4501",
    "CACHE-4502",
    "CACHE-4503",
    "CACHE-4504",
    "CACHE-4505",
)
GHOST = "CACHE-4501"
PARKED_ON_STOP = ("CACHE-4502", "CACHE-4503", "CACHE-4504", "CACHE-4505")
PROMOTE_MIN_N = 50
PROMOTE_MIN_WOULD_HIT_RATE = 0.25
CLAIM_BOUND = "ghost serves nothing"
SOURCE_MOCK = "mock"
SOURCE_LIVE = "live"
LIVE_MODEL_ENV = "SYMBOTREE_LIVE_MODEL"
MOCK_N = 26
MOCK_HITS = 4

REQUIRED_DOCS = (
    Path("docs/project-files/20-semcache/CACHE-4500-gated-completion-epic.md"),
    Path("docs/project-files/20-semcache/CACHE-4501-ghost-completion-meter.md"),
    Path("docs/project-files/20-semcache/CACHE-4502-completion-store.md"),
    Path("docs/project-files/20-semcache/CACHE-4503-exact-only-serve.md"),
    Path("docs/project-files/20-semcache/CACHE-4504-byte-invalidation.md"),
    Path("docs/project-files/20-semcache/CACHE-4505-no-new-mcp-tool.md"),
    Path("docs/project-files/20-semcache/CACHE-4405-embedding-ninth-park.md"),
)
EVIDENCE_4501 = Path(
    "docs/project-files/20-semcache/CACHE-4501-ghost-completion-meter-evidence.json"
)
LIVE_EVIDENCE_4501 = Path(
    "docs/project-files/20-semcache/CACHE-4501-ghost-completion-meter-evidence-live.json"
)
PARSE_EPOCH = Path("crates/symbotree-daemon/src/parse_epoch.rs")
MCP_RS = Path("crates/symbotree-daemon/src/mcp.rs")
ALLOWLIST = Path("crates/symbotree-daemon/src/allowlist.rs")

BANNED_DEP_PATTERNS = (r"\baes-gcm\b", r"\baes_gcm\b")
BANNED_TOOL_NAMES = (
    "retrieve_completion",
    "semantic_search",
    "retrieve_blob",
    "fuzzy_cache",
    "embed_context",
)
FIRST_PARTY_MANIFEST_GLOBS = (
    "Cargo.toml",
    "crates/*/Cargo.toml",
)


def _repo_root(start: Path | None = None) -> Path:
    cur = (start or Path.cwd()).resolve()
    for candidate in [cur, *cur.parents]:
        if (candidate / "agents" / "tickets.yaml").is_file():
            return candidate
    return cur


def ghost_meter_source(environ: Mapping[str, str] | None = None) -> str:
    """Fail-closed: unset / 0 / false → mock. `1` / true / on / yes → live label."""
    env = os.environ if environ is None else environ
    raw = str(env.get(LIVE_MODEL_ENV) or "").strip().lower()
    if raw in ("1", "true", "on", "yes"):
        return SOURCE_LIVE
    return SOURCE_MOCK


def _scan_banned_deps(root: Path) -> list[str]:
    hits: list[str] = []
    combined = re.compile("|".join(BANNED_DEP_PATTERNS))
    for glob in FIRST_PARTY_MANIFEST_GLOBS:
        for path in root.glob(glob):
            text = path.read_text(encoding="utf-8")
            if combined.search(text):
                hits.append(path.as_posix())
    return hits


def verify_completion_cache(
    root: Path | None = None,
    *,
    ticket_id: str | None = None,
) -> dict[str, Any]:
    root = _repo_root(root)
    errors: list[str] = []

    if ticket_id and ticket_id not in {EPIC, *CHILD_TICKETS}:
        return {
            "ok": False,
            "epic": EPIC,
            "errors": [f"unexpected_ticket:{ticket_id}"],
        }

    missing = [p.as_posix() for p in REQUIRED_DOCS if not (root / p).is_file()]
    if missing:
        errors.append(f"missing_docs:{missing}")

    epic_path = root / REQUIRED_DOCS[0]
    epic_txt = epic_path.read_text(encoding="utf-8") if epic_path.is_file() else ""
    for name in (
        "ghost_completion_meter",
        "completion_store",
        "exact_only_serve",
        "byte_invalidation",
        "no_new_mcp_tool",
    ):
        if name not in epic_txt:
            errors.append(f"epic_missing_catechism_name:{name}")

    catalog = load_catalog(root)
    nxt52 = catalog.next_open(KERNEL_PHASE)
    nxt53 = catalog.next_open(HABIT_PHASE)
    nxt54 = catalog.next_open(SEMCACHE_PHASE)
    nxt55 = catalog.next_open(PHASE)
    nxt = catalog.next_open()
    if nxt52 is not None:
        errors.append(f"next_open_52_not_empty:{nxt52.id}")
    if nxt53 is not None:
        errors.append(f"next_open_53_not_empty:{nxt53.id}")
    if nxt54 is not None:
        errors.append(f"next_open_54_not_empty:{nxt54.id}")
    parked_4405 = catalog.get("CACHE-4405")
    if parked_4405 is None or not parked_4405.is_parked:
        errors.append("CACHE-4405_must_stay_parked")
    if nxt54 is not None and nxt54.id == "CACHE-4405":
        errors.append("parked_CACHE-4405_must_not_be_next_open")

    t4500 = catalog.get(EPIC)
    t4501 = catalog.get(GHOST)
    if t4500 is None or not t4500.is_done:
        errors.append("CACHE-4500_not_implemented")
    if t4501 is None or not t4501.is_done:
        errors.append("CACHE-4501_not_implemented")

    evidence_path = root / EVIDENCE_4501
    evidence: dict[str, Any] = {}
    if not evidence_path.is_file():
        errors.append("missing_4501_evidence")
        gate_pass = False
        n = 0
        hits = 0
        would_hit_rate = 0.0
        source = None
    else:
        evidence = json.loads(evidence_path.read_text(encoding="utf-8"))
        n = int(evidence.get("n") or 0)
        would_hit_rate = float(evidence.get("would_hit_rate") or 0.0)
        gate_pass = bool(evidence.get("gate_pass"))
        hits = int(evidence.get("hits") or 0)
        source = evidence.get("source")
        if source not in (SOURCE_MOCK, SOURCE_LIVE):
            errors.append("4501_source_must_be_mock_or_live")
        if source != SOURCE_MOCK:
            errors.append("4501_default_evidence_must_stay_source_mock")
        if n != MOCK_N or hits != MOCK_HITS:
            errors.append(f"4501_mock_soak_rewritten:n={n} hits={hits}")
        if evidence.get("claim_bound") != CLAIM_BOUND:
            errors.append("4501_claim_bound_mismatch")
        if evidence.get("ticket") != GHOST:
            errors.append("4501_evidence_ticket_mismatch")
        if evidence.get("mcp_tools_new") not in (0, None):
            errors.append("4501_mcp_tools_new_nonzero")
        if evidence.get("error_id_cap") not in (20, None):
            errors.append("4501_error_id_cap")
        named = evidence.get("promote_threshold") or {}
        if int(named.get("min_n") or 0) != PROMOTE_MIN_N:
            errors.append("4501_promote_min_n_mismatch")
        if float(named.get("min_would_hit_rate") or 0.0) != PROMOTE_MIN_WOULD_HIT_RATE:
            errors.append("4501_promote_min_rate_mismatch")
        computed = n >= PROMOTE_MIN_N and would_hit_rate >= PROMOTE_MIN_WOULD_HIT_RATE
        if gate_pass != computed:
            errors.append(
                f"4501_gate_pass_mismatch:gate_pass={gate_pass} computed={computed}"
            )

    live_path = root / LIVE_EVIDENCE_4501
    if live_path.is_file():
        live = json.loads(live_path.read_text(encoding="utf-8"))
        if live.get("source") != SOURCE_LIVE:
            errors.append("4501_live_evidence_must_be_source_live")
        if live.get("ticket") != GHOST:
            errors.append("4501_live_evidence_ticket_mismatch")
        if live_path.resolve() == (root / EVIDENCE_4501).resolve():
            errors.append("4501_live_evidence_must_be_a_new_file")

    for kid in PARKED_ON_STOP:
        t = catalog.get(kid)
        if t is None:
            errors.append(f"missing_{kid}")
            continue
        if gate_pass:
            if kid == "CACHE-4502" and not t.needs_work:
                errors.append("CACHE-4502_must_be_next_open_on_gate_pass")
        elif not t.is_parked:
            errors.append(f"{kid}_must_stay_parked_when_gate_pass_false")

    global_id = None if nxt is None else nxt.id
    next_55 = None if nxt55 is None else nxt55.id
    if gate_pass:
        if next_55 != "CACHE-4502" or global_id != "CACHE-4502":
            errors.append(f"next_open_must_be_CACHE-4502_on_gate_pass:{global_id}")
    else:
        if next_55 is not None:
            errors.append(f"next_open_55_must_be_empty_at_meter_stop:{next_55}")
        if global_id is not None and str(global_id).startswith("CACHE-45"):
            errors.append(f"next_open_global_must_not_unpark_4502:{global_id}")
        elif global_id is not None and not is_allowed_successor_next_open(global_id):
            errors.append(f"next_open_global_must_be_empty_or_successor_at_meter_stop:{global_id}")

    pe = root / PARSE_EPOCH
    if pe.is_file():
        pe_txt = pe.read_text(encoding="utf-8")
        for needle in (
            "fn observe_ghost_completion",
            "fn ghost_completion_key",
            "fn ghost_meter_source",
            "CACHE_4501_CLAIM_BOUND",
            "ghost serves nothing",
            "SYMBOTREE_LIVE_MODEL",
            "GHOST_METER_SOURCE_MOCK",
            "GHOST_METER_SOURCE_LIVE",
        ):
            if needle not in pe_txt:
                errors.append(f"4501_parse_epoch_missing:{needle}")
        if "retrieve_completion" in pe_txt:
            errors.append("4501_invented_retrieve_completion")
        if "aes-gcm" in pe_txt or "aes_gcm" in pe_txt:
            errors.append("4501_parse_epoch_aes_gcm")
        if "ChaCha20Poly1305" in pe_txt:
            errors.append("4501_must_not_write_ciphertext")
    else:
        errors.append("missing_parse_epoch")

    mcp = root / MCP_RS
    if mcp.is_file():
        mcp_txt = mcp.read_text(encoding="utf-8")
        for name in BANNED_TOOL_NAMES:
            if f'name: "{name}"' in mcp_txt or f"name: '{name}'" in mcp_txt:
                errors.append(f"banned_mcp_tool:{name}")

    allowlist = root / ALLOWLIST
    if allowlist.is_file():
        allow_txt = allowlist.read_text(encoding="utf-8")
        for name in BANNED_TOOL_NAMES:
            if name in allow_txt:
                errors.append(f"banned_allowlist_tool:{name}")

    dep_hits = _scan_banned_deps(root)
    if dep_hits:
        errors.append(f"banned_dep_manifest:{dep_hits}")

    if not is_allowed_successor_next_open(global_id):
        errors.append(f"successor_prefix_rejected:{global_id}")
    if not is_allowed_successor_next_open("CACHE-4501"):
        errors.append("successor_prefix_missing_CACHE-45")

    ok = not errors
    return {
        "ok": ok,
        "epic": EPIC,
        "phase": PHASE,
        "ticket_id": ticket_id or EPIC,
        "ghost": GHOST,
        "next_open_52": None if nxt52 is None else nxt52.id,
        "next_open_53": None if nxt53 is None else nxt53.id,
        "next_open_54": None if nxt54 is None else nxt54.id,
        "next_open_55": next_55,
        "next_open_global": global_id,
        "n": n,
        "hits": hits,
        "would_hit_rate": would_hit_rate,
        "gate_pass": gate_pass,
        "source": source,
        "live_model_env": LIVE_MODEL_ENV,
        "claim_bound": CLAIM_BOUND,
        "mcp_tools_new": 0,
        "error_id_cap": 20,
        "errors": errors,
    }


def write_completion_cache_evidence(root: Path | None = None) -> Path:
    root = _repo_root(root)
    result = verify_completion_cache(root, ticket_id=EPIC)
    out = root / "docs/project-files/20-semcache/CACHE-4500-charter-evidence.json"
    out.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return out
