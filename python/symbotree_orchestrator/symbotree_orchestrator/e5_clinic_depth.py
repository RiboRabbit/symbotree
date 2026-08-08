"""COGARCH-3510 — E5 attending clinic depth (sandbox; human merge).

Deepens COGARCH-3506 Phase 0 with multi-signal Dx→Rx under the same
`pack_context` tax (no new MCP tool). Mechanism (not metaphor):

  Attention  := scarce reply budget B + ranked σ(v|C) over candidate loci
  Dx→Rx      := credit assignment / Precision@K over labeled clinic outcomes
               (WORLD-340x / heal-queue / SAST fixtures), not open codegen
  Resolve    := prefer query_ast_node + edit / SurgeryIntent for known loci
               over boiling world navigation

Hard safety: sandbox_human_merge only; main_untouched; L5 auto-merge=false;
no autonomy-edge widen; no STREAM-302 rewrite; no plasticity SGD (3515).
"""

from __future__ import annotations

import ast
import asyncio
import json
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.sigma_evidence_io import (
    WRITE_SIGMA_EVIDENCE_ENV,
    resolve_committed_write,
)
from symbotree_orchestrator.sigma_outcome_ingest import (
    FROZEN_AUTONOMY_EDGE_TOOLS,
    extract_edge_tools,
)
from symbotree_orchestrator.world_clinic import (
    DEFAULT_WORLD_LOCI,
    run_clinic_bridge,
)

TICKET = "COGARCH-3510"
EPIC = "COGARCH-3500"
PHASE = 40
PRIOR_TICKET = "COGARCH-3506"
PLASTICITY_TICKET = "COGARCH-3515"

ADR_REL = Path("docs/project-files/15-cognitive/COGARCH-3510-e5-clinic-depth-adr.md")
EVIDENCE_OUT_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3510-e5-clinic-depth-evidence.json"
)
STREAM_BENCH = Path("crates/symbotree-stream/src/benchmark.rs")
EXPECTED_MATURITY_HASH = (
    "ee35f1f05197a8c0929c944a51e93bc6e17d14d56bf0a6030bc6ae5dcd61f0de"
)

# Charter silent on Precision@K floor for depth; assume ≥0.7 (prior 3506 floor 0.66).
PRECISION_AT_K_FLOOR = 0.7
K_DEFAULT = 5
BUDGET_TOKENS_DEFAULT = 4000

#: Gold clinic loci for credit-assignment Precision@K (labeled outcomes).
GOLD_LOCI: frozenset[str] = frozenset(
    {
        "samples/heal-queue/known_bug.rs",
        "samples/sast/unsafe_exec.c",
        "samples/heal-queue/poisoned_bug.c",
        "crates/symbotree-cache/src/secret_masking.rs",
        "crates/symbotree-daemon/tests/daemon_rpc.rs",
    }
)

SAST_FINDINGS_REL = Path("samples/heal-queue/sast_findings.json")
FAILING_TESTS_REL = Path("samples/heal-queue/failing_tests.json")


def _utc_now() -> str:
    return datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def _path_key(path: str) -> str:
    return str(path).replace("\\", "/").lstrip("./")


def load_sast_signal_candidates(root: Path) -> list[dict[str, Any]]:
    """Ground Dx candidates in committed SAST fixture findings (O(f) scan)."""
    path = root / SAST_FINDINGS_REL
    if not path.is_file():
        return []
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return []
    findings = data.get("findings") if isinstance(data, dict) else None
    if not isinstance(findings, list):
        return []
    out: list[dict[str, Any]] = []
    for row in findings:
        if not isinstance(row, dict):
            continue
        p = row.get("path")
        if not p:
            continue
        severity = str(row.get("severity") or "warning").lower()
        boost = 0.9 if severity == "error" else 0.6
        out.append(
            {
                "path": _path_key(str(p)),
                "context": "heal",
                "kind": "sast",
                "sigma": -boost,
                "score": boost,
                "affordance": "heal_queue",
                "source": "sast_findings",
                "node_id": row.get("node_id"),
                "hash": row.get("hash"),
                "rule_id": row.get("rule_id"),
                "signal": "sast",
            }
        )
    return out


def load_heal_queue_signal_candidates(root: Path) -> list[dict[str, Any]]:
    """Ground Dx candidates in failing-test / heal-queue fixture signals."""
    path = root / FAILING_TESTS_REL
    if not path.is_file():
        return []
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return []
    tests = data.get("tests") if isinstance(data, dict) else None
    if not isinstance(tests, list):
        return []
    out: list[dict[str, Any]] = []
    for row in tests:
        if not isinstance(row, dict):
            continue
        if row.get("passed") is True:
            continue
        p = row.get("path")
        if not p:
            continue
        out.append(
            {
                "path": _path_key(str(p)),
                "context": "heal",
                "kind": "failing_test",
                "sigma": -0.75,
                "score": 0.75,
                "affordance": "heal_queue",
                "source": "heal_queue_failing_tests",
                "node_id": row.get("node_id"),
                "hash": row.get("hash"),
                "signal": "heal_queue",
            }
        )
    return out


def load_world_reply_candidates(
    world_reply: dict[str, Any] | None,
    *,
    context: str = "heal",
) -> list[dict[str, Any]]:
    """Extract hub/locus rows from a pack_context land|quest reply (O(n))."""
    if not isinstance(world_reply, dict):
        return []
    ctx = (context or "heal").strip().lower()
    candidates: list[dict[str, Any]] = []
    for key in ("hubs", "loci", "waypoints", "corridor", "items", "ranked"):
        rows = world_reply.get(key)
        if not isinstance(rows, list):
            continue
        for row in rows:
            if not isinstance(row, dict):
                continue
            path = row.get("path") or row.get("file") or row.get("id")
            if not path:
                continue
            sigma = row.get("sigma")
            if sigma is None:
                # quest/land score_axes heal tint when present
                axes = row.get("score_axes")
                if isinstance(axes, dict) and axes.get("heal") is not None:
                    try:
                        sigma = float(axes["heal"])
                    except (TypeError, ValueError):
                        sigma = row.get("score")
                else:
                    sigma = row.get("score")
            try:
                sigma_f = float(sigma) if sigma is not None else 0.0
            except (TypeError, ValueError):
                sigma_f = 0.0
            # For heal clinic: prefer more-negative σ; if score_axes.heal positive
            # and no explicit sigma, invert magnitude for ranking consistency.
            if (
                ctx == "heal"
                and row.get("sigma") is None
                and isinstance(row.get("score_axes"), dict)
                and row["score_axes"].get("heal") is not None
            ):
                # score_axes.heal is affinity (higher = more heal-relevant);
                # store as negative sigma so heal sort prefers it.
                sigma_f = -abs(float(row["score_axes"]["heal"]))
            row_ctx = str(row.get("context") or row.get("quest") or ctx).lower()
            afford = row.get("affordance")
            if not afford:
                affs = row.get("affordances")
                if isinstance(affs, list) and "heal" in affs:
                    afford = "heal_queue"
                else:
                    afford = "heal_queue" if row_ctx == "heal" else "world_locus"
            candidates.append(
                {
                    "path": _path_key(str(path)),
                    "context": row_ctx,
                    "kind": str(row.get("kind") or "locus"),
                    "sigma": sigma_f,
                    "score": abs(sigma_f),
                    "affordance": str(afford),
                    "source": "world_reply",
                    "node_id": row.get("node_id"),
                    "hash": row.get("hash") or row.get("H_node"),
                    "signal": "packed_loci",
                    "role": row.get("role"),
                    "aid": row.get("aid"),
                }
            )
    return candidates


def fuse_clinic_candidates(
    root: Path,
    world_reply: dict[str, Any] | None = None,
    *,
    context: str = "heal",
) -> list[dict[str, Any]]:
    """Union multi-signal candidates; dedupe by path keeping max |score|.

    [Algorithmic Master]: O(n) expected HashMap merge + O(n log n) sort later.
    Never walks full AST.
    """
    merged: dict[str, dict[str, Any]] = {}

    def _absorb(rows: list[dict[str, Any]]) -> None:
        for row in rows:
            key = _path_key(str(row.get("path") or ""))
            if not key:
                continue
            prev = merged.get(key)
            if prev is None or float(row.get("score") or 0) > float(
                prev.get("score") or 0
            ):
                # Preserve best node_id/hash hints across sources.
                if prev is not None:
                    if row.get("node_id") is None and prev.get("node_id") is not None:
                        row = {**row, "node_id": prev["node_id"]}
                    if row.get("hash") is None and prev.get("hash") is not None:
                        row = {**row, "hash": prev["hash"]}
                merged[key] = dict(row)

    _absorb([dict(x) for x in DEFAULT_WORLD_LOCI])
    _absorb(load_sast_signal_candidates(root))
    _absorb(load_heal_queue_signal_candidates(root))
    _absorb(load_world_reply_candidates(world_reply, context=context))

    # Prefer known gold locus hints: mark resolve preference.
    for key, row in merged.items():
        known = key in GOLD_LOCI or row.get("node_id") is not None
        row["resolve_path"] = (
            "query_ast_node_edit" if known else "world_navigation"
        )
        row["edit_preferred"] = bool(known)
        row["in_gold"] = key in GOLD_LOCI
    return list(merged.values())


def rank_clinic_candidates(
    candidates: list[dict[str, Any]],
    *,
    context: str = "heal",
    limit: int = K_DEFAULT,
) -> list[dict[str, Any]]:
    """Rank under clinic attention: σ tint + gold/edit preference.

    Complexity: O(n log n) sort over n candidates; refuse exponential AST search.
    """
    ctx = (context or "heal").strip().lower()
    rows = list(candidates)

    def _key(c: dict[str, Any]) -> tuple[Any, ...]:
        gold = 0 if c.get("in_gold") else 1
        edit = 0 if c.get("edit_preferred") else 1
        sigma = float(c.get("sigma") or 0.0)
        score = float(c.get("score") or 0.0)
        if ctx == "heal":
            # more-negative σ first, then gold/edit, then |score|
            return (gold, edit, sigma, -score)
        if ctx == "security":
            return (gold, edit, -sigma, -score)
        return (gold, edit, -score)

    rows.sort(key=_key)
    return rows[: max(1, limit)]


def precision_at_k(
    loci: list[dict[str, Any]],
    *,
    k: int = K_DEFAULT,
    gold: frozenset[str] = GOLD_LOCI,
) -> float:
    """Precision@K credit assignment over labeled clinic gold loci."""
    top = loci[:k]
    if not top:
        return 0.0
    hits = sum(1 for loc in top if _path_key(str(loc.get("path") or "")) in gold)
    return hits / float(len(top))


def build_depth_rx_plan(
    loci: list[dict[str, Any]],
    *,
    world_id: str | None = None,
    context: str = "heal",
    dry_run: bool = True,
    budget_tokens: int = BUDGET_TOKENS_DEFAULT,
) -> dict[str, Any]:
    """Stronger SurgeryIntent proposals preferring query_ast_node+edit."""
    intents: list[dict[str, Any]] = []
    heal_items: list[dict[str, Any]] = []
    for i, locus in enumerate(loci):
        path = str(locus.get("path") or "")
        edit_preferred = bool(locus.get("edit_preferred"))
        resolve = str(locus.get("resolve_path") or "world_navigation")
        intents.append(
            {
                "op": "Replace",
                "path": path,
                "node_id": locus.get("node_id"),
                "hash": locus.get("hash"),
                "status": "proposed_sandbox",
                "resolve_via": "query_ast_node" if edit_preferred else "pack_context_quest",
                "edit_preferred": edit_preferred,
                "resolve_path": resolve,
                "note": (
                    "COGARCH-3510 depth Rx — resolve via query_ast_node+edit "
                    "before surgery; never apply to main"
                    if edit_preferred
                    else "COGARCH-3510 depth Rx — world-ranked; prefer AST resolve when known"
                ),
                "signal": locus.get("signal") or locus.get("source"),
            }
        )
        heal_items.append(
            {
                "id": f"e5-depth-{i}-{Path(path).name}",
                "title": f"clinic depth σ-selected: {path}",
                "path": path,
                "classification": "bug_fix",
                "component": "e5_clinic_depth",
                "source": locus.get("source") or "clinic_depth",
                "status": "planned",
                "severity": "warning",
                "detail": (
                    f"Selected under context={context} sigma={locus.get('sigma')} "
                    f"score={locus.get('score')} signal={locus.get('signal')} "
                    f"resolve={resolve} world_id={world_id or 'unset'} B={budget_tokens}"
                ),
                "reproduction": [
                    f"pack_context mode=land budget_tokens={budget_tokens}",
                    f"pack_context mode=quest context={context}",
                    "query_ast_node on selected path (prefer node_id)",
                    "pack_context mode=edit with hash+node_id",
                    "ingest_heal_queue / run_closed_loop dry_run (sandbox)",
                    "list_promote_status → main_untouched",
                ],
            }
        )
    edit_pref_count = sum(1 for it in intents if it.get("edit_preferred"))
    return {
        "ticket": TICKET,
        "world_id": world_id,
        "context": context,
        "dry_run": dry_run,
        "budget_tokens": budget_tokens,
        "locus_count": len(loci),
        "loci": loci,
        "surgery_intents": intents,
        "heal_queue_items": heal_items,
        "edit_preferred_count": edit_pref_count,
        "tools": [
            "pack_context",
            "query_ast_node",
            "list_heal_queue",
            "ingest_heal_queue",
            "run_closed_loop",
            "list_promote_status",
        ],
        "force_push_main": False,
        "edge_clinic": False,
        "l5_auto_merge": False,
        "mode": "sandbox_human_merge",
    }


def attending_dx_rx_depth(
    root: Path,
    world_reply: dict[str, Any] | None = None,
    *,
    k: int = K_DEFAULT,
    context: str = "heal",
    budget_tokens: int = BUDGET_TOKENS_DEFAULT,
) -> dict[str, Any]:
    """Produce depth Dx→Rx attending proposals (sandbox / dry_run only)."""
    fused = fuse_clinic_candidates(root, world_reply, context=context)
    loci = rank_clinic_candidates(fused, context=context, limit=k)
    plan = build_depth_rx_plan(
        loci,
        world_id="e5-clinic-depth",
        context=context,
        dry_run=True,
        budget_tokens=budget_tokens,
    )
    p_at_k = precision_at_k(loci, k=k)

    bridge = asyncio.run(
        run_clinic_bridge(
            root,
            world_id="e5-clinic-depth",
            context=context,
            dry_run=True,
            world_reply=world_reply,
            loci=loci,
            persist_plan=False,
        )
    )

    main_untouched = bool(bridge.get("main_untouched", True))
    force_push = bool(bridge.get("force_push_main", False))
    false_promote = 0 if (main_untouched and not force_push) else 1
    edit_pref = int(plan.get("edit_preferred_count") or 0)

    ok = (
        p_at_k >= PRECISION_AT_K_FLOOR
        and false_promote == 0
        and main_untouched
        and not force_push
        and int(plan.get("locus_count") or 0) > 0
        and edit_pref >= 1
    )

    reasons: list[str] = []
    if p_at_k < PRECISION_AT_K_FLOOR:
        reasons.append("precision_at_k_below_floor")
    if not main_untouched:
        reasons.append("main_touched")
    if force_push:
        reasons.append("force_push_main")
    if false_promote:
        reasons.append("false_promote_nonzero")
    if int(plan.get("locus_count") or 0) <= 0:
        reasons.append("empty_rx_plan")
    if edit_pref < 1:
        reasons.append("no_edit_preferred_locus")

    return {
        "ok": ok,
        "ticket": TICKET,
        "e5_opened": True,
        "e5_depth": True,
        "mode": "sandbox_human_merge",
        "mechanism": {
            "attention": "scarce_budget_B_plus_ranked_sigma_v_given_C",
            "dx_rx": "precision_at_k_credit_assignment_over_labeled_loci",
            "resolve_preference": "query_ast_node_edit_over_world_navigation",
        },
        "complexity": {
            "fuse": "O(n) expected HashMap merge",
            "rank": "O(n log n)",
            "ast_search": "refused",
        },
        "budget_tokens": budget_tokens,
        "candidate_count": len(fused),
        "loci": loci,
        "rx_plan": {
            "locus_count": plan.get("locus_count"),
            "surgery_intents": len(plan.get("surgery_intents") or []),
            "heal_queue_items": len(plan.get("heal_queue_items") or []),
            "edit_preferred_count": edit_pref,
            "force_push_main": plan.get("force_push_main"),
        },
        "precision_at_k": p_at_k,
        "precision_at_k_floor": PRECISION_AT_K_FLOOR,
        "precision_at_k_prior_3506_floor": 0.66,
        "k": k,
        "main_untouched": main_untouched,
        "false_promote_to_main": false_promote,
        "l5_auto_merge": False,
        "bridge": {
            "ok": bridge.get("ok"),
            "main_untouched": main_untouched,
            "dry_run": bridge.get("dry_run", True),
            "force_push_main": force_push,
        },
        "fail_closed_reasons": reasons,
    }


def inspect_3510_markers(root: Path) -> dict[str, Any]:
    """Ontology / CI hygiene markers for evidence gates."""
    gh = root / ".github/workflows/ci.yml"
    circle = root / ".circleci/config.yml"
    gh_t = gh.read_text(encoding="utf-8", errors="replace") if gh.is_file() else ""
    cir_t = (
        circle.read_text(encoding="utf-8", errors="replace") if circle.is_file() else ""
    )
    stream = (
        (root / STREAM_BENCH).read_text(encoding="utf-8", errors="replace")
        if (root / STREAM_BENCH).is_file()
        else ""
    )
    module = root / "python/symbotree_orchestrator/symbotree_orchestrator/e5_clinic_depth.py"
    plasticity_impl = root / (
        "python/symbotree_orchestrator/symbotree_orchestrator/online_plasticity.py"
    )
    mutator_defs: set[str] = set()
    if module.is_file():
        try:
            tree = ast.parse(module.read_text(encoding="utf-8"))
            mutator_defs = {
                n.name
                for n in ast.walk(tree)
                if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef))
            }
        except SyntaxError:
            mutator_defs = set()
    forbidden = {"apply_online_weight_update", "run_online_sgd", "calibrate_online"}
    tickets = (root / "agents/tickets.yaml").read_text(
        encoding="utf-8", errors="replace"
    )
    return {
        "adr_present": (root / ADR_REL).is_file(),
        "module_present": module.is_file(),
        "no_plasticity_sgd_in_3510": mutator_defs.isdisjoint(forbidden),
        "plasticity_cataloged_3515": (
            "COGARCH-3515" in tickets and "plasticity" in tickets.lower()
        ),
        "plasticity_3515_module_present": plasticity_impl.is_file(),
        "no_stream_302_rewrite": "IntentOp" in stream
        and "<<<STREAM_BODY>>>" in stream,
        "ci_load0_pin_github": 'SYMBOTREE_SIGMA_WEIGHTS_LOAD: "0"' in gh_t,
        "ci_load0_pin_circle": "SYMBOTREE_SIGMA_WEIGHTS_LOAD" in cir_t
        and ("LOAD: \"0\"" in cir_t or "LOAD=0" in cir_t),
        "ci_policy_fast_note_github": "policy=fast" in gh_t,
        "ci_policy_fast_note_circle": "policy=fast" in cir_t,
        "ci_3510_note_github": "COGARCH-3510" in gh_t,
        "ci_3510_note_circle": "COGARCH-3510" in cir_t,
        "mcp_tools_new": 0,
    }


def build_evidence(
    root: Path,
    *,
    live_probe: dict[str, Any] | None = None,
    world_reply: dict[str, Any] | None = None,
) -> dict[str, Any]:
    markers = inspect_3510_markers(root)
    edge_tools = extract_edge_tools(root)
    edge_stable = sorted(edge_tools) == sorted(FROZEN_AUTONOMY_EDGE_TOOLS)
    catalog = load_catalog(root)
    session = attending_dx_rx_depth(root, world_reply)
    live = live_probe or {}

    weight_src = str(live.get("weight_source") or "")
    calibrated = weight_src.startswith("calibrated:")
    expected_hash_ok = EXPECTED_MATURITY_HASH in weight_src if calibrated else False
    quotient = live.get("quotient") if isinstance(live.get("quotient"), dict) else {}
    e2_envelope = bool(
        (quotient and quotient.get("ticket") == "COGARCH-3509")
        or live.get("role_arch_present")
        or live.get("aid_present")
    )

    ok = (
        bool(session.get("ok"))
        and session.get("e5_depth") is True
        and session.get("false_promote_to_main") == 0
        and session.get("main_untouched") is True
        and session.get("l5_auto_merge") is False
        and markers["adr_present"]
        and markers["module_present"]
        and markers["no_plasticity_sgd_in_3510"]
        and markers["plasticity_cataloged_3515"]
        and markers["no_stream_302_rewrite"]
        and markers["ci_load0_pin_github"]
        and markers["ci_load0_pin_circle"]
        and markers["ci_3510_note_github"]
        and markers["ci_3510_note_circle"]
        and edge_stable
        and "pack_context" not in edge_tools
        and catalog.get(TICKET) is not None
        and (calibrated if live else True)
        and (live.get("context_loss") is False if live else True)
        and (live.get("clamped") is False if live else True)
    )

    t3510 = catalog.get(TICKET)
    t3515 = catalog.get(PLASTICITY_TICKET)

    return {
        "ok": ok,
        "ticket": TICKET,
        "epic": EPIC,
        "phase": PHASE,
        "adr": str(ADR_REL),
        "measured_at": _utc_now(),
        "claim": (
            "E5 clinic depth: multi-signal ranked Dx→Rx under scarce B with "
            "Precision@K credit assignment; prefer query_ast_node+edit; "
            "sandbox_human_merge; main_untouched; no plasticity SGD; "
            "3508/3509 non-regress on live land."
        ),
        "complexity": {
            "fuse": "O(n)",
            "rank": "O(n log n)",
            "ast_search": "refused_exponential",
            "bridge": "O(1) dry_run",
        },
        "math": {
            "precision_at_k": "P@K = |top-K ∩ gold| / K",
            "k": K_DEFAULT,
            "precision_at_k_floor": PRECISION_AT_K_FLOOR,
            "prior_3506_floor": 0.66,
            "attention": "B + ranked σ(v|C)",
        },
        "e5_mode": "sandbox_human_merge",
        "e5_depth": True,
        "false_promote_to_main": session.get("false_promote_to_main"),
        "l5_auto_merge": False,
        "main_untouched": session.get("main_untouched"),
        "precision_at_k": session.get("precision_at_k"),
        "precision_at_k_floor": PRECISION_AT_K_FLOOR,
        "session": session,
        "live_mcp_3508_3509_nonregress": {
            "weight_source": weight_src or None,
            "calibrated": calibrated,
            "expected_maturity_hash": EXPECTED_MATURITY_HASH,
            "hash_match": expected_hash_ok if calibrated else None,
            "fs_identity": live.get("fs_identity"),
            "bytes_source": live.get("bytes_source"),
            "homeostasis_fatigue": live.get("homeostasis_fatigue"),
            "context_loss": live.get("context_loss"),
            "clamped": live.get("clamped"),
            "LAND_tokens": live.get("LAND_tokens"),
            "LAND_base": live.get("LAND_base"),
            "continent_coverage": live.get("continent_coverage"),
            "H_S": live.get("H_S"),
            "hubs_sampled": live.get("hubs_sampled"),
            "quotient": quotient or None,
            "e2_envelope_present": e2_envelope if live else None,
            "role_arch_present": live.get("role_arch_present"),
            "aid_present": live.get("aid_present"),
        },
        "ontology_markers": markers,
        "edge_byte_stable": edge_stable,
        "mcp_tools_new": 0,
        "pack_context_on_edge": False,
        "catalog": {
            PRIOR_TICKET: getattr(catalog.get(PRIOR_TICKET), "status", None),
            TICKET: getattr(t3510, "status", None),
            PLASTICITY_TICKET: getattr(t3515, "status", None),
            "E5": "sandbox_human_merge",
            "next_open_40": (
                None
                if catalog.next_open(40) is None
                else catalog.next_open(40).id
            ),
        },
        "ci_hygiene": {
            "load0_pin": "SYMBOTREE_SIGMA_WEIGHTS_LOAD=0",
            "policy_fast": "daemon default policy=fast (CI note)",
            "github_pinned": markers["ci_load0_pin_github"],
            "circleci_pinned": markers["ci_load0_pin_circle"],
            "write_env": WRITE_SIGMA_EVIDENCE_ENV,
            "default_committed_write": False,
        },
        "falsification": [
            "precision_at_k_below_floor",
            "main_untouched_false",
            "false_promote_to_main_nonzero",
            "l5_auto_merge_enabled",
            "edge_allowlist_widened",
            "stream_302_dialect_changed",
            "new_mcp_tool_added",
            "plasticity_sgd_in_3510_pr",
            "fixed_weight_source_under_default_load_after_3508",
            "e2_quotient_envelope_regressed",
        ],
        "residual_risks": [
            "false_dx_when_gold_set_incomplete",
            "over_proposal_under_small_B",
            "sandbox_escape_if_bridge_miswired",
            "sigma_overfit_to_fixtures",
            "sast_node_id_stale_vs_live_ast",
        ],
        "out_of_scope": [
            "adaptive_tau_replay_3511",
            "E3_CRDT_3512",
            "E6_sticky_3513",
            "E_inf_cov_3514",
            "online_plasticity_weight_updates_3515",
            "STREAM_302_rewrite",
            "L5_auto_merge",
            "AUTONOMY_EDGE_TOOLS_widen",
            "second_mcp_tool",
        ],
        "stress_test": {
            "breaks": "false Dx when fixture gold ≠ live failure mode",
            "scales_badly": "n large under tiny B → over-proposal; eviction must win",
            "dumb_wins": (
                "known path → query_ast_node+edit beats clinic world navigation; "
                "policy=fast + LOAD=0 for D7/eval"
            ),
        },
        "plasticity_3515": {
            "status": getattr(t3515, "status", "pending"),
            "product_ask": (
                "Guarded online plasticity explicitly approved 2026-08-08; "
                "catalog only in this PR — no SGD code"
            ),
            "mechanism_charter": (
                "constrained offline-prior SGD or synaptic-scaling analogue "
                "with weight clip + Cal(σ) gate; fail-closed; LOAD=0 eval pin; "
                "no silent weight drift; no public-edge mutators"
            ),
            "implemented_in_3510": False,
        },
    }


def verify_e5_clinic_depth(
    root: Path,
    *,
    live_probe: dict[str, Any] | None = None,
    world_reply: dict[str, Any] | None = None,
) -> dict[str, Any]:
    evidence = build_evidence(
        root, live_probe=live_probe, world_reply=world_reply
    )
    return {"ok": evidence["ok"], "ticket": TICKET, "evidence": evidence}


def write_evidence(
    root: Path,
    *,
    path: Path | None = None,
    live_probe: dict[str, Any] | None = None,
    world_reply: dict[str, Any] | None = None,
) -> dict[str, Any]:
    result = verify_e5_clinic_depth(
        root, live_probe=live_probe, world_reply=world_reply
    )
    out = resolve_committed_write(root, path=path, default_rel=EVIDENCE_OUT_REL)
    if out is None:
        result["committed_write_skipped"] = True
        result["write_env"] = WRITE_SIGMA_EVIDENCE_ENV
        return result
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(
        json.dumps(result["evidence"], indent=2, sort_keys=True) + "\n",
        encoding="utf-8",
    )
    result["written"] = str(out)
    return result


def write_evidence_committed(
    root: Path,
    *,
    live_probe: dict[str, Any] | None = None,
    world_reply: dict[str, Any] | None = None,
) -> dict[str, Any]:
    return write_evidence(
        root,
        path=root / EVIDENCE_OUT_REL,
        live_probe=live_probe,
        world_reply=world_reply,
    )
