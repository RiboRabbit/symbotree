"""AGENT-3703 mission compiler — Python orchestrator mirror.

Mirrors Rust `symbotree_daemon::mission_compiler` reply shape for Cursor skill /
LangGraph consumers. Prefers invoking the Rust bin when available; falls back to
an equivalent SelectPlaybook + MissionStep implementation so unit tests stay
offline.

MCP tool `mission` is NOT registered (mcp_tools_new=0). Unlock
`human_unlock_3702_mcp_mission` only documents the refuse path.
AGENT-3742: PLAYBOOKS first-call matcher sidecar (not a 21st playbook).
"""

from __future__ import annotations

import json
import os
import re
import subprocess
from pathlib import Path
from typing import Any

TICKET = "AGENT-3703"
COMPILER_ORIGIN = "AGENT-3702"
EPIC = "AGENT-3700"
UNLOCK_ID = "human_unlock_3702_mcp_mission"
UNLOCK_ENV = "SYMBOTREE_HUMAN_UNLOCK_3702_MCP_MISSION"
UNLOCK_ARTIFACT_REL = ".symbotree/human_unlock_3702_mcp_mission.json"
MAX_PLAYBOOKS = 32
ALPHA, BETA, GAMMA = 1.0, 50.0, 200.0
MATURITY_SHA256_PIN = (
    "5e29a6ec6683c666280204915ad7a77b70ca7ee23de2606e7d30263a996bc5d2"
)
MATURITY_CONTENT_HASH = (
    "57319b315ba20d4fe6f2178dae4e0cbab68f4ce60e3ae92dbd416dc23de5a740"
)
LAND_ON_KNOWN_DELTA_J_FLOOR = 1154.0
# AGENT-3732: measured land budget that still leaves ≥1 hub after schema headroom.
LAND_HUB_FLOOR_TOKENS = 3656
# CTXPACK-1802 R1b: first packed reply carries ~1941 schema-prefix tokens.
R1B_RAW_TOKEN_FLOOR = 2300
COMPREHEND_PACK_J = 80.0
COMPREHEND_R1B_J = 30.0
CONTINUATION_J_HAT = 20.0
CONTINUATION_TICKET = "AGENT-3717"
# AGENT-3741: frozen compact-hint bound (daemon default pack budget). Do not SGD.
PHASE_BOUNDARY_COMPACT_TOKEN_BOUND = 8000
# WORLD-4010 §3.10 mapping. Advisory English; Fluency does not compact the host.
PHASE_BOUNDARY_COMPACT_HINT = (
    "compact: phase boundary; reuse digest_id; do not re-land."
)
# AGENT-3742: committed PLAYBOOKS first-call matcher sidecar (ECC hooks.metadata analog).
PLAYBOOKS_FINGERPRINT_TICKET = "AGENT-3742"
PLAYBOOKS_FINGERPRINT_SIDECAR_REL = (
    "docs/project-files/16-agent-fluency/AGENT-3742-playbooks-fingerprint.json"
)
_MATCHER_STRIP = {
    "note",
    "path",
    "paths",
    "hash",
    "node_id",
    "world_id",
    "from",
    "to",
    "focus",
    "since",
    "media_patch",
    "splice_ir",
    "target_name",
}
_MATCHER_NAME_REQUIRED = {"name"}

# Phase-0/1 optimal J from COGARCH-3525 / AGENT-3703 agent_tool_paths.
_OPT_J = {
    "locate_edit_known_symbol": 120.0 + 50.0 * 2.0,  # 220
    "locate_known_symbol": 80.0 + 50.0 * 1.0,  # 130
    "explore_unknown_crate": (1104.0 + 419.0) + 50.0 * 2.0,  # 1623
    "heavy_roam_explore": (1104.0 + 853.0) + 50.0 * 2.0,  # 2057
    "heal_sast_known_file": 40.0 + 50.0 * 2.0,  # 140
    "sast_known_file": 40.0 + 50.0 * 1.0,  # 90
    "heal_queue_drain": 20.0 + 50.0 * 1.0,  # 70
    "world_navigate": 2070.0 + 50.0 * 4.0,  # 2270
    "closed_loop_status": 80.0 + 50.0 * 2.0,  # 180
    "resume_null_delta": 50.0 + 50.0 * 1.0,  # 100
}

_PLAYBOOKS: list[dict[str, Any]] = [
    {
        "id": "locate_edit_known_symbol",
        "maturity": "full",
        "steps": ["INIT", "LOC", "READ", "DONE"],
        "stop_when": "hash_match_count checked; edit bytes in hand (node_id unique)",
        "refuse_if": [
            "pack_context mode=land",
            "pack_context mode=roam",
            "bare query_ast_node without name",
        ],
        "j_hat": _OPT_J["locate_edit_known_symbol"],
    },
    {
        "id": "locate_known_symbol",
        "maturity": "full",
        "steps": ["INIT", "LOC", "DONE"],
        "stop_when": "named match returned; Loc only — no land; edit not yet",
        "refuse_if": [
            "pack_context mode=land",
            "bare query_ast_node without name",
        ],
        "j_hat": _OPT_J["locate_known_symbol"],
    },
    {
        "id": "comprehend_known_file",
        "maturity": "full",
        "steps": ["INIT", "READ", "DONE"],
        "stop_when": "pack_context mode=comprehend on the source FILE; never land; no nameless query",
        "refuse_if": [
            "pack_context mode=land",
            "pack_context mode=roam",
            "pack_context mode=edit without node_id",
            "query_ast_node without name (path-only index dump)",
        ],
        "j_hat": COMPREHEND_PACK_J,
    },
    {
        "id": "council_design",
        "maturity": "full",
        "steps": ["INIT", "READ", "DONE"],
        "stop_when": "pack_context mode=comprehend on bound FILE; query only if ::name; never land; never surgery; upgrade path = ponytail_implement / Job A after a new implement/edit goal",
        "refuse_if": [
            "pack_context mode=land when lexicon or FILE bound",
            "pack_context mode=roam",
            "execute_ast_surgery",
            "steal Job A edit path::name",
            "steal Mut K_core kind",
            "steal Ponytail implement/yagni",
            "steal Read comprehend/understand",
        ],
        "j_hat": 90.0,
    },
    {
        "id": "explore_unknown_crate",
        "maturity": "full",
        "steps": ["INIT", "NAV", "LOC", "READ", "DONE"],
        "stop_when": "hub/path identified; do not re-land",
        "refuse_if": [
            "blank world_id",
            "land budget_tokens<3656",
            "roam focus=directory",
            "roam <source_FILE_not_directory>",
        ],
        "j_hat": _OPT_J["explore_unknown_crate"],
    },
    {
        "id": "heavy_roam_explore",
        "maturity": "full",
        "steps": ["INIT", "NAV", "LOC", "READ", "DONE"],
        "stop_when": "heavy roam (T≈853) horizon; do not re-land; outlier must not flip suite median",
        "refuse_if": [
            "blank world_id",
            "land budget_tokens<3656",
            "roam focus=directory",
        ],
        "j_hat": _OPT_J["heavy_roam_explore"],
    },
    {
        "id": "world_navigate",
        "maturity": "full",
        "steps": ["INIT", "NAV", "LOC", "READ", "DONE"],
        "stop_when": "probe k=1 corridor; full_dest_dump=false; evolve not re-land",
        "refuse_if": [
            "land budget_tokens<3656",
            "roam focus=directory",
            "blank world_id",
        ],
        "j_hat": _OPT_J["world_navigate"],
    },
    {
        "id": "sast_known_file",
        "maturity": "full",
        "steps": ["INIT", "LOC", "READ", "DONE"],
        "stop_when": "SARIF/findings returned; skip land",
        "refuse_if": ["pack_context mode=land before sast"],
        "j_hat": _OPT_J["sast_known_file"],
    },
    {
        "id": "heal_queue_drain",
        "maturity": "full",
        "steps": ["INIT", "LOC", "READ", "DONE"],
        "stop_when": "heal queue listed; skip land",
        "refuse_if": ["pack_context mode=land before heal"],
        "j_hat": _OPT_J["heal_queue_drain"],
    },
    {
        "id": "heal_sast_known_file",
        "maturity": "full",
        "steps": ["INIT", "LOC", "READ", "DONE"],
        "stop_when": "scan/heal aggregates returned; skip land",
        "refuse_if": ["pack_context mode=land before sast/heal"],
        "j_hat": _OPT_J["heal_sast_known_file"],
    },
    {
        "id": "closed_loop_status",
        "maturity": "full",
        "steps": ["INIT", "LOC", "READ", "DONE"],
        "stop_when": "status honesty; never apply by default",
        "refuse_if": ["run_closed_loop apply without verify bundle"],
        "j_hat": _OPT_J["closed_loop_status"],
    },
    {
        "id": "resume_null_delta",
        "maturity": "full",
        "steps": ["INIT", "NAV", "READ", "DONE"],
        "stop_when": "evolve patch applied or null-delta; never_reland",
        "refuse_if": ["full re-land on resume", "blank world_id"],
        "j_hat": _OPT_J["resume_null_delta"],
    },
    {
        "id": "ponytail_implement",
        "maturity": "full",
        "steps": ["INIT", "LOC", "READ", "DONE"],
        "stop_when": "reuse query→pack comprehend; never land; never surgery-first; upgrade path = Job A / mutate_via_template after the ladder",
        "refuse_if": [
            "pack_context mode=land",
            "pack_context mode=roam",
            "execute_ast_surgery before reuse query+comprehend",
            "steal Job A edit path::name",
            "steal Mut K_core kind",
            "steal explore product-ask / Read comprehend",
        ],
        "j_hat": 240.0,
    },
    {
        "id": "mutate_via_template",
        "maturity": "full",
        "steps": ["INIT", "LOC", "READ", "MUT", "DONE"],
        "stop_when": "query→edit-pack→execute_ast_surgery K_core dry_run; apply only after verify_passed",
        "refuse_if": [
            "freeform file dump as Mut authority",
            "land/roam before Mut on known path::name",
            "lockfile mutate",
            "applied=true on Deny/dry_run",
            "prefer this rail when a K_core kind exists (else novel_splice)",
        ],
        "j_hat": 270.0,
    },
    {
        "id": "greenfield_inject",
        "maturity": "full",
        "steps": ["INIT", "MUT", "LOC", "READ", "DONE"],
        "stop_when": "create→query→edit; evolve added≥1; never_reland",
        "refuse_if": [
            "path escape / leave-repo",
            "overwrite existing without lease",
            "freeform file dump as New authority",
        ],
        "j_hat": 280.0,
    },
    {
        "id": "novel_splice",
        "maturity": "full",
        "steps": ["INIT", "MUT", "DONE"],
        "stop_when": "IR→CST→H_struct RT→SMT→splice; repair≤3; Deny⇒rollback",
        "refuse_if": [
            "freeform file dump as Mut authority",
            "prefer K_core template when kind exists (e.g. RawSQL→parameterized_query)",
            "applied=true on Deny/dry_run",
        ],
        "j_hat": 520.0,
    },
    {
        "id": "non_ast_adapt",
        "maturity": "full",
        "steps": ["INIT", "MUT", "DONE"],
        "stop_when": "adapter patch→schema/heading verify; lockfile refuse=1.0; ∑c+c_m≤B",
        "refuse_if": [
            "freeform whole-file dump as NonAst Mut authority",
            "lockfile mutate (Cargo.lock/package-lock/poetry.lock/yarn.lock/pnpm-lock/go.sum)",
            "JSON-patch on AST source (.rs/.py/…); prefer K_core/ast_splice_v1",
            "AST splice on media/lockfile paths",
            "applied=true on Deny/dry_run/schema_miss/path_escape",
        ],
        "j_hat": 340.0,
    },
    {
        "id": "scheduled_e_infinity_soak",
        "maturity": "full",
        "steps": ["INIT", "NAV", "LOC", "READ", "DONE"],
        "stop_when": "cum_hub_cov>=0.45 OR L_bar>tau_L honest abort; max 8 scheduled turns; meets_floor truthful",
        "refuse_if": [
            "known path::name (Job A) — use locate_edit; do not soak forever",
            "double-count hub ids / fake meets_floor",
            "ignore overload abort",
            "blank world_id",
            "land budget_tokens<3656",
        ],
        "j_hat": 2800.0,
    },
    {
        "id": "verify_on_apply",
        "maturity": "full",
        "steps": ["INIT", "VER", "DONE"],
        "stop_when": "Verify pass ⇒ admit durable apply; Verify fail/timeout ⇒ applied=0 escape=0",
        "refuse_if": [
            "apply without Verify",
            "soft-admit on Verify timeout",
            "claim escape=0 without suite evidence",
        ],
        "j_hat": 160.0,
    },
    {
        "id": "l5_promote_human",
        "maturity": "full",
        "steps": ["INIT", "VER", "LOC", "READ", "DONE"],
        "stop_when": "promote_ready only under human_unlock_3710_l5 ∧ verify ∧ CI ∧ lease+OVERSEER ∧ ¬fixture; never auto-merge main",
        "refuse_if": [
            "unlock absent ⇒ promote_ready",
            "fixture-only corpus ⇒ promote_ready",
            "auto-merge / force-push main",
            "bypass AGENT-3709 Verify fail-closed",
        ],
        "j_hat": 175.0,
    },
]

assert len(_PLAYBOOKS) <= MAX_PLAYBOOKS



def weight_source() -> str:
    return f"calibrated:{MATURITY_CONTENT_HASH}"


def parse_path_name(goal: str) -> tuple[str | None, str | None]:
    trimmed = goal.strip()
    if not trimmed:
        return None, None
    if "::" in trimmed:
        left, right = trimmed.rsplit("::", 1)
        left = re.sub(r"^(edit|Edit)\s+", "", left.strip())
        path = left.split()[-1] if left.split() else left
        name = right.strip().split()[0] if right.strip() else ""
        if path and name:
            return path, name
    return parse_source_path(trimmed), _search_name_from_goal(trimmed)


_SOURCE_EXTS = (
    ".rs",
    ".c",
    ".h",
    ".cc",
    ".cpp",
    ".cxx",
    ".hpp",
    ".py",
    ".js",
    ".ts",
    ".jsx",
    ".tsx",
    ".java",
    ".go",
)
_SOURCE_EXT_RE = re.compile(
    r"(?i)(?<![A-Za-z0-9_./~-])((?:[\w.~-]+/)*[\w.-]+\.(?:rs|c|h|cc|cpp|cxx|hpp|py|js|ts|jsx|tsx|java|go))\b"
)


def parse_source_path(goal: str) -> str | None:
    for m in _SOURCE_EXT_RE.finditer(goal):
        p = m.group(1)
        if "::" not in p and "://" not in p:
            return p
    return lexicon_path_from_goal(goal)


# AGENT-3721 Phase 1: product-term → source FILE. Explicit source tokens win.
# Word-boundary via _contains_word. First hit wins. |L|<=64.
PRODUCT_TERM_LEXICON: tuple[tuple[str, str], ...] = (
    ("fluency", "crates/symbotree-daemon/src/mission_compiler.rs"),
    ("playbook", "crates/symbotree-daemon/src/mission_compiler.rs"),
    ("pack_context", "crates/symbotree-daemon/src/platform.rs"),
    ("ctxpack", "crates/symbotree-daemon/src/platform.rs"),
    ("allowlist", "crates/symbotree-daemon/src/allowlist.rs"),
    ("world", "crates/symbotree-daemon/src/world.rs"),
    ("heal", "crates/symbotree-daemon/src/platform.rs"),
    ("sast", "crates/symbotree-daemon/src/platform.rs"),
    ("surgery", "crates/symbotree-daemon/src/platform.rs"),
    ("soak", "crates/symbotree-daemon/src/e_infinity_cov.rs"),
    ("daemon", "crates/symbotree-daemon/src/lib.rs"),
    ("closed_loop", "crates/symbotree-bootstrap/src/lib.rs"),
    ("toolset", "crates/symbotree-toolset/src/lib.rs"),
)
assert len(PRODUCT_TERM_LEXICON) <= 64


def lexicon_path_from_goal(goal: str) -> str | None:
    hit = _lexicon_hit(goal)
    return hit[1] if hit else None


def _contains_word(hay: str, word: str) -> bool:
    return re.search(rf"(?<![\w/._-]){re.escape(word)}(?![\w/._-])", hay) is not None


K_CORE_KIND_TOKENS = (
    "parameterized_query",
    "secure_copy",
    "secure_alloc",
    "risk_guard",
    "secure_node",
    "heal_off_by_one",
)

KEEP_SELECTED_ON_KNOWN = frozenset(
    {
        "locate_known_symbol",
        "comprehend_known_file",
        "council_design",
        "ponytail_implement",
        "mutate_via_template",
        "novel_splice",
        "non_ast_adapt",
        "greenfield_inject",
        "verify_on_apply",
    }
)


def _k_core_kind_from_goal(goal: str) -> str | None:
    lower = goal.lower()
    for k in K_CORE_KIND_TOKENS:
        if k in lower:
            return k
    return None


def _comprehend_intent(g: str) -> bool:
    """Natural-language Read/Nav.

    No path::name → explore. Known path::name without edit/fix/patch →
    locate_known_symbol (never land, never Job A edit-pack). Source FILE
    without ::name → comprehend_known_file. Does not steal Mut.
    """
    return any(
        k in g
        for k in (
            "understand",
            "explain",
            "how does",
            "how do ",
            "what is",
            "what are",
            "use case",
            "use-case",
            "usecase",
            "benefits",
            "summarize",
            "describe",
            "overview",
            "walk through",
            "walkthrough",
            "tell me about",
            "look at",
            "inspect",
            "see how",
            "why is",
            "why does",
            "analyze",
            "audit",
            "compare",
            "document ",
            "read ",
            "show ",
            "compact",
        )
    ) or (
        "review" in g
        and "security-review" not in g
        and "code-review" not in g
        and "/security-review" not in g
        and "/code-review" not in g
    ) or g.startswith(("read ", "show ")) or (
        g.startswith("how ") and "how should we" not in g
    ) or g in ("read", "show")


def _improve_intent(g: str) -> bool:
    return any(k in g for k in ("improve", "make better", "optimize", "refactor"))


def _heavy_roam_intent(g: str) -> bool:
    return "heavy roam" in g or "roam world.rs" in g


def _world_navigate_intent(g: str) -> bool:
    return any(k in g for k in ("navigate", "travel", "probe", "path to")) or (
        "roam" in g and not _heavy_roam_intent(g)
    )


# AGENT-3740: connect/trace/between with two names. Reuses world_navigate
# travel emission as query×2 then mode=travel. Catalog |P| stays ≤32.
_GRAPH_PATH_STOP = frozenset(
    {
        "how",
        "does",
        "do",
        "did",
        "the",
        "a",
        "an",
        "to",
        "from",
        "and",
        "between",
        "connect",
        "connects",
        "connected",
        "connecting",
        "connection",
        "trace",
        "traces",
        "traced",
        "tracing",
        "path",
        "reach",
        "reaches",
        "reached",
        "reaching",
        "in",
        "of",
        "for",
        "with",
        "into",
        "onto",
        "via",
        "than",
        "or",
        "as",
        "on",
        "at",
        "by",
        "not",
        "is",
        "are",
        "was",
        "were",
        "be",
        "this",
        "that",
        "these",
        "those",
        "please",
        "show",
        "me",
        "us",
        "what",
        "which",
        "where",
        "when",
        "why",
        "can",
        "could",
        "would",
        "should",
        "we",
        "i",
        "you",
        "it",
    }
)


def _graph_path_link_intent(g: str) -> bool:
    return any(
        k in g
        for k in ("connect", "trace", "between", "path from", "reach")
    )


def _graph_path_steal_guard(g: str) -> bool:
    if _mutate_template_intent(g) or _ponytail_intent(g):
        return True
    if _design_intent(g) and not _comprehend_intent(g):
        return True
    if _search_name_from_goal(g):
        return True
    p, n = parse_path_name(g)
    return bool(p and n and _edit_intent(g) and not _comprehend_intent(g))


def _graph_path_token(seed: str) -> tuple[str | None, str] | None:
    tok = seed.strip(".,;!?()[]{}'\"`")
    if not tok:
        return None
    if "::" in tok:
        path, name = tok.split("::", 1)
        name = name.strip(".,;!?()[]{}'\"`")
        if path and name:
            return path, name
        return None
    if not all(c.isalnum() or c == "_" for c in tok):
        return None
    if not (tok[0].isalpha() or tok[0] == "_"):
        return None
    if tok.lower() in _GRAPH_PATH_STOP:
        return None
    return None, tok


def _graph_path_endpoints(goal: str) -> tuple[tuple[str | None, str], tuple[str | None, str]] | None:
    found: list[tuple[str | None, str]] = []
    for seed in goal.split():
        ep = _graph_path_token(seed)
        if ep and ep not in found:
            found.append(ep)
    if len(found) >= 2:
        return found[0], found[1]
    return None


def _graph_path_intent(g: str) -> bool:
    lower = g.lower()
    return (
        _graph_path_link_intent(lower)
        and not _graph_path_steal_guard(lower)
        and _graph_path_endpoints(g) is not None
    )


def _ir_graph_path(ir: dict[str, Any]) -> bool:
    return bool((ir.get("signals") or {}).get("graph_path"))


def _travel_token(ep: tuple[str | None, str]) -> str:
    path, name = ep
    return f"{path}::{name}" if path else name


def _keep_selected_on_known(pid: str, goal: str) -> bool:
    return pid in KEEP_SELECTED_ON_KNOWN or (
        pid == "world_navigate" and _graph_path_intent(goal)
    )


def _edit_intent(g: str) -> bool:
    return any(
        k in g for k in ("edit", "mutate", "change", "fix", "patch", "rewrite")
    ) or _improve_intent(g)


def _greenfield_intent(g: str) -> bool:
    return any(
        k in g
        for k in (
            "greenfield",
            "fileroot",
            "crate root",
            "crateroot",
            "new file",
            "new module",
            "create module",
            "empty module",
        )
    ) or ("create" in g and "file" in g)


def _non_ast_intent(g: str) -> bool:
    return any(
        k in g
        for k in (
            "non-ast",
            "non_ast",
            "json patch",
            "yaml patch",
            "markdown splice",
            "heading hub",
            "media adapter",
            "rfc6902",
            "lockfile refuse",
        )
    )


def _negated_implement(g: str) -> bool:
    """AGENT-3731: adjacent negation of implement is not Ponytail-strong."""
    return (
        "do not implement" in g
        or "never implement" in g
        or "don't implement" in g
        or "dont implement" in g
    )


def _ponytail_strong(g: str) -> bool:
    return (
        (_contains_word(g, "implement") and not _negated_implement(g))
        or "yagni" in g
        or "shortest diff" in g
        or "shortest working diff" in g
        or "lazy senior" in g
        or "/simplify" in g
    )


def _ponytail_intent(g: str) -> bool:
    soft = "ponytail" in g
    return (
        (_ponytail_strong(g) or (soft and not _comprehend_intent(g) and not _improve_intent(g)))
        and not _mutate_template_intent(g)
        and not _greenfield_intent(g)
        and not _non_ast_intent(g)
    )


def _mutate_template_intent(g: str) -> bool:
    lower = g.lower()
    if _comprehend_intent(lower):
        return False
    return _k_core_kind_from_goal(g) is not None or any(
        k in lower
        for k in (
            "mutate_via_template",
            "mutate via template",
            "k_core template",
            "via k_core",
        )
    )


def _face_shape(prompt_ir: Any) -> str:
    signals = prompt_ir.get("signals") if isinstance(prompt_ir, dict) else None
    if not isinstance(signals, dict):
        return "plain"
    if signals.get("xml_tools"):
        return "xml_shaped"
    if signals.get("skill"):
        return "skill_first"
    return "plain"


def _face_next_move(calls: Any) -> str:
    if not isinstance(calls, list) or not calls:
        return "Stop. No next tool call."
    first = calls[0] if isinstance(calls[0], dict) else {}
    tool = str(first.get("tool") or "")
    args = first.get("arguments") if isinstance(first.get("arguments"), dict) else {}
    mode = args.get("mode")
    path = args.get("path")
    name = args.get("name")
    parts = [f"Call {tool}"]
    if mode:
        parts.append(f"mode={mode}")
    if path:
        parts.append(f"path={path}")
    if name:
        parts.append(f"name={name}")
    s = " ".join(parts) + "."
    if tool == "pack_context" and mode != "edit":
        s += " Do not land. Do not surgery."
    if len(calls) > 1:
        s += " Then follow remaining next_calls in order."
    return s


def _face_recovery_plain(hint: Any) -> str:
    if isinstance(hint, dict):
        note = hint.get("note")
        if isinstance(note, str) and note:
            return note
        action = hint.get("action")
        if action == "stop":
            return "Stop. Playbook next_calls are exhausted."
        if isinstance(action, str) and action:
            return f"Recovery action: {action}."
    return "Follow refuse_if and recovery_hint. Do not retry the same payload."


def _face_envelope(reply: dict[str, Any]) -> dict[str, Any]:
    """AGENT-3722: first-party Face. Derived; never a playbook or next_calls row."""
    shape = _face_shape(reply.get("prompt_ir"))
    hint = reply.get("recovery_hint") if isinstance(reply.get("recovery_hint"), dict) else {}
    if hint.get("action") == "r1b_cheap_first":
        path = hint.get("path") or "the source FILE"
        next_move_plain = (
            f"Raw-read {path} (CTXPACK-1802 R1b: cheaper than pack+schema prefix). "
            "Do not call pack_context."
        )
    else:
        next_move_plain = _face_next_move(reply.get("next_calls"))
    if hint.get("phase_boundary_compact") is True:
        next_move_plain = f"{next_move_plain} {PHASE_BOUNDARY_COMPACT_HINT}"
    playbook_id = reply.get("playbook_id")
    j_estimate = reply.get("j_estimate")
    if playbook_id is not None and j_estimate is not None:
        why = f"{playbook_id} Ĵ={j_estimate}. Follow next_calls; do not invent a parallel graph."
    elif playbook_id is not None:
        why = f"{playbook_id}. Follow next_calls; do not invent a parallel graph."
    else:
        why = "Follow next_calls or stop. Do not invent a parallel graph."
    upgrade = hint.get("upgrade_path")
    if shape == "xml_shaped":
        markup = f"<next_call>{next_move_plain}</next_call>"
    elif shape == "skill_first":
        markup = (
            "cargo run -p symbotree-daemon --bin symbotree-mission-compiler -- compile --goal \"…\""
        )
    else:
        markup = None
    return {
        "name": "Fluency",
        "role": "compiler_colleague",
        "next_move_plain": next_move_plain,
        "why_this_j": why,
        "recovery_plain": _face_recovery_plain(hint),
        "shape": shape,
        "upgrade_path": upgrade,
        "next_move_markup": markup,
        "lower": _face_lower(reply),
    }


_FACE_CHEAPER_IF_EXPLORE = (
    "Name a lexicon FILE (fluency, pack_context, world, allowlist, daemon, "
    "closed_loop) to pack at Ĵ=80-90 instead of land."
)


def _face_lower(reply: dict[str, Any]) -> dict[str, Any]:
    """HTN lowering: playbook is the method, next_calls are primitives.

    ToT / GoT / self-consistency-k / parallel spray stay refused (they explode S).
    """
    method = reply.get("playbook_id") or "none"
    calls = reply.get("next_calls") if isinstance(reply.get("next_calls"), list) else []
    primitives = [
        str(c.get("tool") or "")
        for c in calls
        if isinstance(c, dict)
    ]
    ir = reply.get("prompt_ir") if isinstance(reply.get("prompt_ir"), dict) else {}
    lexicon = ir.get("lexicon_term")
    cheaper_if = None
    if (
        reply.get("land_emitted") is True
        and not lexicon
        and method in ("explore_unknown_crate", "heavy_roam_explore")
    ):
        cheaper_if = _FACE_CHEAPER_IF_EXPLORE
    return {
        "technique": "htn",
        "method": method,
        "primitives": primitives,
        "compound": reply.get("mission_steps") or [],
        "cheaper_if": cheaper_if,
    }


# AGENT-3722 Claim H: Face is one colleague, not named adviser personas.
_FACE_PERSONA_FINGERPRINTS = (
    "the contrarian",
    "stay in character",
    "chairman's final call",
    "five-adviser",
    "five adviser",
    "anonymous peer review",
)


def _base_reply(**kwargs: Any) -> dict[str, Any]:
    from symbotree_orchestrator.mission_q_tiebreak import default_honesty

    qh = default_honesty()
    out = {
        "ok": False,
        "ticket": TICKET,
        "epic": EPIC,
        "playbook_id": None,
        "next_calls": [],
        "j_estimate": None,
        "stop_when": None,
        "recovery_hint": {},
        "refuse_if": [],
        "refuse_code": None,
        "mission_steps": ["INIT"],
        "checklist": ["INIT"],
        "checklist_note": "Tick mission_steps in order (TodoWrite analogue). Do not spray parallel tools.",
        "mcp_tools_new": 0,
        "meaning_refused": False,
        "live_K_agent_cursor_swarm": False,
        "eval_kind": None,
        "hess_ok": None,
        "nli_ok": None,
        "maturity_sha256_pin": MATURITY_SHA256_PIN,
        "weight_source": weight_source(),
        "land_emitted": False,
        "known_symbol": False,
        "playbook_maturity": "n/a",
        "select_complexity": "O(|P|), |P|<=32",
        "j_model": {"alpha": ALPHA, "beta": BETA, "gamma": GAMMA},
        "claim_bound": "mission_compiler_orchestrator_skill_first_mcp_unlock_gated",
        "q_tiebreak_applied": qh["q_tiebreak_applied"],
        "candidates": qh["candidates"],
        "cal_ok": qh["cal_ok"],
        "load_source": qh["load_source"],
        "maturity_pin_sha256": qh["maturity_pin_sha256"],
        "maturity_pin_content_hash": qh["maturity_pin_content_hash"],
        "q_refuse_code": qh["q_refuse_code"],
        "epsilon_j": qh["epsilon_j"],
        "continued": False,
        "continuation_kind": None,
        "continuation_ticket": None,
        "prompt_ir": None,
    }
    out.update(kwargs)
    out["checklist"] = list(out.get("mission_steps") or ["INIT"])
    out["face"] = _face_envelope(out)
    return out


def _lexicon_hit(goal: str) -> tuple[str, str] | None:
    g = goal.lower()
    for term, path in PRODUCT_TERM_LEXICON:
        if _contains_word(g, term):
            return term, path
    return None


def _loc_intent(g: str) -> bool:
    return any(
        k in g
        for k in (
            "locate",
            "find symbol",
            "query_ast",
            "where is symbol",
            "search the repo",
            "search repo",
            "search for",
            "codebase search",
            "read-only search",
            "readonly search",
        )
    )


def _search_name_from_goal(goal: str) -> str | None:
    lower = goal.lower()
    for prefix in ("search the repo for ", "search repo for ", "search for "):
        idx = lower.find(prefix)
        if idx < 0:
            continue
        rest = goal[idx + len(prefix) :].strip()
        tok = rest.split()[0] if rest.split() else ""
        cleaned = "".join(c for c in tok if c.isalnum() or c == "_")
        if cleaned:
            return cleaned
    return None


def _sast_intent(g: str) -> bool:
    return (
        "sast" in g
        or "vuln" in g
        or "security scan" in g
        or "security-review" in g
        or "security review" in g
        or "/security-review" in g
        or "code-review" in g
        or "/code-review" in g
        or ("scan" in g and "heal" not in g)
    )


def _soak_intent(g: str) -> bool:
    return any(
        k in g
        for k in (
            "soak",
            "cum_hub_cov",
            "e-infinity",
            "e∞",
            "einf",
            "hub floor",
            "force unseen",
            "coverage schedule",
            "scheduled coverage",
            "unseen hub",
        )
    )


def _explore_words(g: str) -> bool:
    return any(
        k in g for k in ("explore", "unknown", "atlas", "where is", "find file")
    ) or _contains_word(g, "crate")


def _closed_loop_intent(g: str) -> bool:
    return any(
        k in g
        for k in ("promote", "closed-loop", "closed loop", "list_promote", "status check")
    ) or ("status" in g and any(k in g for k in ("closed", "promote", "loop")))


def _resume_intent(g: str) -> bool:
    return any(
        k in g
        for k in (
            "resume",
            "null-delta",
            "null delta",
            "evolve",
            "since=h(s)",
            "never_reland",
        )
    )


def _verify_apply_intent(g: str, known: bool) -> bool:
    if _ponytail_strong(g) or _mutate_template_intent(g):
        return False
    return any(
        k in g
        for k in (
            "verify on apply",
            "verify_on_apply",
            "verify bundle",
            "fail-closed verify",
            "fail closed verify",
        )
    ) or ("verify" in g and "apply" in g and not known) or (
        _contains_word(g, "verify") and not _edit_intent(g) and not _comprehend_intent(g)
    )


def _l5_intent(g: str) -> bool:
    return any(
        k in g
        for k in (
            "l5 promote",
            "l5_promote",
            "human_unlock_3710",
            "promote_ready",
            "poa merge",
            "human merge promote",
        )
    )


def _design_intent(g: str) -> bool:
    return (
        "how should we" in g
        or _contains_word(g, "architect")
        or _contains_word(g, "design")
        or "/plan" in g
        or (_contains_word(g, "plan") and not _ponytail_strong(g))
    )


def _prompt_signals(g: str) -> dict[str, bool]:
    signals = {
        "plan": _contains_word(g, "plan") or "planning" in g,
        "verify": "verify" in g or "verification" in g,
        "memory": _contains_word(g, "memory"),
        "refuse": "refuse" in g or "refusal" in g,
        "skill": _contains_word(g, "skill"),
        "loop": _contains_word(g, "loop") or "autonomous-loop" in g,
        "xml_tools": "xml" in g or "antml" in g or "<tool" in g,
    }
    if _graph_path_intent(g):
        signals["graph_path"] = True
    return signals


def _prompt_mode(ir: dict[str, Any]) -> str:
    if ir["mutate"]:
        return "Mut"
    if ir["greenfield"]:
        return "New"
    if ir["non_ast"]:
        return "NonAst"
    if ir["l5"]:
        return "Prom"
    if ir["verify_apply"]:
        return "Ver"
    if ir["ponytail"]:
        return "Implement"
    if _ir_graph_path(ir):
        return "Explore"
    if ir["design"] and not ir["edit"]:
        return "Design"
    if ir["comprehend"] and (ir["path"] or ir["name"] or ir["lexicon_term"]):
        return "Read"
    if ir["comprehend"] or ir["improve"] or ir["explore_words"]:
        return "Explore"
    if ir["loc"] or ir["sast"] or ir["heal"]:
        return "Read"
    if ir["closed_loop"] or ir["resume"]:
        return "Ver"
    return "Explore"


def compile_prompt_ir(
    goal: str, path: str | None = None, name: str | None = None
) -> dict[str, Any]:
    """AGENT-3721 Phase 2: one feature record. Select stays argmin J."""
    p = (path or "").strip() or None
    n = (name or "").strip() or None
    if not p or not n:
        gp, gn = parse_path_name(goal)
        p = p or gp
        n = n or gn
    g = goal.lower()
    known = bool(p and n)
    hit = _lexicon_hit(goal)
    ir = {
        "mode": "Explore",
        "path": p,
        "name": n,
        "lexicon_term": hit[0] if hit else None,
        "kind": _k_core_kind_from_goal(goal),
        "comprehend": _comprehend_intent(g),
        "improve": _improve_intent(g),
        "ponytail": _ponytail_intent(g),
        "edit": _edit_intent(g),
        "mutate": _mutate_template_intent(g),
        "greenfield": _greenfield_intent(g),
        "non_ast": _non_ast_intent(g),
        "design": _design_intent(g),
        "loc": _loc_intent(g),
        "sast": _sast_intent(g),
        "scan": "sast" in g or "scan" in g,
        "heal": "heal" in g,
        "soak": _soak_intent(g),
        "heavy_roam": _heavy_roam_intent(g),
        "world_navigate": _world_navigate_intent(g),
        "closed_loop": _closed_loop_intent(g),
        "resume": _resume_intent(g),
        "verify_apply": _verify_apply_intent(g, known),
        "l5": _l5_intent(g),
        "explore_words": _explore_words(g),
        "signals": _prompt_signals(g),
    }
    ir["mode"] = _prompt_mode(ir)
    return ir


def _matches(pb: dict[str, Any], ir: dict[str, Any]) -> bool:
    known = bool(ir.get("path") and ir.get("name"))
    path_only = bool(ir.get("path")) and not ir.get("name")
    pid = pb["id"]
    if pid == "locate_edit_known_symbol":
        return (
            known
            and (ir["edit"] or (not ir["loc"] and not ir["ponytail"]))
            and not ir["mutate"]
            and not (ir["comprehend"] and not ir["edit"])
            and not _ir_graph_path(ir)
        )
    if pid == "locate_known_symbol":
        return (
            (known or (ir["loc"] and ir.get("name")))
            and (not ir["edit"])
            and (ir["loc"] or ir["comprehend"])
            and not _ir_graph_path(ir)
        )
    if pid == "comprehend_known_file":
        return (
            path_only
            and not ir["soak"]
            and not ir["sast"]
            and not ir["heal"]
            and not ir["mutate"]
            and not ir["greenfield"]
            and not ir["non_ast"]
            and not ir["heavy_roam"]
            and not ir["world_navigate"]
            and not ir["ponytail"]
            and not _ir_graph_path(ir)
            and not (ir["design"] and not ir["comprehend"] and not ir["improve"])
        )
    if pid == "council_design":
        return (
            ir["design"]
            and not ir["comprehend"]
            and not ir["ponytail"]
            and not ir["mutate"]
            and not ir["improve"]
            and not ir["greenfield"]
            and not ir["non_ast"]
            and not ir["sast"]
            and not ir["heal"]
            and not ir["soak"]
            and not ir["heavy_roam"]
            and not ir["world_navigate"]
            and not ir["l5"]
            and not ir["verify_apply"]
            and not (known and ir["edit"])
            and (path_only or known)
        )
    if pid == "explore_unknown_crate":
        return (
            (not known)
            and (not path_only)
            and (not ir["soak"])
            and (
                ir["explore_words"]
                or ir["comprehend"]
                or ir["improve"]
                or (ir["design"] and not ir["ponytail"] and not ir["mutate"])
            )
            and not ir["heavy_roam"]
            and not _ir_graph_path(ir)
        )
    if pid == "heavy_roam_explore":
        return (not known) and ir["heavy_roam"]
    if pid == "sast_known_file":
        return ir["sast"] and not ir["heal"] and not ir["mutate"] and not ir["ponytail"]
    if pid == "heal_queue_drain":
        return ir["heal"] and not ir["sast"] and not ir["mutate"]
    if pid == "heal_sast_known_file":
        return ir["heal"] and ir["scan"] and not ir["mutate"]
    if pid == "world_navigate":
        return (not ir["soak"]) and (ir["world_navigate"] or _ir_graph_path(ir))
    if pid == "closed_loop_status":
        return ir["closed_loop"]
    if pid == "resume_null_delta":
        return ir["resume"]
    if pid == "greenfield_inject":
        return ir["greenfield"]
    if pid == "non_ast_adapt":
        return ir["non_ast"]
    if pid == "scheduled_e_infinity_soak":
        return (not known) and ir["soak"]
    if pid == "verify_on_apply":
        return ir["verify_apply"] and not ir["ponytail"] and not ir["mutate"]
    if pid == "l5_promote_human":
        return ir["l5"]
    if pid == "ponytail_implement":
        return ir["ponytail"] and not (known and ir["edit"])
    if pid == "mutate_via_template":
        return ir["mutate"]
    return False


def select_playbook(
    goal: str,
    path: str | None,
    name: str | None,
    force_playbook: str | None = None,
    *,
    root: Path | None = None,
) -> tuple[dict[str, Any] | None, dict[str, Any]]:
    """O(|P|) argmin J_hat, then optional near-Ĵ σ-Q tie-break (AGENT-3711).

    Returns (playbook_or_None, q_honesty). Default pins keep argmin-only.
    """
    from symbotree_orchestrator.mission_q_tiebreak import (
        default_honesty,
        select_with_q_tiebreak,
        state_flags_from_goal,
    )
    from symbotree_orchestrator.mission_q_trainer import ir_state_bits

    if force_playbook:
        fid = force_playbook.strip()
        for p in _PLAYBOOKS:
            if p["id"] == fid:
                return p, default_honesty()
        return None, default_honesty()
    ir = compile_prompt_ir(goal, path, name)
    matching: list[dict[str, Any]] = []
    for p in _PLAYBOOKS:
        if p["maturity"] != "full":
            continue
        if not _matches(p, ir):
            continue
        matching.append(p)
    if not matching and path and name:
        matching = [next(p for p in _PLAYBOOKS if p["id"] == "locate_edit_known_symbol")]
    flags = state_flags_from_goal(
        goal, path=path, name=name, force_playbook=force_playbook
    )
    flags.update(ir_state_bits(ir))
    return select_with_q_tiebreak(matching, root=root, state_flags=flags)


def _land_pack_call(wid: str) -> dict[str, Any]:
    return {
        "tool": "pack_context",
        "arguments": {
            "mode": "land",
            "budget_tokens": LAND_HUB_FLOOR_TOKENS,
            "world_id": wid,
        },
    }


def _roam_pack_call(wid: str, focus: str) -> dict[str, Any]:
    return {
        "tool": "pack_context",
        "arguments": {"mode": "roam", "world_id": wid, "focus": [focus]},
    }


def _emit_calls(
    pb: dict[str, Any],
    path: str | None,
    name: str | None,
    world_id: str | None,
    goal: str = "",
    r1b_cheap_first: bool = False,
) -> list[dict[str, Any]]:
    wid = (world_id or "mission-3702").strip() or "mission-3702"
    pid = pb["id"]
    if pid == "locate_edit_known_symbol":
        p = path or "crates/symbotree-daemon/src/allowlist.rs"
        n = name or "from_names"
        return [
            {"tool": "query_ast_node", "arguments": {"path": p, "name": n}},
            {
                "tool": "pack_context",
                "arguments": {
                    "mode": "edit",
                    "path": p,
                    "hash": "<H_node_from_query>",
                    "node_id": "<node_id_from_query>",
                },
            },
        ]
    if pid == "locate_known_symbol":
        n = name or "from_names"
        qargs: dict[str, Any] = {"name": n}
        pack_path = path or "crates/symbotree-daemon/src/allowlist.rs"
        if path:
            qargs["path"] = path
        calls = [{"tool": "query_ast_node", "arguments": qargs}]
        if _comprehend_intent(goal.lower()) and path:
            calls.append(
                {
                    "tool": "pack_context",
                    "arguments": {"mode": "comprehend", "path": pack_path},
                }
            )
        return calls
    if pid == "comprehend_known_file":
        p = path or "crates/symbotree-daemon/src/mission_compiler.rs"
        if r1b_cheap_first:
            return []
        return [
            {
                "tool": "pack_context",
                "arguments": {"mode": "comprehend", "path": p},
            }
        ]
    if pid == "council_design":
        p = path or "crates/symbotree-daemon/src/mission_compiler.rs"
        calls: list[dict[str, Any]] = []
        if name:
            calls.append({"tool": "query_ast_node", "arguments": {"path": p, "name": name}})
        calls.append(
            {
                "tool": "pack_context",
                "arguments": {
                    "mode": "comprehend",
                    "path": p,
                    "note": "AGENT-3721 council_design: Design pack; never land; never execute_ast_surgery. Upgrade path = ponytail_implement / Job A after a new implement/edit goal.",
                },
            }
        )
        return calls
    if pid == "explore_unknown_crate":
        # AGENT-3732: never land-then-roam the WORLD-4005 PEG.
        if path and _is_source_path_token(path) and not (name or "").strip():
            return [
                {
                    "tool": "pack_context",
                    "arguments": {"mode": "comprehend", "path": path},
                }
            ]
        return [_land_pack_call(wid)]
    if pid == "heavy_roam_explore":
        return [
            _land_pack_call(wid),
            _roam_pack_call(wid, "crates/symbotree-daemon/src/world.rs"),
        ]
    if pid == "sast_known_file":
        p = path or "<known_file.rs>"
        return [{"tool": "run_sast_scan", "arguments": {"path": p}}]
    if pid == "heal_queue_drain":
        return [{"tool": "list_heal_queue", "arguments": {}}]
    if pid == "heal_sast_known_file":
        p = path or "<known_file.rs>"
        return [
            {"tool": "list_heal_queue", "arguments": {}},
            {"tool": "run_sast_scan", "arguments": {"path": p}},
        ]
    if pid == "world_navigate":
        if _graph_path_intent(goal):
            ends = _graph_path_endpoints(goal)
            if ends:
                (fp, fn), (tp, tn) = ends

                def q(path: str | None, name: str) -> dict[str, Any]:
                    args: dict[str, Any] = {"name": name}
                    if path:
                        args["path"] = path
                    return {"tool": "query_ast_node", "arguments": args}

                return [
                    q(fp, fn),
                    q(tp, tn),
                    {
                        "tool": "pack_context",
                        "arguments": {
                            "mode": "travel",
                            "from": _travel_token((fp, fn)),
                            "to": _travel_token((tp, tn)),
                            "policy": "fast",
                        },
                    },
                ]
        return [
            _land_pack_call(wid),
            {
                "tool": "pack_context",
                "arguments": {
                    "mode": "roam",
                    "world_id": wid,
                    "focus": ["<source_FILE>"],
                },
            },
            {
                "tool": "pack_context",
                "arguments": {
                    "mode": "travel",
                    "world_id": wid,
                    "from": "<from>",
                    "to": "<to>",
                    "policy": "fast",
                },
            },
            {
                "tool": "pack_context",
                "arguments": {
                    "mode": "probe",
                    "world_id": wid,
                    "from": "<from>",
                    "to": "<to>",
                    "k": 1,
                },
            },
        ]
    if pid == "closed_loop_status":
        return [
            {"tool": "list_promote_status", "arguments": {}},
            {"tool": "run_closed_loop", "arguments": {"dry_run": True}},
        ]
    if pid == "resume_null_delta":
        return [
            {
                "tool": "pack_context",
                "arguments": {
                    "mode": "evolve",
                    "world_id": wid,
                    "since": "H(S)",
                },
            }
        ]
    if pid == "ponytail_implement":
        p = path or "crates/symbotree-daemon/src/mission_compiler.rs"
        n = name or "compile_mission"
        return [
            {"tool": "query_ast_node", "arguments": {"path": p, "name": n}},
            {
                "tool": "pack_context",
                "arguments": {
                    "mode": "comprehend",
                    "path": p,
                    "note": "AGENT-3719 Ponytail: reuse check before Mut; never land; never surgery-first. Upgrade path = Job A / mutate_via_template after the ladder.",
                },
            },
        ]
    if pid == "mutate_via_template":
        p = path or "samples/intent/raw_sql.rs"
        n = name or "RawSQLExecution"
        kind = _k_core_kind_from_goal(goal) or "parameterized_query"
        return [
            {"tool": "query_ast_node", "arguments": {"path": p, "name": n}},
            {
                "tool": "pack_context",
                "arguments": {
                    "mode": "edit",
                    "path": p,
                    "hash": "<H_node_from_query>",
                    "node_id": "<node_id_from_query>",
                },
            },
            {
                "tool": "execute_ast_surgery",
                "arguments": {
                    "path": p,
                    "target_name": n,
                    "replacement_kind": kind,
                    "dry_run": True,
                    "note": "AGENT-3715 Fluency K_core Mut; dry_run never writes; apply only after verify_passed.",
                },
            },
            {"tool": "query_ast_node", "arguments": {"path": p, "name": n}},
            {
                "tool": "execute_ast_surgery",
                "arguments": {
                    "path": p,
                    "target_name": n,
                    "replacement_kind": kind,
                    "dry_run": True,
                    "note": "AGENT-3709: Verify bundle after Mut dry_run; Verify-fail/timeout ⇒ applied=0. Pass apply=true only after verify_passed.",
                },
            },
        ]
    if pid == "greenfield_inject":
        p = path or ".symbotree/fixtures/agent-3705/new_mod.rs"
        return [
            {
                "tool": "execute_ast_surgery",
                "arguments": {
                    "path": p,
                    "target_name": "FileRoot",
                    "replacement_kind": "empty_module",
                    "dry_run": True,
                    "note": "AGENT-3705 New≡Inject(H_file); pass apply=true after dry_run",
                },
            },
            {
                "tool": "query_ast_node",
                "arguments": {"path": p, "name": "greenfield_anchor"},
            },
            {
                "tool": "pack_context",
                "arguments": {
                    "mode": "edit",
                    "path": p,
                    "hash": "<H_node_from_query>",
                    "node_id": "<node_id_from_query>",
                },
            },
            {
                "tool": "pack_context",
                "arguments": {
                    "mode": "evolve",
                    "world_id": wid,
                    "since": "H(S)",
                    "focus": [p],
                },
            },
        ]
    if pid == "novel_splice":
        p = path or "samples/intent/ast_splice_fixture.rs"
        n = name or "splice_target"
        return [
            {"tool": "query_ast_node", "arguments": {"path": p, "name": n}},
            {
                "tool": "execute_ast_surgery",
                "arguments": {
                    "path": p,
                    "target_name": n,
                    "replacement_kind": "ast_splice_v1",
                    "dry_run": True,
                    "smt_gate": True,
                    "splice_ir": {
                        "schema": "ast_splice_v1",
                        "language": "rust",
                        "plan": "block_wrap",
                        "cst_kinds": ["block", "expr"],
                    },
                    "note": "AGENT-3706 novel rail; Prefer K_core template when kind exists (RawSQL→parameterized_query).",
                },
            },
        ]
    if pid == "non_ast_adapt":
        p = path or "samples/intent/media_adapter_fixture.json"
        return [
            {
                "tool": "execute_ast_surgery",
                "arguments": {
                    "path": p,
                    "replacement_kind": "media_adapter_v1",
                    "dry_run": True,
                    "media_patch": {
                        "schema": "media_adapter_v1",
                        "media": "json",
                        "ops": [{"op": "replace", "path": "/version", "value": 2}],
                        "schema_required": ["name", "version"],
                    },
                    "note": "AGENT-3707 NonAst rail; refuse lockfiles; prefer AST Mut for .rs/.py; no freeform dump",
                },
            },
        ]
    if pid == "scheduled_e_infinity_soak":
        calls: list[dict[str, Any]] = [_land_pack_call(wid)]
        for _ in range(7):
            calls.append(
                {
                    "tool": "pack_context",
                    "arguments": {
                        "mode": "roam",
                        "world_id": wid,
                        "focus": ["soak_force_unseen"],
                        "note": "AGENT-3708: stop early if e_infinity.meets_floor or soak_aborted_overload; never fake floor",
                    },
                }
            )
        return calls
    if pid == "verify_on_apply":
        p = path or "samples/intent/raw_sql.rs"
        n = name or "RawSQLExecution"
        return [
            {"tool": "query_ast_node", "arguments": {"path": p, "name": n}},
            {
                "tool": "execute_ast_surgery",
                "arguments": {
                    "path": p,
                    "target_name": n,
                    "replacement_kind": "parameterized_query",
                    "dry_run": True,
                    "note": "AGENT-3709: Verify bundle before durable apply; dry_run never writes; Verify-fail/timeout ⇒ applied=0 persisted=false escape=0 (fail-closed). Pass apply=true only after verify_passed.",
                },
            },
        ]
    if pid == "l5_promote_human":
        return [
            {"tool": "list_promote_status", "arguments": {}},
            {
                "tool": "run_closed_loop",
                "arguments": {
                    "dry_run": True,
                    "demo": True,
                    "note": "AGENT-3710: unlock-gated L5; dry_run never sets promote_ready; apply only after Verify + human_unlock_3710_l5; never auto-merge main",
                },
            },
        ]
    return []


def _land_emitted(calls: list[dict[str, Any]]) -> bool:
    for c in calls:
        if c.get("tool") == "pack_context" and (c.get("arguments") or {}).get("mode") == "land":
            return True
    return False


def _last_reply_present(last_reply: Any) -> bool:
    if last_reply is None:
        return False
    return last_reply != {} and last_reply != ""


def _is_placeholder(v: Any) -> bool:
    return isinstance(v, str) and v.startswith("<") and v.endswith(">")


def _is_named_miss(last: dict[str, Any]) -> bool:
    if last.get("not_found") is True:
        return True
    return last.get("match_count") == 0 and last.get("name") is not None


def _named_miss_comprehend(last: dict[str, Any]) -> dict[str, Any] | None:
    path = last.get("path")
    if not isinstance(path, str) or not path.strip():
        return None
    return {"tool": "pack_context", "arguments": {"mode": "comprehend", "path": path}}


def _edit_unbound(call: dict[str, Any]) -> bool:
    if _call_mode(call) != "edit":
        return False
    args = call.get("arguments") or {}
    h = args.get("hash")
    nid = args.get("node_id")
    return h is None or _is_placeholder(h) or nid is None or _is_placeholder(nid)


def _extract_hash_node(last: dict[str, Any]) -> tuple[str | None, int | None]:
    matches = last.get("matches")
    first = matches[0] if isinstance(matches, list) and matches else {}
    h = last.get("hash") or (first.get("hash") if isinstance(first, dict) else None)
    if isinstance(h, str) and h.startswith("<"):
        h = None
    nid = last.get("node_id")
    if nid is None and isinstance(first, dict):
        nid = first.get("node_id")
    if nid is not None:
        nid = int(nid)
    return (h if isinstance(h, str) and h else None), nid


def _is_world_nav_mode(mode: str | None) -> bool:
    return mode in ("land", "roam", "travel", "probe", "quest", "evolve", "merge")


def _json_u64_meter(obj: dict[str, Any], key: str) -> int | None:
    if key not in obj:
        return None
    n = obj.get(key)
    if n is None or isinstance(n, bool):
        return None
    if isinstance(n, int) and n >= 0:
        return n
    return None


def _last_reply_meter_max(last: dict[str, Any]) -> int | None:
    def from_obj(obj: Any) -> int | None:
        if not isinstance(obj, dict):
            return None
        tpg = _json_u64_meter(obj, "tokens_per_goal")
        whr = _json_u64_meter(obj, "would_have_raw_tokens")
        if tpg is None and whr is None:
            return None
        return max(tpg or 0, whr or 0)

    got = from_obj(last)
    if got is not None:
        return got
    return from_obj(last.get("get_session"))


def _last_reply_hot_meters(last: dict[str, Any]) -> bool:
    n = _last_reply_meter_max(last)
    return n is not None and n >= PHASE_BOUNDARY_COMPACT_TOKEN_BOUND


def _remaining_world_nav(calls: list[dict[str, Any]]) -> bool:
    return any(_is_world_nav_mode(_call_mode(c)) for c in calls if isinstance(c, dict))


def _is_phase_boundary_compact(
    kind: str,
    calls: list[dict[str, Any]],
    last_call: dict[str, Any] | None,
) -> bool:
    if _remaining_world_nav(calls):
        return False
    if kind in ("done", "named_miss", "same_payload_retry", "narrow_clamp"):
        return True
    if not calls:
        return True
    if kind == "advance":
        prev_nav = bool(last_call) and _is_world_nav_mode(_call_mode(last_call or {}))
        next_nav = bool(calls) and _is_world_nav_mode(_call_mode(calls[0]))
        return prev_nav and not next_nav
    return False


def _maybe_attach_phase_boundary_compact(
    hint: dict[str, Any],
    kind: str,
    calls: list[dict[str, Any]],
    last_reply: dict[str, Any],
    last_call: dict[str, Any] | None,
) -> dict[str, Any]:
    if not _is_phase_boundary_compact(kind, calls, last_call):
        return hint
    if not _last_reply_hot_meters(last_reply):
        return hint
    out = dict(hint)
    out["phase_boundary_compact"] = True
    note = out.get("note") if isinstance(out.get("note"), str) else ""
    if note:
        out["note"] = f"{note} {PHASE_BOUNDARY_COMPACT_HINT}"
    else:
        out["note"] = PHASE_BOUNDARY_COMPACT_HINT
    return out


def _is_source_path_token(tok: str) -> bool:
    if "::" in tok or "://" in tok:
        return False
    if not all(c.isalnum() or c in "/._-~" for c in tok):
        return False
    return any(tok.endswith(ext) for ext in _SOURCE_EXTS)


def _fluency_repo_root() -> Path | None:
    here = Path(__file__).resolve()
    for p in [here, *here.parents]:
        if (p / "agents" / "tickets.yaml").is_file():
            return p
    cwd = Path.cwd()
    for p in [cwd, *cwd.parents]:
        if (p / "agents" / "tickets.yaml").is_file():
            return p
    return None


def _explicit_source_file_count(goal: str) -> int:
    seen: list[str] = []
    for raw in goal.split():
        tok = raw.strip(".,:;!?()[]{}'\"`")
        if _is_source_path_token(tok) and tok not in seen:
            seen.append(tok)
    return len(seen)


def _approx_cl100k_file_tokens(rel: str) -> int | None:
    from symbotree_orchestrator.engram_ledger import approx_cl100k_count

    root = _fluency_repo_root()
    if root is None:
        return None
    path = root / rel
    try:
        text = path.read_text(encoding="utf-8")
    except OSError:
        return None
    return approx_cl100k_count(text)


def _r1b_cheap_first_applies(path: str, goal: str) -> bool:
    """CTXPACK-1802 R1b: one FILE under ~2300 approx_cl100k. Unsure → pack."""
    if _explicit_source_file_count(goal) >= 2:
        return False
    n = _approx_cl100k_file_tokens(path)
    return n is not None and n < R1B_RAW_TOKEN_FLOOR


def _last_was_r1b_cheap_first(last: dict[str, Any]) -> bool:
    hint = last.get("recovery_hint")
    return isinstance(hint, dict) and hint.get("action") == "r1b_cheap_first"


def _source_file_token(s: str) -> str | None:
    t = s.strip()
    if not t or (t.startswith("<") and t.endswith(">")):
        return None
    if t == "soak_force_unseen":
        return None
    if _is_source_path_token(t):
        return t
    return None


def _hub_file_from_reply(last: dict[str, Any]) -> str | None:
    """Land/roam MCP replies flatten fields (no nested `arguments`). Pick a FILE hub."""
    hubs = last.get("hubs")
    if isinstance(hubs, list) and hubs and isinstance(hubs[0], dict):
        p = hubs[0].get("path")
        if isinstance(p, str):
            found = _source_file_token(p)
            if found:
                return found
    inf = last.get("e_infinity")
    if isinstance(inf, dict):
        ids = inf.get("unique_hub_ids")
        if isinstance(ids, list):
            for item in ids:
                if isinstance(item, str):
                    found = _source_file_token(item)
                    if found:
                        return found
    patch = last.get("patch")
    if isinstance(patch, list) and patch and isinstance(patch[0], dict):
        p = patch[0].get("path")
        if isinstance(p, str):
            found = _source_file_token(p)
            if found:
                return found
    focus = last.get("focus")
    if isinstance(focus, list) and focus and isinstance(focus[0], str):
        return _source_file_token(focus[0])
    return None


def _focus_is_soak(args: dict[str, Any]) -> bool:
    focus = args.get("focus")
    return isinstance(focus, list) and bool(focus) and focus[0] == "soak_force_unseen"


def _comprehend_hub_file(
    path: str, last: dict[str, Any], world_id: str | None
) -> dict[str, Any]:
    args: dict[str, Any] = {"mode": "comprehend", "path": path}
    wid = last.get("world_id")
    if not (isinstance(wid, str) and wid.strip()):
        wid = world_id
    if isinstance(wid, str) and wid.strip():
        args["world_id"] = wid.strip()
    return {"tool": "pack_context", "arguments": args}


def _continuation_world_id(last: dict[str, Any], world_id: str | None) -> str:
    wid = last.get("world_id")
    if not (isinstance(wid, str) and wid.strip()):
        wid = world_id
    if isinstance(wid, str) and wid.strip():
        return wid.strip()
    return "mission-3702"


def _roam_hub_file(
    path: str, last: dict[str, Any], world_id: str | None
) -> dict[str, Any]:
    return _roam_pack_call(_continuation_world_id(last, world_id), path)


def _roam_focus_unbound(call: dict[str, Any]) -> bool:
    if _call_mode(call) != "roam":
        return False
    args = call.get("arguments") or {}
    if _focus_is_soak(args):
        return False
    focus = args.get("focus")
    if not isinstance(focus, list) or not focus:
        return True
    return all(
        not (isinstance(v, str) and _source_file_token(v)) for v in focus
    )


def _land_zero_hubs_hint() -> dict[str, Any]:
    return {
        "action": "name_source_FILE_or_raise_land_budget",
        "note": "AGENT-3732: land yielded 0 hubs; never roam <source_FILE_not_directory>. Bind a source FILE or recompile land with budget_tokens >= 3656.",
        "budget_tokens": LAND_HUB_FLOOR_TOKENS,
    }


def _bind_placeholders(call: dict[str, Any], last: dict[str, Any]) -> dict[str, Any]:
    h, nid = _extract_hash_node(last)
    args = dict(call.get("arguments") or {})
    if h and (args.get("hash") is None or _is_placeholder(args.get("hash"))):
        args["hash"] = h
    if nid is not None and (args.get("node_id") is None or _is_placeholder(args.get("node_id"))):
        args["node_id"] = nid
    if not _focus_is_soak(args):
        file = _hub_file_from_reply(last)
        if file:
            focus = args.get("focus")
            if focus is None:
                needs = _call_mode(call) == "roam"
            elif isinstance(focus, list):
                needs = (not focus) or any(_is_placeholder(x) for x in focus)
            else:
                needs = False
            if needs:
                args["focus"] = [file]
    return {"tool": call["tool"], "arguments": args}


def _call_fingerprint(call: dict[str, Any]) -> str:
    args = dict(call.get("arguments") or {})
    args.pop("note", None)
    return f"{call.get('tool')}:{json.dumps(args, sort_keys=True, default=str)}"


def _matcher_call(call: dict[str, Any]) -> dict[str, Any]:
    args = dict(call.get("arguments") or {})
    out: dict[str, Any] = {}
    for key in sorted(args):
        if key in _MATCHER_STRIP:
            continue
        if key in _MATCHER_NAME_REQUIRED:
            out[key] = True
        else:
            out[key] = args[key]
    return {"tool": call.get("tool"), "arguments": out}


def matcher_fingerprint(call: dict[str, Any]) -> str:
    """AGENT-3742: reuse `_call_fingerprint` after matcher canonicalize."""
    canon = _matcher_call(call)
    args = dict(canon.get("arguments") or {})
    args.pop("note", None)
    body = json.dumps(args, sort_keys=True, default=str, separators=(",", ":"))
    return f"{canon.get('tool')}:{body}"


def playbook_fingerprint_rows() -> list[dict[str, str]]:
    """Canonical `next_calls[0]` matcher per `_PLAYBOOKS` id (empty path/name/goal)."""
    rows: list[dict[str, str]] = []
    for pb in _PLAYBOOKS:
        calls = _emit_calls(pb, None, None, None, "", False)
        fp = matcher_fingerprint(calls[0]) if calls else ""
        rows.append({"id": str(pb["id"]), "fingerprint": fp})
    return rows


def playbook_fingerprints_match_sidecar(sidecar: dict[str, Any]) -> bool:
    committed = sidecar.get("playbooks") or []
    if not isinstance(committed, list) or len(committed) != len(_PLAYBOOKS):
        return False
    by_id: dict[str, str] = {}
    for row in committed:
        if not isinstance(row, dict) or "id" not in row or "fingerprint" not in row:
            return False
        pid = str(row["id"])
        if pid in by_id:
            return False
        by_id[pid] = str(row["fingerprint"])
    live = playbook_fingerprint_rows()
    return all(by_id.get(row["id"]) == row["fingerprint"] for row in live)


def _planned_index(planned: list[dict[str, Any]], last: dict[str, Any]) -> int | None:
    """AGENT-3740: two query_ast_node steps share a tool; match `name` first."""
    if last.get("tool") == "query_ast_node":
        name = (last.get("arguments") or {}).get("name")
        if name:
            for i, c in enumerate(planned):
                if (
                    c.get("tool") == "query_ast_node"
                    and (c.get("arguments") or {}).get("name") == name
                ):
                    return i
    fp = _call_fingerprint(last)
    for i, c in enumerate(planned):
        if _call_fingerprint(c) == fp:
            return i
    mode = _call_mode(last)
    for i, c in enumerate(planned):
        if c.get("tool") == last.get("tool") and (mode is None or _call_mode(c) == mode):
            return i
    return None


def _graph_path_query_ambiguous(last: dict[str, Any]) -> bool:
    n = last.get("match_count")
    if n is None and isinstance(last.get("matches"), list):
        n = len(last["matches"])
    try:
        return int(n) > 1
    except (TypeError, ValueError):
        return False


def _call_mode(call: dict[str, Any]) -> str | None:
    return (call.get("arguments") or {}).get("mode")


def _infer_last_call(
    last_call: dict[str, Any] | None, last: dict[str, Any]
) -> dict[str, Any] | None:
    if last_call and last_call.get("tool"):
        return last_call
    tool = last.get("tool")
    if tool and tool != "mission_compiler":
        nested = last.get("arguments") or {}
        nested_empty = isinstance(nested, dict) and not nested
        # MCP pack_context replies flatten mode/path/focus at the top level
        # (no nested `arguments`). Empty args here would make narrow_clamp
        # emit `{threshold:95}` and planned_index match the first pack_context.
        can_rebuild = any(k in last for k in ("mode", "path", "paths", "focus"))
        if not nested_empty or not can_rebuild:
            return {"tool": tool, "arguments": nested}
    if last.get("matches") is not None or (
        last.get("hash") and last.get("mode") != "edit"
    ):
        args: dict[str, Any] = {}
        if "path" in last:
            args["path"] = last["path"]
        if "name" in last:
            args["name"] = last["name"]
        return {"tool": "query_ast_node", "arguments": args}
    mode = last.get("mode")
    if mode:
        args = {"mode": mode}
        for k in (
            "path",
            "paths",
            "threshold",
            "world_id",
            "focus",
            "hash",
            "node_id",
            "budget_tokens",
        ):
            if k in last:
                args[k] = last[k]
        return {"tool": "pack_context", "arguments": args}
    return None


def _lower_threshold(call: dict[str, Any]) -> dict[str, Any] | None:
    if call.get("tool") != "pack_context":
        return None
    args = dict(call.get("arguments") or {})
    thr = float(args.get("threshold", 80))
    if thr > 60:
        nxt = 60.0
    elif thr > 40:
        nxt = 40.0
    else:
        return None
    args["threshold"] = nxt
    return {"tool": call["tool"], "arguments": args}


def _narrow_clamp(call: dict[str, Any]) -> dict[str, Any] | None:
    if call.get("tool") != "pack_context":
        return None
    args = dict(call.get("arguments") or {})
    paths = args.get("paths")
    if isinstance(paths, list) and len(paths) > 1:
        args["paths"] = [paths[0]]
        args.pop("path", None)
        return {"tool": call["tool"], "arguments": args}
    thr = float(args.get("threshold", 80))
    if thr < 95:
        args["threshold"] = 95.0
        return {"tool": call["tool"], "arguments": args}
    return None


def _is_council_pack(last_call: dict[str, Any] | None, last: dict[str, Any]) -> bool:
    """AGENT-3721 Phase 4: last pack was Council (note / playbook_id / Design IR)."""

    def note_has_council(v: Any) -> bool:
        if not isinstance(v, dict):
            return False
        note = v.get("note")
        return isinstance(note, str) and "council_design" in note

    if last_call and note_has_council(last_call.get("arguments") or {}):
        return True
    if last.get("playbook_id") == "council_design":
        return True
    mode = (last.get("prompt_ir") or {}).get("mode") if isinstance(last.get("prompt_ir"), dict) else None
    if mode == "Design":
        return True
    return note_has_council(last) or note_has_council(last.get("arguments") or {})


def _recovery_hint_call(last: dict[str, Any]) -> dict[str, Any] | None:
    nc = (last.get("recovery_hint") or {}).get("next_call") or {}
    tool = nc.get("tool")
    if not tool or tool == "mission_compiler":
        return None
    return {"tool": tool, "arguments": nc.get("arguments") or {}}


def _compile_continuation(
    goal: str,
    path: str | None,
    name: str | None,
    force_playbook: str | None,
    world_id: str | None,
    last_reply: dict[str, Any],
    last_call: dict[str, Any] | None,
) -> dict[str, Any]:
    known = bool(path and name)
    selected, q_honesty = select_playbook(goal, path, name, force_playbook)
    if known:
        if selected and _keep_selected_on_known(selected["id"], goal):
            effective = selected
        else:
            effective = next(x for x in _PLAYBOOKS if x["id"] == "locate_edit_known_symbol")
    else:
        effective = selected
    planned = _emit_calls(effective, path, name, world_id, goal, False) if effective else []
    prev = _infer_last_call(last_call, last_reply)

    def finish(
        calls: list[dict[str, Any]],
        kind: str,
        ok: bool,
        refuse: str | None,
        hint: dict[str, Any],
    ) -> dict[str, Any]:
        hint = _maybe_attach_phase_boundary_compact(
            hint, kind, calls, last_reply, prev
        )
        land = _land_emitted(calls)
        j_est = 0.0 if kind in ("same_payload_retry", "done", "continuation_unavailable") else CONTINUATION_J_HAT
        if known and land:
            return _base_reply(
                playbook_id=effective["id"] if effective else None,
                known_symbol=True,
                land_emitted=True,
                continued=True,
                continuation_kind=kind,
                continuation_ticket=CONTINUATION_TICKET,
                refuse_code="land_on_known_symbol",
                refuse_if=["land_on_known_symbol", "same_payload_retry"],
                j_estimate=_OPT_J["locate_edit_known_symbol"] + LAND_ON_KNOWN_DELTA_J_FLOOR,
                playbook_maturity="full" if effective else "n/a",
                recovery_hint={
                    "action": "use_r3_query_edit",
                    "next_call": {"tool": "query_ast_node", "arguments": {"path": path, "name": name}},
                    "delta_j_floor": LAND_ON_KNOWN_DELTA_J_FLOOR,
                },
                **{k: q_honesty[k] for k in (
                    "q_tiebreak_applied", "candidates", "cal_ok", "load_source",
                    "maturity_pin_sha256", "maturity_pin_content_hash", "q_refuse_code", "epsilon_j",
                ) if k in q_honesty},
            )
        return _base_reply(
            ok=ok,
            playbook_id=effective["id"] if effective else None,
            next_calls=calls,
            j_estimate=j_est,
            stop_when=(effective or {}).get("stop_when"),
            recovery_hint=hint,
            refuse_if=["same_payload_retry", "land_on_known_symbol"],
            refuse_code=refuse,
            mission_steps=list((effective or {}).get("steps") or ["INIT"]),
            land_emitted=land,
            known_symbol=known,
            playbook_maturity="full" if effective else "n/a",
            continued=True,
            continuation_kind=kind,
            continuation_ticket=CONTINUATION_TICKET,
            **{k: q_honesty[k] for k in (
                "q_tiebreak_applied", "candidates", "cal_ok", "load_source",
                "maturity_pin_sha256", "maturity_pin_content_hash", "q_refuse_code", "epsilon_j",
            ) if k in q_honesty},
        )

    def same_or_emit(proposed: dict[str, Any], kind: str, hint: dict[str, Any]) -> dict[str, Any]:
        if prev and _call_fingerprint(prev) == _call_fingerprint(proposed):
            return finish(
                [],
                "same_payload_retry",
                False,
                "same_payload_retry",
                {
                    "action": "do_not_retry_same_payload",
                    "note": "AGENT-3717: never re-request the same payload.",
                },
            )
        return finish([proposed], kind, True, None, hint)

    if _last_was_r1b_cheap_first(last_reply) and planned:
        return same_or_emit(
            planned[0],
            "advance",
            {
                "action": "follow_next_calls_in_order",
                "note": "CTXPACK-1802 R1b follow-up: session continues → pack_context mode=comprehend. Do not advertise raw-read again.",
            },
        )

    if last_reply.get("context_loss") is True:
        if prev:
            nxt = _lower_threshold(prev)
            if nxt:
                return same_or_emit(
                    nxt,
                    "lower_threshold",
                    {"action": "follow_next_calls_in_order", "note": "AGENT-3717 R4b: lower threshold."},
                )
        return finish(
            [],
            "same_payload_retry",
            False,
            "same_payload_retry",
            {"action": "do_not_retry_same_payload", "note": "context_loss at threshold floor 40."},
        )

    if last_reply.get("clamped") is True:
        last_mode = last_reply.get("mode") if isinstance(last_reply.get("mode"), str) else None
        prev_mode = _call_mode(prev) if prev else None
        # Land/roam have no `paths` array. narrow_clamp would add threshold=95
        # onto an empty/flattened call (or re-land). Advance instead; do not re-land.
        if not _is_world_nav_mode(last_mode) and not _is_world_nav_mode(prev_mode):
            if prev:
                nxt = _narrow_clamp(prev)
                if nxt:
                    return same_or_emit(
                        nxt,
                        "narrow_clamp",
                        {"action": "follow_next_calls_in_order", "note": "AGENT-3717 R5: narrow clamp."},
                    )
            return finish(
                [],
                "same_payload_retry",
                False,
                "same_payload_retry",
                {"action": "do_not_retry_same_payload", "note": "clamped with no remaining narrow."},
            )

    looks_edit = last_reply.get("bytes") is not None or last_reply.get("mode") == "edit"
    if looks_edit:
        surg = next((c for c in planned if c.get("tool") == "execute_ast_surgery"), None)
        if surg:
            return same_or_emit(
                surg,
                "bind_surgery",
                {"action": "follow_next_calls_in_order", "note": "AGENT-3717: edit → surgery dry_run."},
            )

    h, nid = _extract_hash_node(last_reply)
    if h and nid is not None:
        edit = next(
            (
                c
                for c in planned
                if c.get("tool") == "pack_context" and _call_mode(c) == "edit"
            ),
            None,
        )
        if edit:
            return same_or_emit(
                _bind_placeholders(edit, last_reply),
                "bind_edit",
                {"action": "follow_next_calls_in_order", "note": "AGENT-3717: bound pack_context edit."},
            )

    if _is_named_miss(last_reply):
        miss = _named_miss_comprehend(last_reply)
        if miss:
            return same_or_emit(
                miss,
                "named_miss",
                {
                    "action": "retry_with_correct_name_or_comprehend",
                    "note": "AGENT-3718: LIVE-0005 named miss is not an edit bind; comprehend the file.",
                },
            )

    if _graph_path_intent(goal) and (
        _is_named_miss(last_reply) or _graph_path_query_ambiguous(last_reply)
    ):
        miss = _named_miss_comprehend(last_reply)
        if miss:
            return same_or_emit(
                miss,
                "named_miss",
                {
                    "action": "retry_with_correct_name_or_comprehend",
                    "note": "AGENT-3740 / AGENT-3718: 0 or N>1 hits → named_miss comprehend; never a dangling INFERRED hop.",
                },
            )
        return finish(
            [],
            "named_miss",
            False,
            "named_miss",
            {
                "action": "retry_with_correct_name_or_comprehend",
                "note": "AGENT-3740 / AGENT-3718: unresolved or AMBIGUOUS connect/trace name; never emit travel placeholders or INFERRED identity.",
            },
        )

    if last_reply.get("ok") is False:
        rec = _recovery_hint_call(last_reply)
        if rec:
            return same_or_emit(
                rec,
                "recovery_hint",
                {"action": "follow_next_calls_in_order", "note": "AGENT-3717: refuse is the next playbook."},
            )

    if (
        (effective or {}).get("id") == "ponytail_implement"
        and _is_council_pack(prev, last_reply)
        and planned
    ):
        return same_or_emit(
            planned[0],
            "advance",
            {
                "action": "follow_next_calls_in_order",
                "note": "AGENT-3721 Phase 4: Council pack complete → ponytail reuse query. Never surgery-first. Same-payload retry still refused.",
                "upgrade_path": "ponytail_implement",
            },
        )

    if prev:
        idx = _planned_index(planned, prev)
        if idx is not None:
            if idx + 1 >= len(planned):
                if _call_mode(prev) == "land":
                    file = _hub_file_from_reply(last_reply)
                    if file:
                        return same_or_emit(
                            _roam_hub_file(file, last_reply, world_id),
                            "advance",
                            {
                                "action": "follow_next_calls_in_order",
                                "note": "AGENT-3732: land hub identified → pack_context mode=roam on source FILE. Never roam a directory PEG.",
                            },
                        )
                    if path and _is_source_path_token(path):
                        return same_or_emit(
                            _comprehend_hub_file(path, last_reply, world_id),
                            "advance",
                            {
                                "action": "follow_next_calls_in_order",
                                "note": "AGENT-3732: land yielded 0 hubs; skip PEG roam and comprehend the bound FILE.",
                            },
                        )
                    return finish(
                        [],
                        "continuation_unavailable",
                        False,
                        "continuation_unavailable",
                        _land_zero_hubs_hint(),
                    )
                # Playbook lists land+roam; body_steps still include READ.
                if _call_mode(prev) == "roam":
                    file = _hub_file_from_reply(last_reply)
                    if not file:
                        foc = (prev.get("arguments") or {}).get("focus")
                        if isinstance(foc, list) and foc and isinstance(foc[0], str):
                            file = _source_file_token(foc[0])
                    if file:
                        return same_or_emit(
                            _comprehend_hub_file(file, last_reply, world_id),
                            "advance",
                            {
                                "action": "follow_next_calls_in_order",
                                "note": "AGENT-3718: roam hub identified → pack_context mode=comprehend (READ). Do not re-land.",
                            },
                        )
                if (effective or {}).get("id") == "council_design":
                    return finish(
                        [],
                        "done",
                        True,
                        None,
                        {
                            "action": "stop",
                            "note": "AGENT-3721 Phase 4: council_design pack complete; do not auto-implement. Compile a new implement/yagni goal for ponytail_implement. Never emit execute_ast_surgery from this last-reply.",
                            "upgrade_path": "ponytail_implement",
                            "upgrade_when": "new goal with implement/yagni (not this design goal)",
                        },
                    )
                return finish(
                    [],
                    "done",
                    True,
                    None,
                    {"action": "stop", "note": "AGENT-3717: playbook exhausted."},
                )
            nxt = _bind_placeholders(planned[idx + 1], last_reply)
            if _roam_focus_unbound(nxt):
                if path and _is_source_path_token(path):
                    return same_or_emit(
                        _comprehend_hub_file(path, last_reply, world_id),
                        "advance",
                        {
                            "action": "follow_next_calls_in_order",
                            "note": "AGENT-3732: roam focus still a PEG; comprehend the bound FILE instead.",
                        },
                    )
                return finish(
                    [],
                    "continuation_unavailable",
                    False,
                    "continuation_unavailable",
                    _land_zero_hubs_hint(),
                )
            if _call_mode(nxt) == "edit":
                if _edit_unbound(nxt):
                    miss = _named_miss_comprehend(last_reply)
                    if miss:
                        return same_or_emit(
                            miss,
                            "named_miss",
                            {
                                "action": "retry_with_correct_name_or_comprehend",
                                "note": "AGENT-3718: planned edit still unbound; comprehend the file.",
                            },
                        )
                    return finish(
                        [],
                        "named_miss",
                        False,
                        "named_miss",
                        {
                            "action": "retry_with_correct_name_or_land_roam",
                            "note": "AGENT-3718: cannot bind edit without hash+node_id.",
                        },
                    )
                return same_or_emit(
                    nxt,
                    "bind_edit",
                    {"action": "follow_next_calls_in_order", "note": "AGENT-3717: advanced to bound pack_context edit."},
                )
            return same_or_emit(
                nxt,
                "advance",
                {
                    "action": "follow_next_calls_in_order",
                    "note": "AGENT-3718: next unique playbook call (not an edit bind).",
                },
            )

    if prev:
        if _call_mode(prev) == "roam":
            file = _hub_file_from_reply(last_reply)
            if not file:
                foc = (prev.get("arguments") or {}).get("focus")
                if isinstance(foc, list) and foc and isinstance(foc[0], str):
                    file = _source_file_token(foc[0])
            if file:
                return same_or_emit(
                    _comprehend_hub_file(file, last_reply, world_id),
                    "advance",
                    {
                        "action": "follow_next_calls_in_order",
                        "note": "AGENT-3718: roam hub identified → pack_context mode=comprehend (READ). Do not re-land.",
                    },
                )
        if _call_mode(prev) == "land":
            file = _hub_file_from_reply(last_reply)
            if file:
                return same_or_emit(
                    _roam_hub_file(file, last_reply, world_id),
                    "advance",
                    {
                        "action": "follow_next_calls_in_order",
                        "note": "AGENT-3732: land hub identified → pack_context mode=roam on source FILE. Never roam a directory PEG.",
                    },
                )
            return finish(
                [],
                "continuation_unavailable",
                False,
                "continuation_unavailable",
                _land_zero_hubs_hint(),
            )

    return finish(
        [],
        "continuation_unavailable",
        False,
        "continuation_unavailable",
        {"action": "compile_without_last_reply_or_pass_last_call"},
    )


def compile_mission(
    goal: str = "",
    *,
    path: str | None = None,
    name: str | None = None,
    force_playbook: str | None = None,
    world_id: str | None = None,
    last_reply: dict[str, Any] | None = None,
    last_call: dict[str, Any] | None = None,
) -> dict[str, Any]:
    """SelectPlaybook + MissionStep → next_calls / J_estimate / stop_when."""
    if (
        not goal.strip()
        and not (path or "").strip()
        and not (name or "").strip()
        and not force_playbook
        and not _last_reply_present(last_reply)
    ):
        return _base_reply(
            refuse_code="goal_blank",
            refuse_if=["blank_or_whitespace_goal"],
            recovery_hint={
                "action": "provide_nonblank_goal",
                "next_call": {
                    "note": "Pass a non-empty goal and/or path+name. refuse_code=goal_blank (not opaque -32000).",
                    "tool": "mission_compiler",
                },
            },
        )

    p = (path or "").strip() or None
    n = (name or "").strip() or None
    if not p or not n:
        gp, gn = parse_path_name(goal)
        p = p or gp
        n = n or gn
    known = bool(p and n)

    if _last_reply_present(last_reply) and isinstance(last_reply, dict):
        return _compile_continuation(
            goal, p, n, force_playbook, world_id, last_reply, last_call
        )

    selected, q_honesty = select_playbook(goal, p, n, force_playbook)
    if force_playbook and selected is None:
        return _base_reply(
            known_symbol=known,
            refuse_code="unknown_force_playbook",
            refuse_if=["unknown_force_playbook"],
            recovery_hint={
                "action": "use_known_playbook_id",
                "next_call": {"catalog": [x["id"] for x in _PLAYBOOKS]},
            },
            **{k: q_honesty[k] for k in (
                "q_tiebreak_applied",
                "candidates",
                "cal_ok",
                "load_source",
                "maturity_pin_sha256",
                "maturity_pin_content_hash",
                "q_refuse_code",
                "epsilon_j",
            ) if k in q_honesty},
        )
    if selected is None:
        return _base_reply(
            known_symbol=known,
            refuse_code="no_matching_playbook",
            refuse_if=["no_matching_playbook"],
            recovery_hint={
                "action": "narrow_goal_or_force_playbook",
                "next_call": {
                    "note": "Add path::name or explore/understand/explain/sast/navigate/status keywords",
                    "tool": "mission_compiler",
                },
            },
            **{k: q_honesty[k] for k in (
                "q_tiebreak_applied",
                "candidates",
                "cal_ok",
                "load_source",
                "maturity_pin_sha256",
                "maturity_pin_content_hash",
                "q_refuse_code",
                "epsilon_j",
            ) if k in q_honesty},
        )

    if selected["maturity"] == "stub_not_yet":
        return _base_reply(
            playbook_id=selected["id"],
            known_symbol=known,
            refuse_code="playbook_stub_not_yet",
            refuse_if=list(selected["refuse_if"]),
            stop_when=selected["stop_when"],
            mission_steps=list(selected["steps"]),
            playbook_maturity="stub_not_yet",
            recovery_hint={
                "action": "wait_for_owner_ticket",
                "next_call": {
                    "note": "stub_not_yet — use a Full Phase-0 playbook",
                    "playbook_id": selected["id"],
                },
            },
            **{k: q_honesty[k] for k in (
                "q_tiebreak_applied",
                "candidates",
                "cal_ok",
                "load_source",
                "maturity_pin_sha256",
                "maturity_pin_content_hash",
                "q_refuse_code",
                "epsilon_j",
            ) if k in q_honesty},
        )

    forced = bool(force_playbook)
    effective = selected
    if known and not forced:
        if _keep_selected_on_known(selected["id"], goal):
            effective = selected
        else:
            effective = next(x for x in _PLAYBOOKS if x["id"] == "locate_edit_known_symbol")

    steps = list(effective["steps"])
    if known and effective["id"] in ("locate_edit_known_symbol", "locate_known_symbol"):
        steps = [s for s in steps if s != "NAV"]

    pack_path = p or "crates/symbotree-daemon/src/mission_compiler.rs"
    r1b_cheap_first = (
        effective["id"] == "comprehend_known_file"
        and _r1b_cheap_first_applies(pack_path, goal)
    )
    calls = _emit_calls(effective, p, n, world_id, goal, r1b_cheap_first)
    land = _land_emitted(calls)
    q_fields = {
        k: q_honesty[k]
        for k in (
            "q_tiebreak_applied",
            "candidates",
            "cal_ok",
            "load_source",
            "maturity_pin_sha256",
            "maturity_pin_content_hash",
            "q_refuse_code",
            "epsilon_j",
        )
        if k in q_honesty
    }
    if known and land:
        return _base_reply(
            playbook_id=effective["id"],
            known_symbol=True,
            land_emitted=True,
            refuse_code="land_on_known_symbol",
            refuse_if=["land_on_known_symbol"],
            j_estimate=_OPT_J["locate_edit_known_symbol"] + LAND_ON_KNOWN_DELTA_J_FLOOR,
            mission_steps=steps,
            playbook_maturity="full",
            recovery_hint={
                "action": "use_r3_query_edit",
                "next_call": {
                    "tool": "query_ast_node",
                    "arguments": {"path": p, "name": n},
                },
                "delta_j_floor": LAND_ON_KNOWN_DELTA_J_FLOOR,
            },
            **q_fields,
        )

    j_est = effective["j_hat"] if effective["j_hat"] != float("inf") else None
    if r1b_cheap_first:
        j_est = COMPREHEND_R1B_J
    hint = {
        "action": "follow_next_calls_in_order",
        "note": "Consume next_calls[] sequentially; on clamped=true narrow; on context_loss=true lower threshold.",
    }
    if r1b_cheap_first:
        hint = {
            "action": "r1b_cheap_first",
            "note": "CTXPACK-1802 R1b: one source file under ~2300 approx_cl100k; raw-read is cheaper than pack+schema prefix. Do not call pack_context.",
            "path": pack_path,
        }
    elif effective["id"] == "council_design":
        hint = {
            **hint,
            "upgrade_path": "ponytail_implement",
            "upgrade_when": "new goal with implement/yagni; do not auto-implement after this pack",
        }
    stop = (
        "raw-read the source FILE (CTXPACK-1802 R1b); never land; no nameless query"
        if r1b_cheap_first
        else effective["stop_when"]
    )
    return _base_reply(
        ok=True,
        playbook_id=effective["id"],
        next_calls=calls,
        j_estimate=j_est,
        stop_when=stop,
        recovery_hint=hint,
        refuse_if=list(effective["refuse_if"]),
        mission_steps=steps,
        land_emitted=land,
        known_symbol=known,
        playbook_maturity="full",
        prompt_ir=compile_prompt_ir(goal, p, n),
        **q_fields,
    )


TEAM_TICKET = "WORLD-4005"
TEAM_FOLLOW_RATE_FLOOR = 0.95
WATCH_CAP = 64
SUPPORTED_K_3606 = (2, 4)


def _continent_of_path(path: str) -> str | None:
    parts = path.replace("\\", "/").split("/")
    if len(parts) >= 2 and parts[0] == "crates" and parts[1]:
        return parts[1]
    return None


def _locus_covered(path: str, scope: str, target: str) -> bool:
    path = path.replace("\\", "/").strip()
    target = target.strip()
    if path == "allowlist.rs":
        path = "crates/symbotree-daemon/src/allowlist.rs"
    if scope in ("file", "hub"):
        return path == target
    if scope == "continent":
        c = _continent_of_path(path)
        return (c == target) if c else path == target
    return False


def _is_placeholder_focus(v: Any) -> bool:
    if v is None:
        return True
    if isinstance(v, str):
        s = v.strip()
        return not s or s.startswith("<")
    if isinstance(v, list):
        return not v or all(_is_placeholder_focus(x) for x in v)
    return False


def _bind_peg_focus(calls: list[dict[str, Any]], file: str) -> bool:
    for c in calls:
        if c.get("tool") != "pack_context":
            continue
        mode = (c.get("arguments") or {}).get("mode")
        if mode not in ("roam", "evolve"):
            continue
        args = c.setdefault("arguments", {})
        cur = args.get("focus")
        if _is_placeholder_focus(cur):
            args["focus"] = [file]
        return True
    land = next(
        (
            c
            for c in calls
            if c.get("tool") == "pack_context"
            and (c.get("arguments") or {}).get("mode") == "land"
        ),
        None,
    )
    if land is None:
        return False
    wid = (land.get("arguments") or {}).get("world_id") or "mission-3702"
    calls.append(
        {
            "tool": "pack_context",
            "arguments": {"mode": "roam", "world_id": wid, "focus": [file]},
        }
    )
    return True


def _write_targets(calls: list[dict[str, Any]]) -> list[str]:
    out: list[str] = []
    for c in calls:
        args = c.get("arguments") or {}
        mode = args.get("mode")
        surgery = c.get("tool") == "execute_ast_surgery"
        edit = c.get("tool") == "pack_context" and mode == "edit"
        if surgery or edit:
            p = args.get("path") or ""
            if p and not str(p).startswith("<"):
                if p == "allowlist.rs":
                    p = "crates/symbotree-daemon/src/allowlist.rs"
                out.append(p)
    return out


def _continent_source_file(scope: str, target: str) -> str:
    t = target.strip()
    if scope in ("file", "hub") or t.endswith(".rs") or "/" in t:
        return t
    return f"crates/{t}/src/lib.rs"


def _tenant_partition(world_id: str) -> str:
    wid = world_id.strip()
    if wid.startswith("tenant:"):
        tid = wid[len("tenant:") :].split(":")[0].strip()
        if tid:
            return tid
    import hashlib

    return hashlib.sha256(wid.encode()).hexdigest()[:16]


def compile_team(
    plan: dict[str, Any],
    *,
    goals: list[dict[str, Any]] | None = None,
    peg_focus_hints: list[str] | None = None,
    caller_tenant_world: str | None = None,
    allow_compiler_k8: bool = False,
    world_id: str | None = None,
) -> dict[str, Any]:
    """WORLD-4005: K Fluency playbooks from a 3606 plan. Not an MCP tool."""
    goals = list(goals or [])
    hints = [h.strip() for h in (peg_focus_hints or []) if h.strip()][:WATCH_CAP]
    assignments = list(plan.get("assignments") or [])
    k = len(assignments)
    compiler_k8 = bool(allow_compiler_k8 and k == 8)

    def refuse(code: str) -> dict[str, Any]:
        return {
            "ok": False,
            "ticket": TEAM_TICKET,
            "epic": "WORLD-4000",
            "team_k": k,
            "playbooks": [],
            "chat_used": False,
            "mcp_tools_new": 0,
            "meaning_refused": False,
            "hess_ok": None,
            "nli_ok": None,
            "job_a_non_steal": True,
            "never_reland": True,
            "peg_focus_bound": False,
            "follow_rate": None,
            "refuse_code": code,
            "b5_live_swarm_claimed": False,
            "live_K_agent_cursor_swarm": False,
            "eval_kind": "fixture",
            "compiler_k8_not_3606_w6": compiler_k8,
            "supported_k_3606": list(SUPPORTED_K_3606),
            "cross_tenant_leakage": 0,
            "next_calls": [],
        }

    if caller_tenant_world:
        want = _tenant_partition(caller_tenant_world)
        for g in goals:
            wid = g.get("world_id") or world_id
            if wid and _tenant_partition(str(wid)) != want:
                return refuse("cross_tenant_assignment")
        if world_id and _tenant_partition(world_id) != want:
            return refuse("cross_tenant_assignment")
        for h in hints:
            if h.startswith("tenant:"):
                tid = h[len("tenant:") :].split(":")[0]
                if tid and _tenant_partition(f"tenant:{tid}:peg") != want:
                    return refuse("cross_tenant_peg_pull")

    if plan.get("overlap_refuse") or plan.get("refuse_reason") == "overlap_refuse":
        return refuse("overlap_refuse")
    if plan.get("empty_score_set") or not assignments:
        return refuse("empty_score_set" if plan.get("empty_score_set") else "empty_plan")
    if not plan.get("ok"):
        return refuse(str(plan.get("refuse_reason") or "plan_refused"))
    k_ok = k in SUPPORTED_K_3606 or (allow_compiler_k8 and k == 8)
    if not k_ok:
        return refuse("unsupported_k")

    by_id = {g.get("agent_id"): g for g in goals}
    playbooks: list[dict[str, Any]] = []
    any_steal = False
    for a in assignments:
        aid = a.get("agent_id") or ""
        scope = a.get("scope") or "continent"
        target = a.get("target") or ""
        g = by_id.get(aid) or {}
        goal_text = g.get("goal") or f"explore unknown crate atlas on continent {target}"
        reply = compile_mission(
            goal_text,
            path=g.get("path"),
            name=g.get("name"),
            force_playbook=g.get("force_playbook"),
            world_id=g.get("world_id") or world_id,
            last_reply=g.get("last_reply"),
            last_call=g.get("last_call"),
        )
        calls = list(reply.get("next_calls") or [])
        job_a = reply.get("playbook_id") == "locate_edit_known_symbol"
        peg_bound = False
        focus = None
        if job_a:
            if reply.get("land_emitted"):
                reply["ok"] = False
                reply["next_calls"] = []
                reply["refuse_code"] = "job_a_stolen"
                calls = []
            for c in calls:
                p = (c.get("arguments") or {}).get("path")
                if p:
                    focus = p
                    break
        else:
            hint = next((h for h in hints if _locus_covered(h, scope, target)), None)
            default_file = _continent_source_file(scope, target)
            file = hint or default_file
            if _bind_peg_focus(calls, file):
                peg_bound = hint is not None
                focus = file
            reply["next_calls"] = calls
        writes = _write_targets(calls)
        if any(not _locus_covered(p, scope, target) for p in writes):
            any_steal = True
            reply["ok"] = False
            reply["next_calls"] = []
            reply["refuse_code"] = "out_of_lease_next_calls"
            calls = []
            focus = None
            peg_bound = False
        job_a_ok = (
            (
                reply.get("playbook_id") == "locate_edit_known_symbol"
                and not reply.get("land_emitted")
                and not reply.get("q_tiebreak_applied")
                and reply.get("ok")
            )
            if job_a
            else True
        )
        tape = dict(reply)
        tape.update(
            {
                "agent_id": aid,
                "lease_scope": scope,
                "lease_target": target,
                "focus": focus,
                "peg_focus_bound": peg_bound,
                "job_a_non_steal": job_a_ok,
                "never_reland": True,
                "chat_used": False,
                "team_k": k,
                "team_agent_id": aid,
                "mcp_tools_new": 0,
            }
        )
        playbooks.append(tape)

    ok_books = [p for p in playbooks if p.get("ok")]
    follow = 1.0 if ok_books else 0.0
    all_ok = all(p.get("ok") for p in playbooks) and not any_steal
    return {
        "ok": all_ok,
        "ticket": TEAM_TICKET,
        "epic": "WORLD-4000",
        "team_k": k,
        "playbooks": playbooks,
        "chat_used": False,
        "mcp_tools_new": 0,
        "meaning_refused": False,
        "hess_ok": None,
        "nli_ok": None,
        "job_a_non_steal": all(p.get("job_a_non_steal") for p in playbooks),
        "never_reland": True,
        "peg_focus_bound": any(p.get("peg_focus_bound") for p in playbooks),
        "follow_rate": follow,
        "refuse_code": "out_of_lease_next_calls" if any_steal else None,
        "b5_live_swarm_claimed": False,
        "live_K_agent_cursor_swarm": False,
        "eval_kind": "fixture",
        "compiler_k8_not_3606_w6": compiler_k8,
        "supported_k_3606": list(SUPPORTED_K_3606),
        "cross_tenant_leakage": 0,
        "next_calls": [],
    }


def resolve_unlock(root: Path | str) -> dict[str, Any]:
    root = Path(root)
    env = os.environ.get(UNLOCK_ENV, "")
    if env in ("1", "true", "TRUE", "granted", "Granted"):
        return {"status": "present", "source": "env", "present": True}
    art = root / UNLOCK_ARTIFACT_REL
    if art.is_file():
        text = art.read_text(encoding="utf-8")
        if UNLOCK_ID in text and "granted" in text:
            return {"status": "present", "source": "artifact", "present": True}
        return {
            "status": "absent",
            "reason": "artifact_present_but_not_granted",
            "present": False,
        }
    return {"status": "absent", "reason": "unlock_absent", "present": False}


def mcp_mission_refuse(root: Path | str = ".") -> dict[str, Any]:
    """Structured refuse for MCP `mission` — tool not in default catalog."""
    unlock = resolve_unlock(root)
    if unlock["present"]:
        return {
            "ok": False,
            "tool": "mission",
            "refuse_code": "mission_mcp_not_registered",
            "ticket": TICKET,
            "reason": (
                "Unlock present but AGENT-3702 keeps mcp_tools_new=0: use "
                "library/bin/orchestrator/skill."
            ),
            "recovery_hint": {
                "action": "use_library_or_bin",
                "next_call": {
                    "tool": "symbotree-mission-compiler",
                    "note": "compile_mission — not MCP",
                },
            },
            "unlock_id": UNLOCK_ID,
            "unlock_present": True,
            "mcp_tools_new": 0,
        }
    return {
        "ok": False,
        "tool": "mission",
        "refuse_code": "mission_mcp_locked",
        "ticket": TICKET,
        "reason": (
            "MCP tool `mission` is locked: unlock human_unlock_3702_mcp_mission absent. "
            "Use Rust library / bin / Python orchestrator / Cursor skill."
        ),
        "recovery_hint": {
            "action": "use_orchestrator_or_skill",
            "next_call": {
                "tool": "mission_compiler",
                "note": "compile_mission(goal); follow next_calls[]",
            },
            "unlock_id": UNLOCK_ID,
            "unlock_artifact": UNLOCK_ARTIFACT_REL,
            "unlock_env": UNLOCK_ENV,
        },
        "unlock_present": False,
        "mcp_tools_new": 0,
    }


def run_scripted_eval() -> dict[str, Any]:
    fixtures = [
        {
            "goal": "edit allowlist.rs::from_names",
            "expect_playbook": "locate_edit_known_symbol",
            "expect_first": "query_ast_node",
            "expect_seq": ["query_ast_node", "pack_context"],
            "no_land": True,
        },
        {
            "goal": "explore unknown crate atlas",
            "expect_playbook": "explore_unknown_crate",
            "expect_first": "pack_context",
            "expect_seq": ["pack_context"],
            "no_land": False,
        },
        {
            "goal": "run sast scan on known file",
            "path": "samples/intent/raw_sql.c",
            "expect_playbook": "sast_known_file",
            "expect_first": "run_sast_scan",
            "expect_seq": ["run_sast_scan"],
            "no_land": True,
        },
        {
            "goal": "drain heal queue",
            "expect_playbook": "heal_queue_drain",
            "expect_first": "list_heal_queue",
            "expect_seq": ["list_heal_queue"],
            "no_land": True,
        },
        {
            "goal": "heal and sast known file",
            "path": "samples/intent/raw_sql.c",
            "expect_playbook": "heal_sast_known_file",
            "expect_first": "list_heal_queue",
            "expect_seq": ["list_heal_queue", "run_sast_scan"],
            "no_land": True,
        },
        {
            "goal": "resume null-delta evolve since H(S)",
            "expect_playbook": "resume_null_delta",
            "expect_first": "pack_context",
            "expect_seq": ["pack_context"],
            "no_land": True,
        },
        {
            "goal": "locate symbol allowlist.rs::from_names",
            "expect_playbook": "locate_known_symbol",
            "expect_first": "query_ast_node",
            "expect_seq": ["query_ast_node"],
            "no_land": True,
        },
        {
            "goal": "closed-loop promote status",
            "expect_playbook": "closed_loop_status",
            "expect_first": "list_promote_status",
            "expect_seq": ["list_promote_status", "run_closed_loop"],
            "no_land": True,
        },
        {
            "goal": "edit allowlist.rs::from_names",
            "path": "crates/symbotree-daemon/src/allowlist.rs",
            "name": "from_names",
            "expect_playbook": "locate_edit_known_symbol",
            "expect_first": "query_ast_node",
            "expect_seq": ["query_ast_node", "pack_context"],
            "no_land": True,
        },
        {
            "goal": "How does the mission compiler SelectPlaybook work",
            "expect_playbook": "explore_unknown_crate",
            "expect_first": "pack_context",
            "expect_seq": ["pack_context"],
            "no_land": False,
        },
        {
            "goal": "Understand the fluency feature including parameterized_query",
            "expect_playbook": "comprehend_known_file",
            "expect_first": "pack_context",
            "expect_seq": ["pack_context"],
            "no_land": True,
        },
        {
            "goal": "understand allowlist.rs::from_names",
            "expect_playbook": "locate_known_symbol",
            "expect_first": "query_ast_node",
            "expect_seq": ["query_ast_node", "pack_context"],
            "no_land": True,
        },
        {
            "goal": "how does crates/symbotree-daemon/src/allowlist.rs::from_names work",
            "expect_playbook": "locate_known_symbol",
            "expect_first": "query_ast_node",
            "expect_seq": ["query_ast_node", "pack_context"],
            "no_land": True,
        },
        {
            "goal": "Can we improve the fluency feature in symbotree",
            "expect_playbook": "comprehend_known_file",
            "expect_first": "pack_context",
            "expect_seq": ["pack_context"],
            "no_land": True,
        },
        {
            "goal": "how does crates/symbotree-daemon/src/mission_compiler.rs work",
            "expect_playbook": "comprehend_known_file",
            "expect_first": "pack_context",
            "expect_seq": ["pack_context"],
            "no_land": True,
        },
        {
            "goal": "how should we architect the next fluency rail",
            "expect_playbook": "council_design",
            "expect_first": "pack_context",
            "expect_seq": ["pack_context"],
            "no_land": True,
        },
        {
            "goal": "read allowlist.rs::from_names",
            "expect_playbook": "locate_known_symbol",
            "expect_first": "query_ast_node",
            "expect_seq": ["query_ast_node", "pack_context"],
            "no_land": True,
        },
    ]
    land_ok = land_n = first_ok = first_n = follow_ok = follow_n = 0
    for f in fixtures:
        r = compile_mission(
            f["goal"],
            path=f.get("path"),
            name=f.get("name"),
        )
        if f["no_land"] or r.get("known_symbol"):
            land_n += 1
            if not r.get("land_emitted"):
                land_ok += 1
        first_n += 1
        first = (r.get("next_calls") or [{}])[0].get("tool")
        if r.get("ok") and first == f["expect_first"] and r.get("playbook_id") == f["expect_playbook"]:
            first_ok += 1
        if r.get("ok") and f["expect_seq"]:
            follow_n += 1
            got = [c.get("tool") for c in r.get("next_calls") or []]
            if got == list(f["expect_seq"]):
                follow_ok += 1

    bare_j = _OPT_J["locate_edit_known_symbol"]
    known = compile_mission("edit allowlist.rs::from_names")
    j_eq = (
        bool(known.get("ok"))
        and known.get("j_estimate") == bare_j
        and not known.get("land_emitted")
    )
    land_skip = 1.0 if land_n == 0 else land_ok / land_n
    first_rate = 1.0 if first_n == 0 else first_ok / first_n
    follow_rate = 1.0 if follow_n == 0 else follow_ok / follow_n
    gate = land_skip >= 1.0 and first_rate >= 0.95 and follow_rate >= 0.95 and j_eq
    return {
        "fixture_count": len(fixtures),
        "land_skip_rate": land_skip,
        "first_call_optimal_rate": first_rate,
        "follow_rate": follow_rate,
        "known_symbol_j_equals_bare_query_edit": j_eq,
        "bare_query_edit_j": bare_j,
        "mcp_tools_new": 0,
        "gate_pass": gate,
    }


LOVABILITY_MIN_RATE = 0.95

_LOVABILITY_CARD_GOALS = (
    "how should we architect the next fluency rail",
    "implement via ponytail",
    "Can we improve the fluency feature in symbotree",
    "how does pack_context work",
    "what is a playbook in this compiler",
    "edit allowlist.rs::from_names",
    "understand allowlist.rs::from_names",
    "/plan the fluency compiler",
    "/simplify the helper",
    "verify this",
    "search the repo for from_names",
    "how does crates/symbotree-daemon/src/mission_compiler.rs work",
    "implement the fluency skill helper",
    "yagni shortest working diff",
    "explain ctxpack session accounting",
    "what is the world field",
    "security-review crates/symbotree-daemon/src/allowlist.rs",
    "apply parameterized_query template",
    "how should we architect fluency xml tool schema",
    "locate symbol allowlist.rs::from_names",
)


def _face_names_first_call(reply: dict[str, Any]) -> bool:
    face = reply.get("face") or {}
    plain = face.get("next_move_plain") or ""
    calls = reply.get("next_calls") or []
    if not calls:
        return plain == "Stop. No next tool call."
    return (calls[0].get("tool") or "") in plain


def _first_call_is_not_surgery(reply: dict[str, Any]) -> bool:
    calls = reply.get("next_calls") or []
    if not calls:
        return True
    return calls[0].get("tool") != "execute_ast_surgery"


def run_lovability_eval() -> dict[str, Any]:
    """AGENT-3722 Phase 3: lovability suite F15–F18 (scripted; no live agent)."""
    compiler = "crates/symbotree-daemon/src/mission_compiler.rs"
    f15_ok = f16_ok = 0
    for goal in _LOVABILITY_CARD_GOALS:
        reply = compile_mission(goal)
        if _first_call_is_not_surgery(reply):
            f15_ok += 1
        if _face_names_first_call(reply):
            f16_ok += 1

    recovery_goals = [
        compile_mission(
            "how should we architect the next fluency rail",
            last_call={
                "tool": "pack_context",
                "arguments": {
                    "mode": "comprehend",
                    "path": compiler,
                    "note": "AGENT-3721 council_design: Design pack; never land; never execute_ast_surgery. Upgrade path = ponytail_implement / Job A after a new implement/edit goal.",
                },
            },
            last_reply={
                "ok": False,
                "refuse_code": "demo",
                "recovery_hint": {
                    "next_call": {
                        "tool": "pack_context",
                        "arguments": {
                            "mode": "comprehend",
                            "path": compiler,
                            "note": "AGENT-3721 council_design: Design pack; never land; never execute_ast_surgery. Upgrade path = ponytail_implement / Job A after a new implement/edit goal.",
                        }
                    }
                },
            },
        ),
        compile_mission(
            "explore unknown crate atlas",
            last_call={
                "tool": "pack_context",
                "arguments": {
                    "mode": "comprehend",
                    "path": "crates/symbotree-daemon/src/allowlist.rs",
                    "threshold": 80,
                },
            },
            last_reply={
                "ok": True,
                "context_loss": True,
                "mode": "comprehend",
                "path": "crates/symbotree-daemon/src/allowlist.rs",
                "threshold": 80,
            },
        ),
        compile_mission(
            "apply parameterized_query template",
            last_call={
                "tool": "query_ast_node",
                "arguments": {
                    "name": "RawSQLExecution",
                    "path": "samples/heal-queue/known_bug.rs",
                },
            },
            last_reply={
                "ok": True,
                "not_found": True,
                "match_count": 0,
                "name": "RawSQLExecution",
                "path": "samples/heal-queue/known_bug.rs",
                "tool": "query_ast_node",
            },
        ),
    ]

    def _recovery_ok(reply: dict[str, Any]) -> bool:
        face = reply.get("face") or {}
        if not (face.get("recovery_plain") or ""):
            return False
        kind = reply.get("continuation_kind")
        calls = reply.get("next_calls") or []
        if kind == "same_payload_retry":
            return calls == [] and _face_names_first_call(reply)
        if kind == "lower_threshold":
            return (
                len(calls) == 1
                and calls[0].get("tool") == "pack_context"
                and _face_names_first_call(reply)
            )
        if kind == "named_miss":
            args = calls[0].get("arguments") if calls else {}
            return (
                len(calls) == 1
                and calls[0].get("tool") == "pack_context"
                and args.get("mode") == "comprehend"
                and not reply.get("land_emitted")
                and _face_names_first_call(reply)
            )
        return False

    f17_ok = sum(1 for reply in recovery_goals if _recovery_ok(reply))
    lexicon = (
        ("how should we architect the next fluency rail", compiler),
        ("Can we improve the fluency feature in symbotree", compiler),
        ("how does pack_context work", "crates/symbotree-daemon/src/platform.rs"),
        ("what is a playbook in this compiler", compiler),
        ("what is the world field", "crates/symbotree-daemon/src/world.rs"),
        (
            "how does crates/symbotree-daemon/src/mission_compiler.rs work",
            compiler,
        ),
    )
    f18_ok = 0
    for goal, path in lexicon:
        reply = compile_mission(goal)
        calls = reply.get("next_calls") or []
        first = calls[0] if calls else {}
        args = first.get("arguments") or {}
        if (
            not reply.get("land_emitted")
            and first.get("tool") == "pack_context"
            and args.get("mode") == "comprehend"
            and args.get("path") == path
            and _is_source_path_token(path)
        ):
            f18_ok += 1

    f15 = f15_ok / len(_LOVABILITY_CARD_GOALS)
    f16 = f16_ok / len(_LOVABILITY_CARD_GOALS)
    f17 = f17_ok / len(recovery_goals)
    f18 = f18_ok / len(lexicon)
    return {
        "fixture_count": len(_LOVABILITY_CARD_GOALS) + len(recovery_goals) + len(lexicon),
        "f15_compile_first": f15,
        "f16_unmissable_next": f16,
        "f17_recovery_playbook": f17,
        "f18_cheap_first_stream": f18,
        "mcp_tools_new": 0,
        "playbook_count": len(_PLAYBOOKS),
        "gate_pass": (
            f15 >= LOVABILITY_MIN_RATE
            and f16 >= LOVABILITY_MIN_RATE
            and f17 >= 1.0
            and f18 >= LOVABILITY_MIN_RATE
            and len(_PLAYBOOKS) <= MAX_PLAYBOOKS
        ),
    }


_FACE_VENDOR_FINGERPRINTS = (
    "act as claude",
    "act as devin",
    "you are chatgpt",
    "openai system prompt",
)


def _face_fingerprint_clean(reply: dict[str, Any]) -> bool:
    dumped = json.dumps(reply.get("face") or {}).lower()
    return all(banned not in dumped for banned in _FACE_VENDOR_FINGERPRINTS) and all(
        c.get("tool") != "face" for c in (reply.get("next_calls") or [])
    )


def run_self_evolution_eval() -> dict[str, Any]:
    """AGENT-3722: scripted self-evolution loop (scheduled CI; not hot-path)."""
    compiler = "crates/symbotree-daemon/src/mission_compiler.rs"
    design = compile_mission("how should we design the fluency self-evolution loop")
    design_calls = design.get("next_calls") or []
    design_first = design_calls[0] if design_calls else {}
    design_args = design_first.get("arguments") or {}
    design_council = (
        design.get("playbook_id") == "council_design"
        and design.get("j_estimate") == 90.0
        and design.get("land_emitted") is False
        and design_first.get("tool") == "pack_context"
        and design_args.get("mode") == "comprehend"
        and design_args.get("path") == compiler
        and all(c.get("tool") != "execute_ast_surgery" for c in design_calls)
    )

    done = compile_mission(
        "how should we design the fluency self-evolution loop",
        last_call={
            "tool": "pack_context",
            "arguments": {
                "mode": "comprehend",
                "path": compiler,
                "note": "AGENT-3721 council_design: Design pack; never land; never execute_ast_surgery. Upgrade path = ponytail_implement / Job A after a new implement/edit goal.",
            },
        },
        last_reply={
            "tool": "pack_context",
            "mode": "comprehend",
            "ok": True,
            "path": compiler,
            "clamped": False,
            "context_loss": False,
        },
    )
    council_done = (
        done.get("continuation_kind") == "done"
        and done.get("next_calls") == []
        and (done.get("recovery_hint") or {}).get("upgrade_path") == "ponytail_implement"
        and (done.get("face") or {}).get("next_move_plain") == "Stop. No next tool call."
    )

    implement = compile_mission("implement the fluency self-evolution runbook")
    implement_calls = implement.get("next_calls") or []
    implement_surgery_first = bool(implement_calls) and implement_calls[0].get(
        "tool"
    ) == "execute_ast_surgery"
    implement_ponytail = (
        implement.get("playbook_id") == "ponytail_implement"
        and implement.get("j_estimate") == 240.0
        and implement.get("land_emitted") is False
        and bool(implement_calls)
        and implement_calls[0].get("tool") == "query_ast_node"
        and not implement_surgery_first
    )

    fresh = compile_mission("implement the fluency rail we just designed")
    fresh_implement_without_council = (
        fresh.get("playbook_id") == "ponytail_implement"
        and fresh.get("j_estimate") == 240.0
        and all(
            c.get("tool") != "execute_ast_surgery" for c in (fresh.get("next_calls") or [])
        )
    )

    verify = compile_mission("verify this")
    verify_on_apply = (
        verify.get("playbook_id") == "verify_on_apply"
        and verify.get("j_estimate") == 160.0
        and verify.get("land_emitted") is False
    )

    soak = compile_mission("scheduled e-infinity soak for hub coverage")
    soak_first = (soak.get("next_calls") or [{}])[0]
    soak_scheduled = (
        soak.get("playbook_id") == "scheduled_e_infinity_soak"
        and soak.get("j_estimate") == 2800.0
        and soak.get("land_emitted") is True
        and (soak_first.get("arguments") or {}).get("mode") == "land"
    )

    face_ok = all(
        _face_fingerprint_clean(r)
        for r in (design, done, implement, fresh, verify, soak)
    )

    # Design + last-reply `done` on lexicon FILEs that do not steal soak/heal/sast/Mut.
    lexicon_design: tuple[tuple[str, str], ...] = (
        (
            "how should we design pack_context for the recipe",
            "crates/symbotree-daemon/src/platform.rs",
        ),
        (
            "how should we design the world field",
            "crates/symbotree-daemon/src/world.rs",
        ),
        (
            "how should we design allowlist",
            "crates/symbotree-daemon/src/allowlist.rs",
        ),
        (
            "how should we design the daemon",
            "crates/symbotree-daemon/src/lib.rs",
        ),
        (
            "how should we design closed_loop",
            "crates/symbotree-bootstrap/src/lib.rs",
        ),
    )
    lexicon_faces: list[dict[str, Any]] = []
    lexicon_design_ok = True
    for goal, path in lexicon_design:
        start = compile_mission(goal)
        finished = compile_mission(
            goal,
            last_call={
                "tool": "pack_context",
                "arguments": {
                    "mode": "comprehend",
                    "path": path,
                    "note": "AGENT-3721 council_design: Design pack; never land; never execute_ast_surgery. Upgrade path = ponytail_implement / Job A after a new implement/edit goal.",
                },
            },
            last_reply={
                "tool": "pack_context",
                "mode": "comprehend",
                "ok": True,
                "path": path,
                "clamped": False,
                "context_loss": False,
            },
        )
        lexicon_faces.extend((start, finished))
        start_calls = start.get("next_calls") or []
        start_first = start_calls[0] if start_calls else {}
        start_args = start_first.get("arguments") or {}
        if not (
            start.get("playbook_id") == "council_design"
            and start.get("j_estimate") == 90.0
            and start.get("land_emitted") is False
            and start_first.get("tool") == "pack_context"
            and start_args.get("mode") == "comprehend"
            and start_args.get("path") == path
            and all(c.get("tool") != "execute_ast_surgery" for c in start_calls)
            and finished.get("continuation_kind") == "done"
            and finished.get("next_calls") == []
            and (finished.get("recovery_hint") or {}).get("upgrade_path")
            == "ponytail_implement"
            and _face_fingerprint_clean(start)
            and _face_fingerprint_clean(finished)
        ):
            lexicon_design_ok = False
            break

    lexicon_implement: tuple[tuple[str, str], ...] = (
        (
            "implement pack_context recipe coverage",
            "crates/symbotree-daemon/src/platform.rs",
        ),
        (
            "implement world recipe coverage",
            "crates/symbotree-daemon/src/world.rs",
        ),
        (
            "implement allowlist recipe coverage",
            "crates/symbotree-daemon/src/allowlist.rs",
        ),
    )
    lexicon_implement_ok = True
    for goal, path in lexicon_implement:
        reply = compile_mission(goal)
        lexicon_faces.append(reply)
        reply_calls = reply.get("next_calls") or []
        reply_first = reply_calls[0] if reply_calls else {}
        reply_args = reply_first.get("arguments") or {}
        if not (
            reply.get("playbook_id") == "ponytail_implement"
            and reply.get("j_estimate") == 240.0
            and reply.get("land_emitted") is False
            and reply_first.get("tool") == "query_ast_node"
            and reply_args.get("path") == path
            and all(c.get("tool") != "execute_ast_surgery" for c in reply_calls)
            and _face_fingerprint_clean(reply)
        ):
            lexicon_implement_ok = False
            break

    face_ok = face_ok and all(_face_fingerprint_clean(r) for r in lexicon_faces)
    gate_pass = (
        design_council
        and council_done
        and implement_ponytail
        and not implement_surgery_first
        and fresh_implement_without_council
        and verify_on_apply
        and soak_scheduled
        and face_ok
        and lexicon_design_ok
        and lexicon_implement_ok
        and len(_PLAYBOOKS) == 20
        and len(_PLAYBOOKS) <= MAX_PLAYBOOKS
    )
    return {
        "design_council": design_council,
        "council_done": council_done,
        "implement_ponytail": implement_ponytail,
        "implement_surgery_first": implement_surgery_first,
        "fresh_implement_without_council": fresh_implement_without_council,
        "verify_on_apply": verify_on_apply,
        "soak_scheduled": soak_scheduled,
        "face_fingerprint_clean": face_ok,
        "lexicon_design_ok": lexicon_design_ok,
        "lexicon_implement_ok": lexicon_implement_ok,
        "lexicon_file_count": len(lexicon_design),
        "mcp_tools_new": 0,
        "playbook_count": len(_PLAYBOOKS),
        "gate_pass": gate_pass,
    }


def harness_optimal_beats_naive() -> dict[str, Any]:
    """Mirror Rust agent_tool_paths::harness_optimal_beats_naive (LOAD=0 CI)."""
    # Naive / optimal tables (frozen constants).
    jobs = {
        "locate_edit_known_symbol": {"Jn": 1900.0, "Jo": 220.0},
        "explore_unknown_crate": {"Jn": 2694.0, "Jo": 1623.0},
        "heal_sast_known_file": {"Jn": 1294.0, "Jo": 140.0},
        "world_navigate": {"Jn": 2770.0, "Jo": 2270.0},
        "closed_loop_status": {"Jn": 1334.0, "Jo": 180.0},
        "locate_known_symbol": {"Jn": 1900.0, "Jo": 130.0},
        "sast_known_file": {"Jn": 1244.0, "Jo": 90.0},
        "heal_queue_drain": {"Jn": 1224.0, "Jo": 70.0},
        "resume_null_delta": {"Jn": 1154.0, "Jo": 100.0},
        "heavy_roam_explore": {"Jn": 2694.0, "Jo": 2057.0},
    }
    gammas = {k: v["Jn"] / v["Jo"] for k, v in jobs.items()}
    g_list = sorted(gammas.values())
    n = len(g_list)
    med = (g_list[n // 2 - 1] + g_list[n // 2]) / 2.0 if n % 2 == 0 else g_list[n // 2]
    g_wo = sorted(v for k, v in gammas.items() if k != "heavy_roam_explore")
    nw = len(g_wo)
    med_wo = (g_wo[nw // 2 - 1] + g_wo[nw // 2]) / 2.0 if nw % 2 == 0 else g_wo[nw // 2]
    g_known = gammas["locate_edit_known_symbol"]
    g_explore = gammas["explore_unknown_crate"]
    j_n, j_o = jobs["locate_edit_known_symbol"]["Jn"], jobs["locate_edit_known_symbol"]["Jo"]
    known_third = j_o <= j_n / 3.0
    land_j = j_o + 1154.0
    land_g = j_n / land_j
    land_caught = land_g < 6.0 or land_j > j_n / 3.0
    failures: list[str] = []
    for k, v in jobs.items():
        if not (v["Jo"] < v["Jn"]):
            failures.append(f"{k}: J_opt not < J_naive")
    if not known_third:
        failures.append("known-symbol J_opt > J_naive/3")
    if g_known < 6.0:
        failures.append(f"known-symbol Γ={g_known} < 6")
    if g_explore < 1.5:
        failures.append(f"explore Γ={g_explore} < 1.5")
    if med < 2.0:
        failures.append(f"suite median Γ={med} < 2")
    if med_wo < 2.0:
        failures.append(f"suite median without heavy-roam Γ={med_wo} < 2")
    if not land_caught:
        failures.append("land-on-known regression not caught")
    return {
        "name": "harness_optimal_beats_naive",
        "ok": len(failures) == 0,
        "ticket": "AGENT-3703",
        "known_symbol": {
            "gamma": g_known,
            "J_naive": j_n,
            "J_opt": j_o,
            "j_opt_le_naive_third": known_third,
        },
        "explore": {"gamma": g_explore},
        "suite_median_gamma": med,
        "suite_median_gamma_without_heavy_roam": med_wo,
        "heavy_roam_gamma": gammas["heavy_roam_explore"],
        "heavy_roam_flips_median": False,
        "land_on_known_regression": {
            "simulated_j": land_j,
            "simulated_gamma": land_g,
            "caught_by_harness": land_caught,
        },
        "failures": failures,
    }


def ci_gate_report(root: Path | str = ".") -> dict[str, Any]:
    root = Path(root)
    unlock = resolve_unlock(root)
    eval_r = run_scripted_eval()
    harness = harness_optimal_beats_naive()
    blank = compile_mission("   ")
    force = compile_mission("anything", force_playbook="closed_loop_status")
    return {
        "ticket": TICKET,
        "epic": EPIC,
        "compiler_origin": COMPILER_ORIGIN,
        "ok": bool(
            eval_r["gate_pass"]
            and harness.get("ok")
            and blank.get("refuse_code") == "goal_blank"
            and force.get("ok")
            and force.get("playbook_id") == "closed_loop_status"
            and not unlock["present"]
        ),
        "scripted_eval": eval_r,
        "harness_optimal_beats_naive": harness,
        "blank_goal_refuse_code": blank.get("refuse_code"),
        "force_playbook_ok": force.get("ok"),
        "force_playbook_id": force.get("playbook_id"),
        "mcp_mission_refuse": mcp_mission_refuse(root),
        "mcp_tools_new": 0,
        "mission_on_edge": False,
        "unlock_id": UNLOCK_ID,
        "unlock_present": unlock["present"],
        "maturity_sha256_pin": MATURITY_SHA256_PIN,
        "weight_source": weight_source(),
        "j_model": {"alpha": ALPHA, "beta": BETA, "gamma": GAMMA},
        "playbook_count": len(_PLAYBOOKS),
        "max_playbooks": MAX_PLAYBOOKS,
        "land_on_known_delta_j_floor": LAND_ON_KNOWN_DELTA_J_FLOOR,
        "stress_test": {
            "when_mission_worse_than_bare_query_edit": (
                "If compiler prepended land/roam/comprehend on known (path,name) "
                f"— ΔJ ≥ +{LAND_ON_KNOWN_DELTA_J_FLOOR} vs J_opt=220"
            ),
            "proof": (
                "compile_mission(allowlist.rs::from_names).j_estimate == 220; "
                "land_emitted=false"
            ),
        },
    }


def locate_mission_bin(root: Path | str | None = None) -> Path | None:
    root = Path(root) if root else Path(__file__).resolve().parents[3]
    candidates = [
        root / "target" / "debug" / "symbotree-mission-compiler",
        root / "target" / "release" / "symbotree-mission-compiler",
    ]
    for c in candidates:
        if c.is_file():
            return c
    return None


def run_mission_bin(args: list[str], root: Path | str | None = None) -> dict[str, Any]:
    bin_path = locate_mission_bin(root)
    if bin_path is None:
        raise RuntimeError("symbotree-mission-compiler binary not found; build daemon first")
    proc = subprocess.run(
        [str(bin_path), *args],
        check=False,
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        raise RuntimeError(proc.stderr or proc.stdout or "mission bin failed")
    return json.loads(proc.stdout)
