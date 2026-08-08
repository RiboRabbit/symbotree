"""COGARCH-3508 — deploy honesty / calibrated-load live evidence."""

from __future__ import annotations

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
    ONTOLOGY_REL,
    extract_edge_tools,
)
from symbotree_orchestrator.sigma_weight_load import LOAD_FLAG

TICKET = "COGARCH-3508"
EPIC = "COGARCH-3500"
PHASE = 38
ADR_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3508-deploy-calibrated-live-adr.md"
)
EVIDENCE_OUT_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3508-deploy-calibrated-live-evidence.json"
)
MATURITY_REL = Path(".symbotree/sigma-weights-maturity-v1.json")
FIXTURE_REL = Path(
    "docs/project-files/14-world/fixtures/sigma-weights-maturity-v1.json"
)
EXPECTED_HASH = (
    "ee35f1f05197a8c0929c944a51e93bc6e17d14d56bf0a6030bc6ae5dcd61f0de"
)
REFRESH_SCRIPT = Path("scripts/refresh_private_plane_host.sh")


def _utc_now() -> str:
    return datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def _hash_of(path: Path) -> str | None:
    if not path.is_file():
        return None
    try:
        return json.loads(path.read_text(encoding="utf-8")).get("content_hash")
    except (OSError, json.JSONDecodeError):
        return None


def inspect_deploy_honesty_markers(root: Path) -> dict[str, Any]:
    text = (root / ONTOLOGY_REL).read_text(encoding="utf-8", errors="replace")
    refresh = (root / REFRESH_SCRIPT).read_text(encoding="utf-8", errors="replace")
    maturity = root / MATURITY_REL
    fixture = root / FIXTURE_REL
    mat_hash = _hash_of(maturity)
    fix_hash = _hash_of(fixture)

    return {
        "has_load_flag": LOAD_FLAG in text,
        "documents_default_on": "default **ON**" in text or "Default **ON**" in text,
        "discover_repo_root": "fn discover_repo_root" in text
        or "discover_repo_root(" in text,
        "fixture_rel_in_resolver": "SIGMA_WEIGHTS_MATURITY_FIXTURE_REL" in text
        or FIXTURE_REL.as_posix() in text,
        "embedded_maturity_prior": "EMBEDDED_MATURITY_WEIGHTS" in text
        or "include_str!" in text,
        "maturity_content_hash_pin": EXPECTED_HASH in text,
        "deploy_honesty_test": "deploy_honesty_embedded_maturity_when_fs_miss" in text,
        "load0_fixed_test": "deploy_honesty_embedded_maturity_when_fs_miss" in text
        and "LOAD=0" in text,
        "fixture_path_test": "deploy_honesty_loads_committed_fixture_rel_path" in text,
        "maturity_runtime_present": maturity.is_file(),
        "maturity_fixture_present": fixture.is_file(),
        "maturity_runtime_hash": mat_hash,
        "maturity_fixture_hash": fix_hash,
        "hashes_match_expected": mat_hash == EXPECTED_HASH
        and fix_hash == EXPECTED_HASH,
        "refresh_syncs_maturity": "sync_sigma_maturity_artifact" in refresh
        or "sigma-weights-maturity" in refresh,
        "gitignore_allows_maturity": _gitignore_allows_maturity(root),
        "ci_load0_pin_circle": _ci_pins_load0(
            root / ".circleci/config.yml"
        ),
        "ci_load0_pin_github": _ci_pins_load0(
            root / ".github/workflows/ci.yml"
        ),
    }


def _gitignore_allows_maturity(root: Path) -> bool:
    gi = root / ".gitignore"
    if not gi.is_file():
        return False
    text = gi.read_text(encoding="utf-8", errors="replace")
    return "!.symbotree/sigma-weights-maturity-v1.json" in text


def _ci_pins_load0(path: Path) -> bool:
    if not path.is_file():
        return False
    text = path.read_text(encoding="utf-8", errors="replace")
    return "SYMBOTREE_SIGMA_WEIGHTS_LOAD" in text and (
        'SYMBOTREE_SIGMA_WEIGHTS_LOAD: "0"' in text
        or "SYMBOTREE_SIGMA_WEIGHTS_LOAD=0" in text
    )


def build_evidence(
    root: Path,
    *,
    live_probe: dict[str, Any] | None = None,
) -> dict[str, Any]:
    markers = inspect_deploy_honesty_markers(root)
    edge_tools = extract_edge_tools(root)
    edge_stable = sorted(edge_tools) == sorted(FROZEN_AUTONOMY_EDGE_TOOLS)
    catalog = load_catalog(root)
    t3508 = catalog.get(TICKET)
    adr_ok = (root / ADR_REL).is_file()

    reasons: list[str] = []
    for key, label in [
        ("discover_repo_root", "missing_discover_repo_root"),
        ("fixture_rel_in_resolver", "fixture_rel_missing"),
        ("embedded_maturity_prior", "embedded_prior_missing"),
        ("maturity_content_hash_pin", "hash_pin_missing"),
        ("deploy_honesty_test", "missing_deploy_honesty_test"),
        ("maturity_runtime_present", "maturity_runtime_missing"),
        ("maturity_fixture_present", "maturity_fixture_missing"),
        ("hashes_match_expected", "hash_mismatch"),
        ("refresh_syncs_maturity", "refresh_sync_missing"),
        ("gitignore_allows_maturity", "gitignore_blocks_maturity"),
        ("ci_load0_pin_circle", "circle_ci_missing_load0"),
        ("ci_load0_pin_github", "github_ci_missing_load0"),
    ]:
        if not markers.get(key):
            reasons.append(label)
    if not adr_ok:
        reasons.append("adr_missing")
    if not edge_stable:
        reasons.append("edge_drift")
    if "pack_context" in edge_tools:
        reasons.append("pack_context_on_edge")

    live = live_probe or {}
    # Pre-refresh live plane is expected fixed; post-refresh gate is operator.
    live_baseline_fixed = live.get("weight_source_default") == "fixed"
    live_post_redeploy = live.get("weight_source_after_redeploy")
    live_load0 = live.get("weight_source_load0")

    ok = len(reasons) == 0
    return {
        "ticket": TICKET,
        "epic": EPIC,
        "phase": PHASE,
        "adr": ADR_REL.as_posix(),
        "measured_at": _utc_now(),
        "ok": ok,
        "claim": (
            "If load enabled and a valid maturity/v1 artifact (FS or embedded) "
            "is found, honesty emits weight_source != fixed; LOAD=0 forces fixed."
        ),
        "root_cause": {
            "summary": (
                "Maturity prior was gitignored runtime-only; plane_checkout "
                "search root lacked the file; agent .symbotree is not the "
                "daemon OS weight path."
            ),
            "live_bytes_source": live.get("bytes_source", "plane_checkout"),
            "live_fs_identity": live.get("fs_identity", "session"),
            "live_baseline_weight_source": live.get(
                "weight_source_default", "fixed"
            ),
        },
        "load_flag": LOAD_FLAG,
        "eval_d7_fixed_policy_pin": "SYMBOTREE_SIGMA_WEIGHTS_LOAD=0",
        "expected_maturity_content_hash": EXPECTED_HASH,
        "ontology_markers": markers,
        "live_mcp": {
            "baseline_weight_source": live.get("weight_source_default"),
            "baseline_fixed": live_baseline_fixed,
            "homeostasis_fatigue": live.get("homeostasis_fatigue"),
            "H_S": live.get("H_S"),
            "weight_source_after_redeploy": live_post_redeploy,
            "weight_source_load0": live_load0,
            "note": (
                "Live non-fixed under default LOAD requires plane refresh/"
                "rebuild so FS fixture or embedded prior is active. "
                "This evidence records baseline + code/CI gate; operator "
                "runbook completes post-redeploy measurement."
            ),
        },
        "operator_runbook_oneliner": (
            "bash scripts/refresh_private_plane_host.sh "
            "--ref origin/main --restart-daemon"
        ),
        "fail_closed_reasons": reasons,
        "edge_byte_stable": edge_stable,
        "pack_context_on_edge": "pack_context" in edge_tools,
        "mcp_tools_new": 0,
        "catalog": {
            "COGARCH-3505": (
                catalog.get("COGARCH-3505").status
                if catalog.get("COGARCH-3505")
                else None
            ),
            "COGARCH-3507": (
                catalog.get("COGARCH-3507").status
                if catalog.get("COGARCH-3507")
                else None
            ),
            "COGARCH-3508": t3508.status if t3508 else None,
            "next_open_38": (
                catalog.next_open(38).id if catalog.next_open(38) is not None else None
            ),
        },
        "ci_hygiene": {
            "write_env": WRITE_SIGMA_EVIDENCE_ENV,
            "load0_pin": "SYMBOTREE_SIGMA_WEIGHTS_LOAD=0",
            "circleci_pinned": markers.get("ci_load0_pin_circle"),
            "github_pinned": markers.get("ci_load0_pin_github"),
        },
        "residual_risks": [
            "stale_live_process_until_refresh_rebuild",
            "plane_sync_lag_without_fixture_or_embed",
            "ci_job_missing_load0_pin",
            "agent_symbotree_not_daemon_os_root",
        ],
        "out_of_scope": [
            "E2_quotient_atlas",
            "E3_CRDT",
            "E5_clinic_depth",
            "E6_sticky_atlas",
            "E_inf_cov_soak",
            "online_sgd",
            "STREAM_302_rewrite",
            "L5_auto_merge",
        ],
        "falsification": [
            "fixed_after_redeploy_with_valid_prior",
            "calibrated_under_explicit_load0",
            "edge_allowlist_widened",
            "new_mcp_tool_added",
        ],
        "complexity": {
            "time": "O(R*P) path probes + O(d*|C|) parse",
            "space": "O(d*|C|) weight table",
        },
        "note": (
            "Deploy honesty for calibrated σ. Frozen offline prior only. "
            "Blocks epoch work until live hubs show non-fixed under default LOAD."
        ),
    }


def verify_deploy_calibrated_live(
    root: Path,
    *,
    live_probe: dict[str, Any] | None = None,
) -> dict[str, Any]:
    evidence = build_evidence(root, live_probe=live_probe)
    catalog = evidence.get("catalog") or {}
    ok = (
        bool(evidence.get("ok"))
        and evidence.get("edge_byte_stable") is True
        and catalog.get("COGARCH-3508") == "implemented"
        and catalog.get("next_open_38") is None
    )
    evidence["ok"] = bool(ok)
    return {"ok": bool(ok), "ticket": TICKET, "evidence": evidence}


def write_evidence(
    root: Path,
    *,
    path: Path | None = None,
    live_probe: dict[str, Any] | None = None,
) -> dict[str, Any]:
    result = verify_deploy_calibrated_live(root, live_probe=live_probe)
    evidence = result["evidence"]
    out = resolve_committed_write(root, path=path, default_rel=EVIDENCE_OUT_REL)
    if out is None:
        evidence["evidence_path"] = None
        evidence["committed_write_skipped"] = True
        result["evidence"] = evidence
        result["committed_write_skipped"] = True
        return result
    out.parent.mkdir(parents=True, exist_ok=True)
    persist = {
        k: v
        for k, v in evidence.items()
        if k not in {"evidence_path", "committed_write_skipped"}
    }
    out.write_text(
        json.dumps(persist, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    evidence["evidence_path"] = (
        out.relative_to(root).as_posix() if out.is_relative_to(root) else str(out)
    )
    evidence["committed_write_skipped"] = False
    result["evidence"] = evidence
    return result


def write_evidence_committed(
    root: Path,
    *,
    live_probe: dict[str, Any] | None = None,
) -> dict[str, Any]:
    return write_evidence(
        root, path=root / EVIDENCE_OUT_REL, live_probe=live_probe
    )
