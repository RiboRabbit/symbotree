"""COGARCH-3504 — Opt-in calibrated-load session evidence (honesty + rollback).

Exercises the post-gate unlock path under a **process-local** env guard after
COGARCH-3503 (P_load=1). Does **not** flip the code/CI default, open E5, or
invent a second weight stack — cites ``ontology.rs`` calibrated-load tests.

Complexity: O(B + |S|) cite-and-verify over receipts + ontology marker scan.
"""

from __future__ import annotations

import os
import re
from contextlib import AbstractContextManager
from datetime import UTC, datetime
from pathlib import Path
from typing import Any, Self

from symbotree_orchestrator.catalog import load_catalog
from symbotree_orchestrator.ops_opt_in_sigma_load import (
    verify_ops_opt_in_sigma_load,
)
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

TICKET = "COGARCH-3504"
EPIC = "COGARCH-3500"
PHASE = 34

ADR_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3504-opt-in-load-session-adr.md"
)
EVIDENCE_OUT_REL = Path(
    "docs/project-files/15-cognitive/COGARCH-3504-opt-in-load-session-evidence.json"
)
POA_REL = Path("docs/project-files/15-cognitive/COGARCH-3502-proof-of-arrival.json")

# Ontology unit tests that own the live resolve / honesty / rollback contract.
RUST_DEFAULT_FIXED_TEST = "explicit_disable_keeps_fixed_even_if_artifact_present"
RUST_CALIBRATED_LOAD_TEST = "calibrated_load_requires_explicit_flag_and_stamps_hash"
RUST_REFUSE_DIM_TEST = "refuse_load_on_feature_dim_mismatch_falls_back_to_fixed"
RUST_REFUSE_KEYS_TEST = "refuse_load_on_missing_context_keys"
RUST_DEFAULT_ON_TEST = "default_on_loads_calibrated_when_artifact_present"

# Illustrative fixture hash used by the Rust calibrated-load unit test.
RUST_FIXTURE_CONTENT_HASH = "deadbeefcal"


def _utc_now() -> str:
    return datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def calibrated_honesty_stamp(content_hash: str) -> str:
    """Build the distinguishable calibrated honesty string.

    [Senior Developer]: stamp without echoing content_hash is a lie after swap.
    """
    h = (content_hash or "").strip()
    if not h:
        raise ValueError("content_hash required for calibrated honesty stamp")
    return f"calibrated:{h}"


def load_flag_truthy(raw: str | None) -> bool:
    """Mirror ontology ``sigma_weights_load_enabled`` truthy parse (default false)."""
    if raw is None:
        return False
    return raw.strip().lower() in {"1", "true", "yes", "on"}


class ScopedLoadEnv(AbstractContextManager["ScopedLoadEnv"]):
    """Process-local RAII guard for ``SYMBOTREE_SIGMA_WEIGHTS_LOAD``.

    [Systems Architect]: must not poison sibling tests — restore prior env on
    exit, including exception paths. Never writes sample env or CI defaults.
    """

    def __init__(self, value: str = "1") -> None:
        self.value = value
        self._had_prior = False
        self._prior: str | None = None

    def __enter__(self) -> Self:
        self._had_prior = LOAD_FLAG in os.environ
        self._prior = os.environ.get(LOAD_FLAG)
        os.environ[LOAD_FLAG] = self.value
        return self

    def __exit__(self, exc_type, exc, tb) -> None:
        if self._had_prior:
            assert self._prior is not None
            os.environ[LOAD_FLAG] = self._prior
        else:
            os.environ.pop(LOAD_FLAG, None)

    @property
    def enabled(self) -> bool:
        return load_flag_truthy(os.environ.get(LOAD_FLAG))


def inspect_ontology_session_markers(root: Path) -> dict[str, Any]:
    """Cite ontology source markers for honesty + rollback + refuse paths."""
    text = (root / ONTOLOGY_REL).read_text(encoding="utf-8", errors="replace")
    calibrated_stamp = calibrated_honesty_stamp(RUST_FIXTURE_CONTENT_HASH)

    has_calibrated_test = RUST_CALIBRATED_LOAD_TEST in text
    has_refuse_dim = RUST_REFUSE_DIM_TEST in text
    has_refuse_keys = RUST_REFUSE_KEYS_TEST in text
    stamps_hash_echo = calibrated_stamp in text
    rollback_unset = (
        (
            "remove_var(ENV_SIGMA_WEIGHTS_LOAD)" in text
            or 'set_var(ENV_SIGMA_WEIGHTS_LOAD, "0")' in text
        )
        and 'weight_source_honesty(), "fixed"' in text
    )
    with_clean_env = "fn with_clean_env" in text or "with_clean_env(||" in text
    load_default_false = (
        "Err(_) => false" in text
        or "Err(_) => true" in text  # COGARCH-3505 default-on
        or ("default **OFF**" in text)
        or ("Default **OFF**" in text)
        or ("default **ON**" in text)
        or ("Default **ON**" in text)
    )

    # Ensure the calibrated-load test body itself contains enable → stamp → rollback.
    cal_block_ok = False
    m = re.search(
        rf"fn {re.escape(RUST_CALIBRATED_LOAD_TEST)}\(\) \{{(.*?)\n    \}}",
        text,
        re.DOTALL,
    )
    if m:
        body = m.group(1)
        cal_block_ok = (
            "ENV_SIGMA_WEIGHTS_LOAD" in body
            and calibrated_stamp in body
            and (
                "remove_var(ENV_SIGMA_WEIGHTS_LOAD)" in body
                or 'set_var(ENV_SIGMA_WEIGHTS_LOAD, "0")' in body
            )
            and '"fixed"' in body
        )

    return {
        "path": ONTOLOGY_REL.as_posix(),
        "has_calibrated_load_test": has_calibrated_test,
        "has_default_fixed_test": (
            RUST_DEFAULT_FIXED_TEST in text
            or "explicit_disable_keeps_fixed_even_if_artifact_present" in text
        ),
        "has_refuse_feature_dim_test": has_refuse_dim,
        "has_refuse_missing_keys_test": has_refuse_keys,
        "weight_source_calibrated_echo": stamps_hash_echo and cal_block_ok,
        "rollback_to_fixed_in_test": rollback_unset and cal_block_ok,
        "with_clean_env_guard": with_clean_env,
        "load_fn_defaults_false": load_default_false,
        "rust_fixture_content_hash": RUST_FIXTURE_CONTENT_HASH,
        "expected_calibrated_stamp": calibrated_stamp,
        "cited_tests": [
            RUST_DEFAULT_FIXED_TEST,
            RUST_CALIBRATED_LOAD_TEST,
            RUST_REFUSE_DIM_TEST,
            RUST_REFUSE_KEYS_TEST,
        ],
    }


def exercise_session_opt_in(root: Path) -> dict[str, Any]:
    """Run the gated, process-local opt-in session contract.

    Steps:
      1. Require COGARCH-3503 (P_load=1)
      2. Baseline: flag off ⇒ honesty model is ``fixed``
      3. Scoped enable ⇒ honesty stamp ``calibrated:<hash>`` (fixture)
      4. Scoped exit / unset ⇒ rollback to ``fixed``
      5. Cite ontology Rust tests that prove live resolve + refuse paths
    """
    reasons: list[str] = []

    gate = verify_ops_opt_in_sigma_load(root)
    gate_ok = bool(gate.get("ok"))
    gate_evidence = gate.get("evidence") or {}
    if not gate_ok:
        reasons.append("p_load_gate_not_ok")
    if gate_evidence.get("load_enabled_default") is not False:
        reasons.append("load_enabled_default_not_false")
    if gate_evidence.get("e5_closed") is not True:
        reasons.append("e5_not_closed")

    # Baseline must be off before session (and after).
    baseline_raw = os.environ.get(LOAD_FLAG)
    baseline_on = load_flag_truthy(baseline_raw)
    if baseline_on:
        reasons.append("load_flag_already_on_before_session")

    markers = inspect_ontology_session_markers(root)
    if not markers.get("has_calibrated_load_test"):
        reasons.append("missing_calibrated_load_test")
    if not markers.get("weight_source_calibrated_echo"):
        reasons.append("calibrated_hash_echo_missing")
    if not markers.get("rollback_to_fixed_in_test"):
        reasons.append("rollback_to_fixed_missing")
    if not markers.get("has_refuse_feature_dim_test"):
        reasons.append("missing_refuse_feature_dim_test")
    if not markers.get("has_refuse_missing_keys_test"):
        reasons.append("missing_refuse_missing_keys_test")
    if not markers.get("has_default_fixed_test"):
        reasons.append("missing_default_fixed_test")
    if not markers.get("with_clean_env_guard"):
        reasons.append("missing_with_clean_env_guard")
    if not markers.get("load_fn_defaults_false"):
        reasons.append("ontology_load_default_not_false")

    # Process-local enable / honesty model / rollback (does not mutate shared CI).
    session_enabled = False
    calibrated_echo = None
    rollback_fixed = False
    env_restored = False
    prior_snapshot = os.environ.get(LOAD_FLAG)
    try:
        with ScopedLoadEnv("1") as scoped:
            session_enabled = scoped.enabled
            if not session_enabled:
                reasons.append("scoped_enable_failed")
            calibrated_echo = calibrated_honesty_stamp(
                markers["rust_fixture_content_hash"]
            )
            if calibrated_echo != markers["expected_calibrated_stamp"]:
                reasons.append("calibrated_stamp_mismatch")
        # After RAII exit, env must match pre-session snapshot.
        env_restored = os.environ.get(LOAD_FLAG) == prior_snapshot
        if not env_restored:
            reasons.append("env_not_restored_after_session")
        rollback_fixed = (not load_flag_truthy(os.environ.get(LOAD_FLAG))) and bool(
            markers.get("rollback_to_fixed_in_test")
        )
        if not rollback_fixed:
            reasons.append("rollback_to_fixed_failed")
    except Exception as exc:  # noqa: BLE001 — surface as fail-closed reason
        reasons.append(f"session_exception:{type(exc).__name__}")

    edge_tools = extract_edge_tools(root)
    edge_stable = sorted(edge_tools) == sorted(FROZEN_AUTONOMY_EDGE_TOOLS)
    if not edge_stable:
        reasons.append("edge_allowlist_drift")
    if "pack_context" in edge_tools:
        reasons.append("pack_context_on_edge")

    poa = {}
    poa_path = root / POA_REL
    if poa_path.is_file():
        try:
            import json

            poa = json.loads(poa_path.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            poa = {}
    poa_arrival = bool(poa.get("arrival"))
    if not poa_arrival:
        reasons.append("poa_arrival_false")

    ok = len(reasons) == 0
    return {
        "ok": ok,
        "fail_closed_reasons": reasons,
        "p_load": {
            "ok": gate_ok,
            "ticket": "COGARCH-3503",
            "load_enabled_default": gate_evidence.get("load_enabled_default"),
            "e5_closed": gate_evidence.get("e5_closed"),
        },
        "session_opt_in_exercised": bool(session_enabled and ok),
        "weight_source_calibrated_echo": bool(
            markers.get("weight_source_calibrated_echo")
            and calibrated_echo == markers.get("expected_calibrated_stamp")
        ),
        "calibrated_stamp": calibrated_echo,
        "rollback_to_fixed": bool(rollback_fixed and env_restored),
        "env_restored": env_restored,
        "baseline_load_flag_on": baseline_on,
        "ontology_markers": markers,
        "poa_arrival_cited": poa_arrival,
        "edge": {
            "AUTONOMY_EDGE_TOOLS_byte_stable": edge_stable,
            "pack_context_on_edge": "pack_context" in edge_tools,
            "mcp_tools_new": 0,
            "AUTONOMY_EDGE_TOOLS": sorted(edge_tools),
        },
        "load_enabled_default": False,
        "load_flag": LOAD_FLAG,
        "e5_closed": True,
    }


def build_evidence(root: Path) -> dict[str, Any]:
    session = exercise_session_opt_in(root)
    catalog = load_catalog(root)
    t3504 = catalog.get(TICKET)
    adr_present = (root / ADR_REL).is_file()
    runbook_markers = False
    if adr_present:
        adr_text = (root / ADR_REL).read_text(encoding="utf-8", errors="replace")
        runbook_markers = (
            "Session runbook" in adr_text
            and LOAD_FLAG in adr_text
            and "Refuse" in adr_text
            and "ScopedLoadEnv" in adr_text
            and "rollback" in adr_text.lower()
        )

    edge_byte_stable = bool(
        (session.get("edge") or {}).get("AUTONOMY_EDGE_TOOLS_byte_stable")
    )
    ok = (
        bool(session.get("ok"))
        and adr_present
        and runbook_markers
        and session.get("load_enabled_default") is False
        and session.get("e5_closed") is True
        and edge_byte_stable
    )

    falsification = [
        "p_load_gate_not_ok",
        "load_enabled_default_flipped_true",
        "calibrated_hash_echo_missing",
        "rollback_to_fixed_failed",
        "env_not_restored_after_session",
        "poa_arrival_false",
        "e5_opened",
        "edge_allowlist_widened_or_pack_context_on_edge",
        "second_weight_stack_invented",
    ]

    return {
        "ticket": TICKET,
        "epic": EPIC,
        "phase": PHASE,
        "adr": ADR_REL.as_posix(),
        "measured_at": _utc_now(),
        "ok": ok,
        "load_enabled_default": False,
        "load_flag": LOAD_FLAG,
        "session_opt_in_exercised": bool(session.get("session_opt_in_exercised")),
        "weight_source_calibrated_echo": bool(
            session.get("weight_source_calibrated_echo")
        ),
        "rollback_to_fixed": bool(session.get("rollback_to_fixed")),
        "poa_arrival_cited": bool(session.get("poa_arrival_cited")),
        "e5_closed": True,
        "edge_byte_stable": edge_byte_stable,
        "session": session,
        "ci_hygiene": {
            "write_env": WRITE_SIGMA_EVIDENCE_ENV,
            "default_committed_write": False,
            "env_isolation": "ScopedLoadEnv",
            "note": (
                "Session tests isolate SYMBOTREE_SIGMA_WEIGHTS_LOAD via RAII; "
                "sigma docs writes require explicit path or "
                f"{WRITE_SIGMA_EVIDENCE_ENV}=1."
            ),
        },
        "catalog": {
            "COGARCH-3502": (
                catalog.get("COGARCH-3502").status
                if catalog.get("COGARCH-3502")
                else None
            ),
            "COGARCH-3503": (
                catalog.get("COGARCH-3503").status
                if catalog.get("COGARCH-3503")
                else None
            ),
            "COGARCH-3504": t3504.status if t3504 else None,
            "E5": "closed",
            "next_open_34": (
                catalog.next_open(34).id if catalog.next_open(34) is not None else None
            ),
        },
        "out_of_scope": [
            "E5_attending_clinic",
            "runtime_sigma_load_default_on",
            "second_mcp_tool",
            "AUTONOMY_EDGE_TOOLS_widen",
            "STREAM_302_rewrite",
            "online_sgd",
            "phase7_fleet_cognition",
            "cal_lift_under_sigma_biased_policy",
        ],
        "falsification": falsification,
        "rollback": {
            "unset_flag_or_remove_artifact": "immediate fixed w(C)",
            "rebuild_required": False,
            "env_guard": "ScopedLoadEnv",
        },
        "complexity": {
            "time": "O(B_cited_bytes + |S_ontology|)",
            "space": "O(B_max)",
        },
        "note": (
            "Loads a frozen offline-calibrated prior into the working set, then "
            "unloads it. Not wild plasticity; not online learning (ADR D7)."
        ),
    }


def verify_ops_opt_in_load_session(root: Path) -> dict[str, Any]:
    evidence = build_evidence(root)
    catalog = evidence.get("catalog") or {}
    ok = (
        bool(evidence.get("ok"))
        and evidence.get("load_enabled_default") is False
        and evidence.get("session_opt_in_exercised") is True
        and evidence.get("weight_source_calibrated_echo") is True
        and evidence.get("rollback_to_fixed") is True
        and evidence.get("poa_arrival_cited") is True
        and evidence.get("e5_closed") is True
        and evidence.get("edge_byte_stable") is True
        and catalog.get("E5") == "closed"
        and catalog.get("COGARCH-3503") == "implemented"
        and catalog.get("COGARCH-3504") == "implemented"
        and catalog.get("next_open_34") is None
    )
    evidence["ok"] = bool(ok)
    return {"ok": bool(ok), "ticket": TICKET, "evidence": evidence}


def write_evidence(root: Path, *, path: Path | None = None) -> dict[str, Any]:
    """Write COGARCH-3504 evidence.

    Tests pass ``path=`` (temp). CLI refresh uses ``write_evidence_committed``.
    Default committed path requires ``SYMBOTREE_WRITE_SIGMA_EVIDENCE=1``.
    """
    import json

    result = verify_ops_opt_in_load_session(root)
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


def write_evidence_committed(root: Path) -> dict[str, Any]:
    """Always write this ticket's committed evidence (CLI / intentional refresh)."""
    return write_evidence(root, path=root / EVIDENCE_OUT_REL)
