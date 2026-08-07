"""LangGraph state machine for Symbotree ticket planning & execution."""

from __future__ import annotations

import asyncio
import operator
from pathlib import Path
from typing import Annotated, Any, Literal, TypedDict

from langgraph.graph import END, START, StateGraph

from symbotree_orchestrator.agentic_eval import verify_agentic_eval
from symbotree_orchestrator.anchor_stream import (
    ANCHOR_FIXTURE_FILES,
    anchor_files_concurrently,
)
from symbotree_orchestrator.architect_inventory import verify_architect_inventory
from symbotree_orchestrator.asg_map import (
    ASG_FIXTURE_FILES,
    ASG_NEGATIVE_FIXTURE_FILES,
    map_asg_concurrently,
)
from symbotree_orchestrator.ast_rollback import ast_rollback_concurrently
from symbotree_orchestrator.ast_surgery import SURGERY_FIXTURE_FILES, ast_surgery_concurrently
from symbotree_orchestrator.benchmark_stream import (
    BENCHMARK_FIXTURE_FILES,
    benchmark_files_concurrently,
)
from symbotree_orchestrator.bmc_budget import bmc_budget_concurrently
from symbotree_orchestrator.bpftime_env import verify_bpftime_env
from symbotree_orchestrator.bpftime_probe import verify_bpftime_probe
from symbotree_orchestrator.catalog import Ticket, load_catalog, repo_root_from
from symbotree_orchestrator.catalog_closure import verify_catalog_closure
from symbotree_orchestrator.cli_framework import verify_cli_framework
from symbotree_orchestrator.closed_loop import verify_closed_loop
from symbotree_orchestrator.cloud_run_service import verify_cloud_run_service
from symbotree_orchestrator.constrained_decode import (
    CONSTRAINED_FIXTURE_FILES,
    constrained_decode_concurrently,
)
from symbotree_orchestrator.cursor_https_pack import verify_cursor_https_pack
from symbotree_orchestrator.dag_lock import dag_lock_concurrently
from symbotree_orchestrator.differential_scan import (
    CACHE_SCAN_FIXTURE_FILES,
    scan_files_concurrently,
)
from symbotree_orchestrator.executor import execute_ticket
from symbotree_orchestrator.fidelity_surgery import (
    FIDELITY_FIXTURE_FILES,
    fidelity_surgery_concurrently,
)
from symbotree_orchestrator.fs_identity_validate import (
    FS_IDENTITY_TICKETS,
    verify_fs_identity,
)
from symbotree_orchestrator.full_heal_iteration import verify_full_heal_iteration
from symbotree_orchestrator.gate_evidence_promote import verify_gate_evidence_promote
from symbotree_orchestrator.heal_queue import verify_heal_queue
from symbotree_orchestrator.host_parse import verify_host_parse
from symbotree_orchestrator.hosted_mcp import verify_hosted_mcp
from symbotree_orchestrator.intent_route import (
    INTENT_FIXTURE_FILES,
    intent_files_concurrently,
)
from symbotree_orchestrator.leak_audit import SECRET_FIXTURE_FILES, audit_files_concurrently
from symbotree_orchestrator.live_dress_rehearsal import verify_live_dress_rehearsal
from symbotree_orchestrator.livebpf_validate import LIVEBPF_TICKETS, verify_livebpf
from symbotree_orchestrator.local_ci_validate import LOCAL_CI_TICKETS, verify_local_ci
from symbotree_orchestrator.mcp_gap_bridge import verify_mcp_gap_bridge
from symbotree_orchestrator.mcpops_validate import MCPOPS_TICKETS, verify_mcpops
from symbotree_orchestrator.multi_registry import verify_multi_registry
from symbotree_orchestrator.mvcc_stress import MVCC_TEST_FILTERS, stress_mvcc_concurrently
from symbotree_orchestrator.object_staleness import verify_object_staleness
from symbotree_orchestrator.otel_profiling import verify_otel_profiling
from symbotree_orchestrator.pack_context_validate import verify_pack_context
from symbotree_orchestrator.parser_pool import (
    PARSER_FIXTURE_FILES,
    dispatch_parse_batch,
    dispatch_polyglot_corpus,
)
from symbotree_orchestrator.planner import plan_ticket
from symbotree_orchestrator.platopt_validate import PLATOPT_TICKETS, verify_platopt
from symbotree_orchestrator.private_mcp_plane import verify_private_mcp_plane
from symbotree_orchestrator.quant_latency_profile import verify_quant_latency_profile
from symbotree_orchestrator.quant_module import verify_quant_module
from symbotree_orchestrator.quant_risk_gate import verify_quant_risk_gate
from symbotree_orchestrator.quant_translate import verify_quant_translate
from symbotree_orchestrator.rank_stream import RANK_FIXTURE_FILES, rank_files_concurrently
from symbotree_orchestrator.rc3_cut import verify_rc3_cut
from symbotree_orchestrator.release_artifacts import verify_release_artifacts
from symbotree_orchestrator.remote_mcp import verify_remote_mcp
from symbotree_orchestrator.ring_buffer_telemetry import verify_ring_buffer_telemetry
from symbotree_orchestrator.rpc_daemon import verify_rpc_daemon
from symbotree_orchestrator.sast_scan import verify_sast_scan
from symbotree_orchestrator.secrets_edge import verify_secrets_edge
from symbotree_orchestrator.self_heal import verify_self_heal
from symbotree_orchestrator.self_host import verify_self_host
from symbotree_orchestrator.self_optimize import verify_self_optimize
from symbotree_orchestrator.session_accounting import verify_session_accounting
from symbotree_orchestrator.smt_gatekeep import smt_gatekeep_concurrently
from symbotree_orchestrator.soak_runtime import verify_soak_runtime
from symbotree_orchestrator.source_mount import verify_source_mount
from symbotree_orchestrator.supply_chain_audit import verify_supply_chain_audit
from symbotree_orchestrator.symbol_stream import STREAM_FIXTURE_FILES, stream_files_concurrently
from symbotree_orchestrator.usdt_jit_probe import verify_usdt_jit_probe
from symbotree_orchestrator.vuln_patch import verify_vuln_patch
from symbotree_orchestrator.warm_sticky_validate import (
    WARM_STICKY_TICKETS,
    verify_warm_sticky,
)
from symbotree_orchestrator.world_validate import WORLD_TICKETS, verify_world

#: Tickets whose apply-mode execution should exercise the Rust CPU worker
#: pool (PARSER-103) via a non-blocking async dispatch node, rather than
#: relying solely on `cargo test` inside execute_ticket.
PARSER_DISPATCH_TICKETS = {"PARSER-101", "PARSER-102", "PARSER-103"}

#: Tickets whose apply-mode execution should exercise the CACHE-202
#: differential scan (structural hashing + granular invalidation) across a
#: batch of fixtures.
CACHE_SCAN_TICKETS = {"CACHE-201", "CACHE-202"}

#: Tickets whose apply-mode execution should scan a batch of fixtures for
#: plaintext credentials surviving the CACHE-203 masking boundary.
MASKING_AUDIT_TICKETS = {"CACHE-203"}

#: Tickets whose apply-mode execution should fan the CACHE-204 MVCC
#: concurrency suite across concurrent `cargo test` subprocesses.
MVCC_STRESS_TICKETS = {"CACHE-204"}

#: Tickets whose apply-mode execution should map cross-language ASG
#: boundaries via concurrent `symbotree asg` subprocesses.
ASG_MAP_TICKETS = {"PARSER-104"}

#: Tickets whose apply-mode execution should flatten cached ASTs into
#: symbol streams via concurrent `symbotree stream` subprocesses.
STREAM_TICKETS = {"STREAM-301"}

#: Tickets whose apply-mode execution should PageRank-score and threshold
#: symbol streams via concurrent `symbotree stream --rank` subprocesses.
RANK_STREAM_TICKETS = {"STREAM-302"}

#: Tickets whose apply-mode execution should exercise STREAM-303 Semantic
#: Anchor exemption at maximum (99%) truncation across ASG fixtures.
ANCHOR_STREAM_TICKETS = {"STREAM-303"}

#: Tickets whose apply-mode execution should run STREAM-304 token-reduction /
#: TTFT / prompt-cache benchmarking across the 10-repo fixture suite.
BENCHMARK_STREAM_TICKETS = {"STREAM-304"}

#: Tickets whose apply-mode execution should route thresholded symbol streams
#: into abstract SurgeryIntent values (ENGINE-401).
INTENT_ROUTE_TICKETS = {"ENGINE-401"}

#: Tickets whose apply-mode execution should Z3-gate SurgeryIntents on CPU
#: threads (ENGINE-402), covering accept + risk-bypass reject paths.
SMT_GATEKEEP_TICKETS = {"ENGINE-402"}

#: Tickets whose apply-mode execution should exercise ENGINE-403 BMC
#: localization + 50ms SMT budget / Cascading Constraint Fallback.
BMC_BUDGET_TICKETS = {"ENGINE-403"}

#: Tickets whose apply-mode execution should stress constrained decoding +
#: logit masking at T=1.5 (ENGINE-404).
CONSTRAINED_DECODE_TICKETS = {"ENGINE-404"}

#: Tickets whose apply-mode execution should excise/inject AST subtrees via
#: the Local AST Surgery Decoder (DECODER-501) and native-compile the result.
AST_SURGERY_TICKETS = {"DECODER-501"}

#: Tickets whose apply-mode execution should assert DECODER-502 strict
#: fidelity (outside-span identity) on poorly-formatted legacy fixtures.
FIDELITY_SURGERY_TICKETS = {"DECODER-502"}

#: Tickets whose apply-mode execution should fan the DECODER-503 topological
#: DAG locking race suite across concurrent `cargo test` subprocesses.
DAG_LOCK_TICKETS = {"DECODER-503"}

#: Tickets whose apply-mode execution should fan the DECODER-504 O(1) AST
#: memory rollback suite (Stage 4 Deny / SMT timeout) across concurrent
#: `cargo test` subprocesses.
AST_ROLLBACK_TICKETS = {"DECODER-504"}

#: Tickets whose apply-mode execution should verify the CLI-1101 unified
#: clap surface (help subcommands, parse latency < 50ms, invalid args)
#: via concurrent async subprocesses.
CLI_FRAMEWORK_TICKETS = {"CLI-1101"}

#: Tickets whose apply-mode execution should verify the CLI-1102 MCP/RPC
#: daemon (`symbotreed`) via concurrent async UNIX-socket client fixtures.
RPC_DAEMON_TICKETS = {"CLI-1102"}

#: Tickets whose apply-mode execution should fan the QA-1202 agentic
#: evaluation benchmark suite across concurrent async checks.
AGENTIC_EVAL_TICKETS = {"QA-1202"}

#: Tickets whose apply-mode execution should fan SETUP-004 bpftime toolchain
#: (CLI help / mock-malloc compile / attach dry-run) across concurrent async checks.
BPFTIME_ENV_TICKETS = {"SETUP-004"}

#: Tickets whose apply-mode execution should fan INSTRUMENT-601 bpftime
#: userspace probe attach + overhead benchmarks across concurrent async checks.
BPFTIME_PROBE_TICKETS = {"INSTRUMENT-601"}

#: Tickets whose apply-mode execution should fan INSTRUMENT-603 USDT JIT
#: inject + GC-stability attach checks across concurrent async checks.
USDT_JIT_PROBE_TICKETS = {"INSTRUMENT-603"}

#: Tickets whose apply-mode execution should fan INSTRUMENT-602 object
#: staleness / exception-path leak checks across concurrent async checks.
OBJECT_STALENESS_TICKETS = {"INSTRUMENT-602"}

#: Tickets whose apply-mode execution should fan INSTRUMENT-604 lock-free
#: eBPF ring-buffer stress / drain checks across concurrent async checks.
RING_BUFFER_TELEMETRY_TICKETS = {"INSTRUMENT-604"}

#: Tickets whose apply-mode execution should fan OBS-1301 OpenTelemetry /
#: performance-profiling parse-and-patch tracing checks concurrently.
OTEL_PROFILING_TICKETS = {"OBS-1301"}

#: Tickets whose apply-mode execution should fan CI-1003 incremental AST
#: differential SAST / SARIF checks across concurrent async subprocesses.
SAST_SCAN_TICKETS = {"CI-1003"}

#: Tickets whose apply-mode execution should fan SECURITY-801 supply-chain
#: zero-trust baseline-vs-update dependency fixture checks concurrently.
SUPPLY_CHAIN_AUDIT_TICKETS = {"SECURITY-801"}

#: Tickets whose apply-mode execution should fan SECURITY-802 surgical
#: vulnerability-patch fixture checks concurrently.
VULN_PATCH_TICKETS = {"SECURITY-802"}

#: Tickets whose apply-mode execution should fan QUANT-901 Python→C++
#: translation fixture checks concurrently.
QUANT_TRANSLATE_TICKETS = {"QUANT-901"}

#: Tickets whose apply-mode execution should fan QUANT-902 low-latency C++
#: execution-module compile + ≥10× benchmark checks concurrently.
QUANT_MODULE_TICKETS = {"QUANT-902"}

#: Tickets whose apply-mode execution should fan QUANT-903 Z3 structural
#: risk-gate accept + reject fixture checks concurrently.
QUANT_RISK_GATE_TICKETS = {"QUANT-903"}

#: Tickets whose apply-mode execution should fan QUANT-904 eBPF latency
#: profiling / H_node correlation checks concurrently.
QUANT_LATENCY_PROFILE_TICKETS = {"QUANT-904"}

#: Tickets whose apply-mode execution should fan BOOTSTRAP-701 Stage 1
#: host-parse self-ingest / parity checks concurrently.
HOST_PARSE_TICKETS = {"BOOTSTRAP-701"}

#: Tickets whose apply-mode execution should fan BOOTSTRAP-702 Stage 2
#: PGO / Pareto / Shadow Graph self-optimization checks concurrently.
SELF_OPTIMIZE_TICKETS = {"BOOTSTRAP-702"}

#: Tickets whose apply-mode execution should fan BOOTSTRAP-703 Stage 3
#: full self-hosting (binary emit / hot-swap / multipass e2e) concurrently.
SELF_HOST_TICKETS = {"BOOTSTRAP-703"}

#: Tickets whose apply-mode execution should fan CI-1004 release-artifact /
#: checksum / GHCR image-tag checks concurrently.
RELEASE_ARTIFACTS_TICKETS = {"CI-1004"}

#: Tickets whose apply-mode execution should fan AUTONOMY-1501 soak-deploy /
#: health-probe / restart smoke checks concurrently.
SOAK_RUNTIME_TICKETS = {"AUTONOMY-1501"}

#: Tickets whose apply-mode execution should fan AUTONOMY-1502 authenticated
#: remote MCP/API gateway contract checks concurrently.
REMOTE_MCP_TICKETS = {"AUTONOMY-1502"}
# Re-exported from local_ci_validate for graph routing.

#: Tickets whose apply-mode execution should fan AUTONOMY-1503 architect
#: capability + risk inventory analysis concurrently.
ARCHITECT_INVENTORY_TICKETS = {"AUTONOMY-1503"}

#: Tickets whose apply-mode execution should fan AUTONOMY-1504 durable
#: self-heal queue ingest / query checks concurrently.
HEAL_QUEUE_TICKETS = {"AUTONOMY-1504"}

#: Tickets whose apply-mode execution should fan AUTONOMY-1505 surgical
#: self-heal / optimize Shadow Graph checks concurrently.
SELF_HEAL_TICKETS = {"AUTONOMY-1505"}

#: Tickets whose apply-mode execution should fan AUTONOMY-1506 closed-loop
#: analyze→queue→heal→verify→promote (dry-run / apply sandbox / rollback).
CLOSED_LOOP_TICKETS = {"AUTONOMY-1506"}

#: Tickets whose apply-mode execution should fan CLOUD-1601 hosted MCP ADR
#: presence / required-section / secret-hygiene checks concurrently.
HOSTED_MCP_TICKETS = {"CLOUD-1601"}

#: Tickets whose apply-mode execution should fan CLOUD-1602 multi-registry
#: Hub mirror dry-run / secret-presence / docs checks concurrently.
MULTI_REGISTRY_TICKETS = {"CLOUD-1602"}

#: Tickets whose apply-mode execution should fan CLOUD-1603 Cloud Run
#: entrypoint/$PORT/health + Terraform/gcloud skeleton checks concurrently.
CLOUD_RUN_SERVICE_TICKETS = {"CLOUD-1603"}

#: Tickets whose apply-mode execution should fan CLOUD-1604 Secret Manager
#: wiring + autonomy-edge allowlist / mutator denylist checks concurrently.
SECRETS_EDGE_TICKETS = {"CLOUD-1604"}

#: Tickets whose apply-mode execution should fan CLOUD-1605 Cursor HTTPS
#: MCP config / bridge TLS+retry / secret-hygiene checks concurrently.
CURSOR_HTTPS_PACK_TICKETS = {"CLOUD-1605"}

#: Tickets whose apply-mode execution should fan CLOUD-1606 live dress
#: rehearsal runbook / smoke contract / free-tier ops checks concurrently.
LIVE_DRESS_REHEARSAL_TICKETS = {"CLOUD-1606"}

#: Tickets whose apply-mode execution should fan SELFOPT-1701 private
#: Cursor MCP control plane docs / stdio split / allowlist / validate checks.
PRIVATE_MCP_PLANE_TICKETS = {"SELFOPT-1701"}

#: Tickets whose apply-mode execution should fan SELFOPT-1702 platform
#: source mount / fixture-pack / slim-edge path-contract checks.
SOURCE_MOUNT_TICKETS = {"SELFOPT-1702"}

#: Tickets whose apply-mode execution should fan SELFOPT-1703 MCP gap
#: bridge playbook / CLI contracts / edge-gate / validate checks.
MCP_GAP_BRIDGE_TICKETS = {"SELFOPT-1703"}

#: Tickets whose apply-mode execution should fan SELFOPT-1704 one full
#: Cursor self-heal iteration docs / sandbox / promote-status / validate.
FULL_HEAL_ITERATION_TICKETS = {"SELFOPT-1704"}

#: Tickets whose apply-mode execution should fan SELFOPT-1705 gate evidence
#: / CI workflow / OVERSEER-hook / promote-discipline / validate checks.
GATE_EVIDENCE_PROMOTE_TICKETS = {"SELFOPT-1705"}

#: Tickets whose apply-mode execution should fan SELFOPT-1706 rc3 cut
#: / release.yml / package-validate / catalog-closure / edge redeploy checks.
RC3_CUT_TICKETS = {"SELFOPT-1706"}

#: Tickets whose apply-mode execution should fan CTXPACK-1801 pack_context
#: tool contract / dispatch-clamp / secret-hygiene / edge-invariant checks,
#: plus the CTXPACK-1803 edit-mode-resolution contract, the CTXPACK-1901
#: TypeScript/TSX language-coverage contract, the CTXPACK-1903/1904/1905
#: bounded-reply and threshold-escalation contracts, the CTXPACK-2001
#: multi-client delivery contract, and the CTXPACK-2003 STREAM-302 floor.
PACK_CONTEXT_TICKETS = {
    "CTXPACK-1801",
    "CTXPACK-1803",
    "CTXPACK-1901",
    "CTXPACK-1903",
    "CTXPACK-1904",
    "CTXPACK-1905",
    "CTXPACK-2001",
    "CTXPACK-2003",
    "CTXPACK-2101",
    "CTXPACK-2102",
    "CTXPACK-2103",
    "CTXPACK-2201",
    "CTXPACK-2202",
    "CTXPACK-2203",
    "CTXPACK-2301",
    "CTXPACK-2302",
    "CTXPACK-2303",
}

#: Tickets whose apply-mode execution should fan CTXPACK-1802 Cursor
#: default-on config / prompt-pack / session-metric / secret-hygiene /
#: edge-invariant + catalog-closure checks, plus the CTXPACK-1902 measured
#: session economics and their break-even follow-through, and the CTXPACK-2002
#: real-repository baseline + ratchet.
SESSION_ACCOUNTING_TICKETS = {"CTXPACK-1802", "CTXPACK-1902", "CTXPACK-2002"}


class OrchestratorState(TypedDict, total=False):
    root: str
    phase: int | None
    ticket_id: str | None
    dry_run: bool
    apply: bool
    max_tickets: int
    catalog_version: int
    architecture: str
    selected: dict[str, Any] | None
    plan: dict[str, Any] | None
    execution: dict[str, Any] | None
    completed: Annotated[list[str], operator.add]
    messages: Annotated[list[str], operator.add]
    status_summary: dict[str, int]
    done: bool


def _ticket_dict(ticket: Ticket) -> dict[str, Any]:
    return {
        "id": ticket.id,
        "title": ticket.title,
        "epic": ticket.epic,
        "priority": ticket.priority,
        "status": ticket.status,
        "phase_id": ticket.phase_id,
        "phase_name": ticket.phase_name,
        "paths": ticket.paths,
    }


def load_catalog_node(state: OrchestratorState) -> dict[str, Any]:
    root = Path(state.get("root") or repo_root_from())
    catalog = load_catalog(root)
    summary = catalog.summary(state.get("phase"))
    return {
        "root": str(root),
        "catalog_version": catalog.version,
        "architecture": catalog.architecture,
        "status_summary": summary,
        "messages": [
            (f"Loaded catalog v{catalog.version} ({catalog.architecture}) summary={summary}")
        ],
    }


def select_next_node(state: OrchestratorState) -> dict[str, Any]:
    root = Path(state["root"])
    catalog = load_catalog(root)
    phase = state.get("phase")
    ticket_id = state.get("ticket_id")

    ticket: Ticket | None
    if ticket_id:
        ticket = catalog.get(ticket_id)
    else:
        ticket = catalog.next_open(phase)

    if ticket is None:
        return {
            "selected": None,
            "done": True,
            "messages": ["No open tickets remain for the requested scope."],
        }

    completed = state.get("completed") or []
    max_tickets = int(state.get("max_tickets") or 1)
    if len(completed) >= max_tickets and not ticket_id:
        return {
            "selected": None,
            "done": True,
            "messages": [f"Reached max_tickets={max_tickets}."],
        }

    return {
        "selected": _ticket_dict(ticket),
        "done": False,
        "messages": [f"Selected {ticket.id}: {ticket.title} [{ticket.status}]"],
    }


def plan_node(state: OrchestratorState) -> dict[str, Any]:
    selected = state.get("selected")
    if not selected:
        return {"plan": None}
    ticket = Ticket(
        id=selected["id"],
        title=selected["title"],
        epic=selected["epic"],
        priority=selected["priority"],
        status=selected["status"],
        phase_id=selected["phase_id"],
        phase_name=selected["phase_name"],
        paths=selected.get("paths") or [],
    )
    plan = plan_ticket(ticket)
    return {"plan": plan, "messages": [f"Planned {ticket.id} with {len(plan['steps'])} steps"]}


def execute_node(state: OrchestratorState) -> dict[str, Any]:
    selected = state.get("selected")
    if not selected:
        return {"execution": None}
    root = Path(state["root"])
    ticket = Ticket(
        id=selected["id"],
        title=selected["title"],
        epic=selected["epic"],
        priority=selected["priority"],
        status=selected["status"],
        phase_id=selected["phase_id"],
        phase_name=selected["phase_name"],
        paths=selected.get("paths") or [],
    )
    result = execute_ticket(
        root,
        ticket,
        dry_run=bool(state.get("dry_run", True)),
        apply=bool(state.get("apply", False)),
    )
    completed = [ticket.id] if result.get("ok") else []
    return {
        "execution": result,
        "completed": completed,
        "messages": [f"Executed {ticket.id} mode={result.get('mode')} ok={result.get('ok')}"],
    }


async def bpftime_env_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan SETUP-004 bpftime toolchain checks without blocking the event loop.

    Concurrently awaits CLI help, mock-malloc compile, and rootless attach
    dry-run (plus structural Dev Container / submodule wiring) so apply-mode
    SETUP-004 verification stays async-friendly for LangGraph.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in BPFTIME_ENV_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [f"Skipped bpftime env verification for {selected['id']} (apply=False)"]
        }

    root = Path(state["root"])
    result = await verify_bpftime_env(root)
    execution = dict(state.get("execution") or {})
    execution["bpftime_env"] = result
    if not result.get("ok"):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"bpftime env {selected['id']} across {result.get('chunk_count')} "
                f"concurrent checks: ok={result.get('ok')} "
                f"cli_present={result.get('cli_present')} "
                f"structural_ok={result.get('structural_ok')}"
            )
        ],
    }


async def dispatch_parse_node(state: OrchestratorState) -> dict[str, Any]:
    """Dispatch parser tickets' fixtures to the CPU worker pool asynchronously.

    This is the orchestration hook for PARSER-103: instead of the graph's
    event loop blocking on Tree-sitter parsing itself, this async node
    awaits the `symbotree parse-batch` subprocess (backed by
    `ParserWorkerPool`) so the graph runtime remains free while CPU worker
    threads do the actual AST generation. For PARSER-101 it also fans the
    polyglot corpus (≥10 files per language) across concurrent per-language
    batches via LangGraph-friendly asyncio gather. No-ops for non-parser
    tickets and for dry runs, since there is nothing to verify yet.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in PARSER_DISPATCH_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [f"Skipped CPU worker pool dispatch for {selected['id']} (apply=False)"]
        }

    root = Path(state["root"])
    result = await dispatch_parse_batch(root, PARSER_FIXTURE_FILES)
    execution = dict(state.get("execution") or {})
    execution["parse_dispatch"] = result
    messages = [
        (
            f"Dispatched {len(PARSER_FIXTURE_FILES)} fixture files to the CPU "
            f"worker pool for {selected['id']}: ok={result.get('ok')}"
        )
    ]

    if selected["id"] == "PARSER-101":
        corpus = await dispatch_polyglot_corpus(root)
        execution["polyglot_corpus"] = corpus
        messages.append(
            f"Fanned polyglot corpus across {len(corpus.get('languages') or [])} "
            f"languages ({corpus.get('succeeded')}/{corpus.get('total')} files): "
            f"ok={corpus.get('ok')}"
        )

    return {
        "execution": execution,
        "messages": messages,
    }


async def differential_scan_node(state: OrchestratorState) -> dict[str, Any]:
    """Run the CACHE-202 differential scan over a fixture batch.

    Structural hashing only pays off if re-parsing a file reports the
    subtrees that actually changed, so cache tickets are verified by
    scanning real fixtures rather than by `cargo test` alone. The scan is
    fanned out across concurrently awaited `symbotree diff` subprocesses,
    keeping the graph event loop free while the Rust side parses and hashes.
    No-ops for non-cache tickets and for dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in CACHE_SCAN_TICKETS:
        return {}
    if not state.get("apply"):
        return {"messages": [f"Skipped differential scan for {selected['id']} (apply=False)"]}

    root = Path(state["root"])
    result = await scan_files_concurrently(root, CACHE_SCAN_FIXTURE_FILES)
    execution = dict(state.get("execution") or {})
    execution["differential_scan"] = result
    return {
        "execution": execution,
        "messages": [
            (
                f"Differentially scanned {len(CACHE_SCAN_FIXTURE_FILES)} fixtures for "
                f"{selected['id']} across {result.get('chunk_count')} concurrent chunks: "
                f"ok={result.get('ok')} changed_files={result.get('changed_files')}"
            )
        ],
    }


async def leak_audit_node(state: OrchestratorState) -> dict[str, Any]:
    """Scan a fixture batch for credentials surviving the masking boundary.

    CACHE-203's guarantee is negative -- *no* plaintext leaves the process --
    and a negative guarantee is only worth what you scan for, so masking
    tickets are verified by auditing real fixtures rather than by `cargo
    test` alone. Chunks are dispatched to concurrently awaited `symbotree
    mask --audit` subprocesses, keeping the graph event loop free while the
    Rust side masks, re-parses and re-scans. No-ops for other tickets and
    for dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in MASKING_AUDIT_TICKETS:
        return {}
    if not state.get("apply"):
        return {"messages": [f"Skipped leak audit for {selected['id']} (apply=False)"]}

    root = Path(state["root"])
    result = await audit_files_concurrently(root, SECRET_FIXTURE_FILES)
    execution = dict(state.get("execution") or {})
    execution["leak_audit"] = result
    if not result.get("ok") and not result.get("skipped"):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Leak-audited {len(SECRET_FIXTURE_FILES)} fixtures for "
                f"{selected['id']} across {result.get('chunk_count')} concurrent chunks: "
                f"leaked={result.get('leaked')} "
                f"masks={len(result.get('distinct_masks') or [])}"
            )
        ],
    }


async def mvcc_stress_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan CACHE-204 concurrency filters across async cargo-test subprocesses.

    MVCC is a concurrency property -- replicas + CAS under multi-threaded
    load -- so apply-mode verification awaits the dedicated
    `mvcc_concurrency` suite as concurrent asyncio subprocesses rather than
    blocking the graph event loop on a single `cargo test --workspace`.
    No-ops for other tickets and for dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in MVCC_STRESS_TICKETS:
        return {}
    if not state.get("apply"):
        return {"messages": [f"Skipped MVCC stress for {selected['id']} (apply=False)"]}

    root = Path(state["root"])
    result = await stress_mvcc_concurrently(root, filters=MVCC_TEST_FILTERS)
    execution = dict(state.get("execution") or {})
    execution["mvcc_stress"] = result
    if not result.get("ok") and not result.get("skipped"):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"MVCC-stressed {selected['id']} across {result.get('chunk_count')} "
                f"concurrent cargo-test filters: ok={result.get('ok')} "
                f"lock_errors={result.get('lock_errors')}"
            )
        ],
    }


async def asg_map_node(state: OrchestratorState) -> dict[str, Any]:
    """Map cross-language ASG boundaries for PARSER-104 fixture pairs.

    The DoD requires a directed Go(@Handler) -> C++(@MemoryPointer) edge in
    the unified graph. Apply-mode verification fans the ASG fixture pair
    (and a negative polyglot chunk) across concurrently awaited
    `symbotree asg` subprocesses so the LangGraph event loop stays free
    while the Rust worker pool parses and the cache records non-tree edges.
    No-ops for other tickets and for dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in ASG_MAP_TICKETS:
        return {}
    if not state.get("apply"):
        return {"messages": [f"Skipped ASG mapping for {selected['id']} (apply=False)"]}

    root = Path(state["root"])
    result = await map_asg_concurrently(
        root,
        [ASG_FIXTURE_FILES, ASG_NEGATIVE_FIXTURE_FILES],
        cache_write=True,
    )
    execution = dict(state.get("execution") or {})
    execution["asg_map"] = result
    if not result.get("ok") and not result.get("skipped"):
        execution["ok"] = False
    if result.get("ok") and not result.get("skipped") and not result.get("has_handler_memory_link"):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"ASG-mapped {selected['id']} across {result.get('chunk_count')} "
                f"concurrent fixture groups: ok={result.get('ok')} "
                f"edges={result.get('edge_count')} "
                f"handler_link={result.get('has_handler_memory_link')}"
            )
        ],
    }


async def symbol_stream_node(state: OrchestratorState) -> dict[str, Any]:
    """Flatten cached ASTs into symbol streams for STREAM-301 fixtures.

    Apply-mode verification fans polyglot/diff fixtures across concurrently
    awaited `symbotree stream` subprocesses so the LangGraph event loop stays
    free while the Rust side upserts into SQLite and serializes structural
    intent markers (no punctuation sugar). No-ops for other tickets / dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in STREAM_TICKETS:
        return {}
    if not state.get("apply"):
        return {"messages": [f"Skipped symbol stream for {selected['id']} (apply=False)"]}

    root = Path(state["root"])
    result = await stream_files_concurrently(root, STREAM_FIXTURE_FILES)
    execution = dict(state.get("execution") or {})
    execution["symbol_stream"] = result
    skipped = bool(result.get("skipped"))
    structural_ok = bool(
        result.get("has_func") and result.get("has_if") and result.get("has_return")
    )
    if not (skipped or (result.get("ok") and not result.get("sugar_leaked") and structural_ok)):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Symbol-streamed {selected['id']} across {result.get('chunk_count')} "
                f"concurrent chunks: ok={result.get('ok')} "
                f"symbols={result.get('total_symbols')} "
                f"sugar_leaked={result.get('sugar_leaked')}"
            )
        ],
    }


async def rank_stream_node(state: OrchestratorState) -> dict[str, Any]:
    """PageRank-score and threshold symbol streams for STREAM-302 fixtures.

    Apply-mode verification fans the mock application graph (and polyglot
    companions) across concurrently awaited
    `symbotree stream --rank --threshold-percentile` subprocesses so the
    LangGraph event loop stays free while Rust walks the cached AST/ASG
    graph, scores inbound structural dependencies, and truncates boilerplate.
    No-ops for other tickets / dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in RANK_STREAM_TICKETS:
        return {}
    if not state.get("apply"):
        return {"messages": [f"Skipped rank stream for {selected['id']} (apply=False)"]}

    root = Path(state["root"])
    result = await rank_files_concurrently(root, RANK_FIXTURE_FILES)
    execution = dict(state.get("execution") or {})
    execution["rank_stream"] = result
    skipped = bool(result.get("skipped"))
    structural_ok = bool(
        result.get("has_main")
        and result.get("has_core_util")
        and result.get("has_control_flow")
        and not result.get("orphan_above_main")
        and result.get("truncated")
    )
    if not (skipped or (result.get("ok") and not result.get("sugar_leaked") and structural_ok)):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Rank-streamed {selected['id']} across {result.get('chunk_count')} "
                f"concurrent chunks: ok={result.get('ok')} "
                f"symbols={result.get('total_symbols')}/"
                f"{result.get('total_pre_threshold')} "
                f"truncated={result.get('truncated')} "
                f"orphan_above_main={result.get('orphan_above_main')}"
            )
        ],
    }


async def anchor_stream_node(state: OrchestratorState) -> dict[str, Any]:
    """Verify STREAM-303 Semantic Anchors survive 99% truncation.

    Apply-mode verification fans the isolated Go→C++ pointer fixture through
    concurrently awaited `symbotree stream --rank --threshold-percentile 99`
    subprocesses. Cross-language / memory / risk anchors must remain in the
    final stream while ordinary boilerplate is still truncated. No-ops for
    other tickets / dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in ANCHOR_STREAM_TICKETS:
        return {}
    if not state.get("apply"):
        return {"messages": [f"Skipped anchor stream for {selected['id']} (apply=False)"]}

    root = Path(state["root"])
    result = await anchor_files_concurrently(root, ANCHOR_FIXTURE_FILES)
    execution = dict(state.get("execution") or {})
    execution["anchor_stream"] = result
    skipped = bool(result.get("skipped"))
    structural_ok = bool(
        result.get("anchors_retained")
        and result.get("truncated")
        and not result.get("sugar_leaked")
    )
    if not (skipped or (result.get("ok") and structural_ok)):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Anchor-streamed {selected['id']} across {result.get('chunk_count')} "
                f"concurrent chunks: ok={result.get('ok')} "
                f"symbols={result.get('total_symbols')}/"
                f"{result.get('total_pre_threshold')} "
                f"anchors={result.get('total_anchors')} "
                f"retained={result.get('anchors_retained')} "
                f"truncated={result.get('truncated')}"
            )
        ],
    }


async def benchmark_stream_node(state: OrchestratorState) -> dict[str, Any]:
    """Validate STREAM-304 token reduction, TTFT, and prompt-cache targets.

    Apply-mode verification fans the 10-repo enterprise fixture suite through
    concurrently awaited `symbotree stream --benchmark` subprocesses so the
    LangGraph event loop stays free while Rust measures compact-stream tokens
    vs raw source, simulated/local TTFT, and static-prefix cache utilization.
    No-ops for other tickets / dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in BENCHMARK_STREAM_TICKETS:
        return {}
    if not state.get("apply"):
        return {"messages": [f"Skipped benchmark stream for {selected['id']} (apply=False)"]}

    root = Path(state["root"])
    result = await benchmark_files_concurrently(root, BENCHMARK_FIXTURE_FILES)
    execution = dict(state.get("execution") or {})
    execution["benchmark_stream"] = result
    skipped = bool(result.get("skipped"))
    structural_ok = bool(
        result.get("meets_reduction_target")
        and result.get("meets_prompt_cache_target")
        and result.get("all_accelerated")
        and int(result.get("context_loss_errors") or 0) == 0
        and int(result.get("fixture_count") or 0) >= 10
    )
    if not (skipped or (result.get("ok") and structural_ok)):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Benchmark-streamed {selected['id']} across {result.get('chunk_count')} "
                f"concurrent chunks: ok={result.get('ok')} "
                f"reduction={result.get('reduction_ratio')} "
                f"cache_util={result.get('prompt_cache_utilization')} "
                f"ttft_speedup={result.get('mean_ttft_speedup')} "
                f"accelerated={result.get('all_accelerated')}"
            )
        ],
    }


async def intent_route_node(state: OrchestratorState) -> dict[str, Any]:
    """Route thresholded symbol streams into SurgeryIntent (ENGINE-401).

    Apply-mode verification fans the insecure-call fixture through concurrently
    awaited `symbotree intent --backend mock` subprocesses so the LangGraph
    event loop stays free while Rust ranks the stream, runs compact symbolic
    attention, and emits abstract structural intents (never raw syntax).
    No-ops for other tickets / dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in INTENT_ROUTE_TICKETS:
        return {}
    if not state.get("apply"):
        return {"messages": [f"Skipped intent routing for {selected['id']} (apply=False)"]}

    root = Path(state["root"])
    result = await intent_files_concurrently(root, INTENT_FIXTURE_FILES)
    execution = dict(state.get("execution") or {})
    execution["intent_route"] = result
    skipped = bool(result.get("skipped"))
    structural_ok = bool(
        result.get("has_structural_intent")
        and not result.get("syntax_leaked")
        and result.get("within_vram_ceiling")
    )
    if not (skipped or (result.get("ok") and structural_ok)):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Intent-routed {selected['id']} across {result.get('chunk_count')} "
                f"concurrent chunks: ok={result.get('ok')} "
                f"intents={result.get('total_intents')} "
                f"peak_vram={result.get('peak_vram_bytes')} "
                f"syntax_leaked={result.get('syntax_leaked')}"
            )
        ],
    }


async def smt_gatekeep_node(state: OrchestratorState) -> dict[str, Any]:
    """Z3-gate SurgeryIntents on CPU threads (ENGINE-402).

    Apply-mode verification fans the trade fixture through concurrently
    awaited `symbotree intent --smt-gate` subprocesses (sound accept path)
    and `--inject-risk-bypass` (malformed LLM Excise of risk_check). The
    LangGraph event loop stays free while the Rust CPU SMT pool decides
    SAT/UNSAT; rejected batches must not be decoder-admitted. No-ops for
    other tickets / dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in SMT_GATEKEEP_TICKETS:
        return {}
    if not state.get("apply"):
        return {"messages": [f"Skipped SMT gatekeeping for {selected['id']} (apply=False)"]}

    root = Path(state["root"])
    result = await smt_gatekeep_concurrently(root)
    execution = dict(state.get("execution") or {})
    execution["smt_gatekeep"] = result
    skipped = bool(result.get("skipped"))
    structural_ok = bool(
        result.get("accept_ok")
        and result.get("reject_ok")
        and result.get("has_accept")
        and result.get("has_reject")
    )
    if not (skipped or (result.get("ok") and structural_ok)):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"SMT-gated {selected['id']} across {result.get('chunk_count')} "
                f"concurrent chunks: ok={result.get('ok')} "
                f"accept={result.get('has_accept')} "
                f"reject={result.get('has_reject')}"
            )
        ],
    }


async def bmc_budget_node(state: OrchestratorState) -> dict[str, Any]:
    """BMC-localize SMT + enforce the 50ms budget (ENGINE-403).

    Apply-mode verification fans the NP-hard fixture through concurrently
    awaited `symbotree intent --smt-gate --inject-np-hard` subprocesses (timeout
    + Cascading Constraint Fallback) and the same fixture without NP-hard
    injection (localized accept path that excludes global helpers). The
    LangGraph event loop stays free while Rust CPU SMT workers abort at 50ms.
    No-ops for other tickets / dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in BMC_BUDGET_TICKETS:
        return {}
    if not state.get("apply"):
        return {"messages": [f"Skipped BMC budgeting for {selected['id']} (apply=False)"]}

    root = Path(state["root"])
    result = await bmc_budget_concurrently(root)
    execution = dict(state.get("execution") or {})
    execution["bmc_budget"] = result
    skipped = bool(result.get("skipped"))
    structural_ok = bool(
        result.get("timeout_ok")
        and result.get("localize_ok")
        and result.get("has_timeout")
        and result.get("has_fallback")
        and result.get("has_localized")
    )
    if not (skipped or (result.get("ok") and structural_ok)):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"BMC-budgeted {selected['id']} across {result.get('chunk_count')} "
                f"concurrent chunks: ok={result.get('ok')} "
                f"timeout={result.get('has_timeout')} "
                f"fallback={result.get('has_fallback')} "
                f"localized={result.get('has_localized')}"
            )
        ],
    }


async def constrained_decode_node(state: OrchestratorState) -> dict[str, Any]:
    """Constrained decoding + logit masking at T=1.5 (ENGINE-404).

    Apply-mode verification fans high-temperature hallucination fixtures
    through concurrently awaited
    `symbotree intent --constrained-decoding --temperature 1.5` subprocesses.
    The LangGraph event loop stays free while the Rust engine masks invalid
    structural tokens to absolute zero probability. No-ops for other tickets
    / dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in CONSTRAINED_DECODE_TICKETS:
        return {}
    if not state.get("apply"):
        return {"messages": [f"Skipped constrained decoding for {selected['id']} (apply=False)"]}

    root = Path(state["root"])
    result = await constrained_decode_concurrently(root, CONSTRAINED_FIXTURE_FILES)
    execution = dict(state.get("execution") or {})
    execution["constrained_decode"] = result
    skipped = bool(result.get("skipped"))
    structural_ok = bool(
        result.get("schema_ok")
        and not result.get("syntax_leaked")
        and result.get("hallucination_logits_present")
    )
    if not (skipped or (result.get("ok") and structural_ok)):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Constrained-decoded {selected['id']} across {result.get('chunk_count')} "
                f"concurrent chunks: ok={result.get('ok')} "
                f"schema_ok={result.get('schema_ok')} "
                f"T={result.get('temperature')} "
                f"compliant={result.get('schema_compliant_intents')}"
            )
        ],
    }


async def ast_surgery_node(state: OrchestratorState) -> dict[str, Any]:
    """Local AST surgery: excision / injection + native compile (DECODER-501).

    Apply-mode verification fans RawSQLExecution fixtures through concurrently
    awaited `symbotree decode --compile` subprocesses. The LangGraph event loop
    stays free while Rust localizes H_node targets, splices parameterized_query
    nodes via local codegen (LLM bypassed), and verifies gcc acceptance.
    No-ops for other tickets / dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in AST_SURGERY_TICKETS:
        return {}
    if not state.get("apply"):
        return {"messages": [f"Skipped AST surgery for {selected['id']} (apply=False)"]}

    root = Path(state["root"])
    result = await ast_surgery_concurrently(root, SURGERY_FIXTURE_FILES)
    execution = dict(state.get("execution") or {})
    execution["ast_surgery"] = result
    skipped = bool(result.get("skipped"))
    structural_ok = bool(
        result.get("excised_or_replaced")
        and result.get("parameterized")
        and result.get("compile_ok")
        and result.get("llm_syntax_bypassed")
    )
    if not (skipped or (result.get("ok") and structural_ok)):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"AST-surgery {selected['id']} across {result.get('chunk_count')} "
                f"concurrent chunks: ok={result.get('ok')} "
                f"parameterized={result.get('parameterized')} "
                f"compile_ok={result.get('compile_ok')} "
                f"llm_bypassed={result.get('llm_syntax_bypassed')}"
            )
        ],
    }


async def fidelity_surgery_node(state: OrchestratorState) -> dict[str, Any]:
    """Strict fidelity surgery on poorly-formatted legacy fixtures (DECODER-502).

    Apply-mode verification fans legacy_messy fixtures through concurrently
    awaited `symbotree decode` subprocesses, then asserts outside-span byte
    identity and sibling formatting markers without blocking the event loop.
    No-ops for other tickets / dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in FIDELITY_SURGERY_TICKETS:
        return {}
    if not state.get("apply"):
        return {"messages": [f"Skipped fidelity surgery for {selected['id']} (apply=False)"]}

    root = Path(state["root"])
    result = await fidelity_surgery_concurrently(root, FIDELITY_FIXTURE_FILES)
    execution = dict(state.get("execution") or {})
    execution["fidelity_surgery"] = result
    skipped = bool(result.get("skipped"))
    fidelity_ok = bool(
        result.get("outside_identical")
        and result.get("diff_local_to_targets")
        and result.get("sibling_markers_ok")
        and result.get("excised_or_replaced")
        and result.get("llm_syntax_bypassed")
    )
    if not (skipped or (result.get("ok") and fidelity_ok)):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Fidelity-surgery {selected['id']} across {result.get('chunk_count')} "
                f"concurrent chunks: ok={result.get('ok')} "
                f"outside_identical={result.get('outside_identical')} "
                f"diff_local={result.get('diff_local_to_targets')} "
                f"siblings_ok={result.get('sibling_markers_ok')}"
            )
        ],
    }


async def dag_lock_node(state: OrchestratorState) -> dict[str, Any]:
    """Topological DAG locking for concurrent parent∩child edits (DECODER-503).

    Apply-mode verification fans the same-millisecond race suite through
    concurrently awaited `cargo test -p symbotree-decoder --test topo_dag_lock`
    subprocesses without blocking the LangGraph event loop. Asserts children
    lock before parents and the tree stays syntactically valid.
    No-ops for other tickets / dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in DAG_LOCK_TICKETS:
        return {}
    if not state.get("apply"):
        return {"messages": [f"Skipped DAG locking for {selected['id']} (apply=False)"]}

    root = Path(state["root"])
    result = await dag_lock_concurrently(root)
    execution = dict(state.get("execution") or {})
    execution["dag_lock"] = result
    skipped = bool(result.get("skipped"))
    lock_ok = bool(
        result.get("child_before_parent") and not result.get("corruption") and result.get("ok")
    )
    if not (skipped or lock_ok):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"DAG-lock {selected['id']} across {result.get('chunk_count')} "
                f"concurrent chunks: ok={result.get('ok')} "
                f"child_before_parent={result.get('child_before_parent')} "
                f"corruption={result.get('corruption')}"
            )
        ],
    }


async def ast_rollback_node(state: OrchestratorState) -> dict[str, Any]:
    """O(1) AST memory rollback on Stage 4 Deny (DECODER-504).

    Apply-mode verification fans the Z3-timeout / complex-excision rollback
    suite through concurrently awaited
    `cargo test -p symbotree-decoder --test ast_memory_rollback` subprocesses
    without blocking the LangGraph event loop. Asserts durable file + SQLite
    H_cached match the pre-surgery baseline after an O(1) pointer reset.
    No-ops for other tickets / dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in AST_ROLLBACK_TICKETS:
        return {}
    if not state.get("apply"):
        return {"messages": [f"Skipped AST rollback for {selected['id']} (apply=False)"]}

    root = Path(state["root"])
    result = await ast_rollback_concurrently(root)
    execution = dict(state.get("execution") or {})
    execution["ast_rollback"] = result
    skipped = bool(result.get("skipped"))
    rollback_ok = bool(
        result.get("within_5ms")
        and result.get("durable_untouched")
        and result.get("pointer_reset")
        and result.get("ok")
    )
    if not (skipped or rollback_ok):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"AST-rollback {selected['id']} across {result.get('chunk_count')} "
                f"concurrent chunks: ok={result.get('ok')} "
                f"within_5ms={result.get('within_5ms')} "
                f"durable_untouched={result.get('durable_untouched')} "
                f"pointer_reset={result.get('pointer_reset')}"
            )
        ],
    }


async def cli_framework_node(state: OrchestratorState) -> dict[str, Any]:
    """Verify the CLI-1101 unified clap surface without blocking the event loop.

    Apply-mode verification fans `--help`, parse-latency, and invalid-argument
    fixtures across concurrently awaited `symbotree` subprocesses. No-ops for
    other tickets / dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in CLI_FRAMEWORK_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [f"Skipped CLI framework verification for {selected['id']} (apply=False)"]
        }

    root = Path(state["root"])
    result = await verify_cli_framework(root)
    execution = dict(state.get("execution") or {})
    execution["cli_framework"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    parse_ms = (result.get("parse_latency") or {}).get("elapsed_ms")
    return {
        "execution": execution,
        "messages": [
            (
                f"CLI-framework {selected['id']} across {result.get('chunk_count')} "
                f"concurrent checks: ok={result.get('ok')} "
                f"parse_elapsed_ms={parse_ms}"
            )
        ],
    }


async def rpc_daemon_node(state: OrchestratorState) -> dict[str, Any]:
    """Verify the CLI-1102 MCP/RPC daemon without blocking the event loop.

    Apply-mode verification starts `symbotreed` on a private UNIX socket and
    fans concurrent MCP client fixtures (tools/list, query_ast_node,
    execute_ast_surgery, concurrent run_sast_scan). No-ops for other tickets
    / dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in RPC_DAEMON_TICKETS:
        return {}
    if not state.get("apply"):
        return {"messages": [f"Skipped RPC daemon verification for {selected['id']} (apply=False)"]}

    root = Path(state["root"])
    result = await verify_rpc_daemon(root)
    execution = dict(state.get("execution") or {})
    execution["rpc_daemon"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    concurrent = result.get("concurrent") or {}
    return {
        "execution": execution,
        "messages": [
            (
                f"RPC-daemon {selected['id']} across {result.get('chunk_count')} "
                f"concurrent checks: ok={result.get('ok')} "
                f"concurrent_successes={concurrent.get('successes')} "
                f"dropped={concurrent.get('dropped_connections')}"
            )
        ],
    }


async def agentic_eval_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan the QA-1202 agentic evaluation suite without blocking the event loop.

    Apply-mode verification loads the 50-scenario manifest, awaits
    `cargo test --bench agentic_eval`, and asserts the Markdown report's
    0% Syntax Error Rate gate. No-ops for other tickets / dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in AGENTIC_EVAL_TICKETS:
        return {}
    if not state.get("apply"):
        return {"messages": [f"Skipped agentic evaluation for {selected['id']} (apply=False)"]}

    root = Path(state["root"])
    result = await verify_agentic_eval(root)
    execution = dict(state.get("execution") or {})
    execution["agentic_eval"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    syntax = result.get("syntax_gate") or {}
    return {
        "execution": execution,
        "messages": [
            (
                f"Agentic-eval {selected['id']} across {result.get('chunk_count')} "
                f"concurrent checks: ok={result.get('ok')} "
                f"syntax_error_rate_zero={syntax.get('syntax_error_rate_zero')}"
            )
        ],
    }


async def bpftime_probe_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan INSTRUMENT-601 bpftime probe attach/benchmark checks asynchronously.

    Apply-mode verification concurrently awaits the instrument attach suite,
    the bpftime_overhead bench, and the daemon MCP attach_bpftime_probes e2e
    test without blocking the LangGraph event loop. No-ops for other tickets
    / dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in BPFTIME_PROBE_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [f"Skipped bpftime probe verification for {selected['id']} (apply=False)"]
        }

    root = Path(state["root"])
    result = await verify_bpftime_probe(root)
    execution = dict(state.get("execution") or {})
    execution["bpftime_probe"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Bpftime-probe {selected['id']} across {result.get('chunk_count')} "
                f"concurrent checks: ok={result.get('ok')}"
            )
        ],
    }


async def usdt_jit_probe_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan INSTRUMENT-603 USDT inject / GC-stability checks asynchronously.

    Apply-mode verification concurrently awaits decoder USDT NOP injection,
    GC-stability attach suites, and the daemon MCP attach_usdt_probes e2e
    test without blocking the LangGraph event loop. No-ops for other tickets
    / dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in USDT_JIT_PROBE_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [f"Skipped USDT JIT probe verification for {selected['id']} (apply=False)"]
        }

    root = Path(state["root"])
    result = await verify_usdt_jit_probe(root)
    execution = dict(state.get("execution") or {})
    execution["usdt_jit_probe"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"USDT-JIT-probe {selected['id']} across {result.get('chunk_count')} "
                f"concurrent checks: ok={result.get('ok')}"
            )
        ],
    }


async def object_staleness_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan INSTRUMENT-602 object-staleness / exception-path checks asynchronously.

    Apply-mode verification concurrently awaits the leak-fixture suite,
    exception-path unit tests, and the daemon MCP trace_object_staleness e2e
    test without blocking the LangGraph event loop. No-ops for other tickets
    / dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in OBJECT_STALENESS_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                f"Skipped object-staleness verification for {selected['id']} (apply=False)"
            ]
        }

    root = Path(state["root"])
    result = await verify_object_staleness(root)
    execution = dict(state.get("execution") or {})
    execution["object_staleness"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Object-staleness {selected['id']} across {result.get('chunk_count')} "
                f"concurrent checks: ok={result.get('ok')}"
            )
        ],
    }


async def ring_buffer_telemetry_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan INSTRUMENT-604 lock-free ring-buffer telemetry checks asynchronously.

    Apply-mode verification concurrently awaits the 100k leaks/sec stress
    test, Stage4/staleness wiring suite, and the daemon MCP
    drain_probe_telemetry e2e without blocking the LangGraph event loop.
    No-ops for other tickets / dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in RING_BUFFER_TELEMETRY_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                f"Skipped ring-buffer telemetry verification for {selected['id']} (apply=False)"
            ]
        }

    root = Path(state["root"])
    result = await verify_ring_buffer_telemetry(root)
    execution = dict(state.get("execution") or {})
    execution["ring_buffer_telemetry"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Ring-buffer-telemetry {selected['id']} across {result.get('chunk_count')} "
                f"concurrent checks: ok={result.get('ok')}"
            )
        ],
    }


async def otel_profiling_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan OBS-1301 OpenTelemetry / performance-profiling checks asynchronously.

    Apply-mode verification concurrently awaits the parse-and-patch JSON span
    parent/child e2e plus the CLI suite without blocking the LangGraph event
    loop. No-ops for other tickets / dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in OTEL_PROFILING_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                f"Skipped OpenTelemetry profiling verification for {selected['id']} (apply=False)"
            ]
        }

    root = Path(state["root"])
    result = await verify_otel_profiling(root)
    execution = dict(state.get("execution") or {})
    execution["otel_profiling"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"OTel-profiling {selected['id']} across {result.get('chunk_count')} "
                f"concurrent checks: ok={result.get('ok')}"
            )
        ],
    }


async def sast_scan_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan CI-1003 incremental AST differential SAST checks asynchronously.

    Apply-mode verification concurrently awaits the unsafe string-execution
    SARIF fixture plus the symbotree-sast suite without blocking the
    LangGraph event loop. No-ops for other tickets / dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in SAST_SCAN_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                f"Skipped differential SAST verification for {selected['id']} (apply=False)"
            ]
        }

    root = Path(state["root"])
    result = await verify_sast_scan(root)
    execution = dict(state.get("execution") or {})
    execution["sast_scan"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"SAST-scan {selected['id']} across {result.get('chunk_count')} "
                f"concurrent checks: ok={result.get('ok')}"
            )
        ],
    }


async def supply_chain_audit_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan SECURITY-801 supply-chain zero-trust audit checks asynchronously.

    Apply-mode verification concurrently awaits malicious-blocked +
    benign-admitted dependency fixtures plus the supply_chain_audit suite
    without blocking the LangGraph event loop. No-ops for other tickets /
    dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in SUPPLY_CHAIN_AUDIT_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                f"Skipped supply-chain audit verification for {selected['id']} (apply=False)"
            ]
        }

    root = Path(state["root"])
    result = await verify_supply_chain_audit(root)
    execution = dict(state.get("execution") or {})
    execution["supply_chain_audit"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Supply-chain-audit {selected['id']} across {result.get('chunk_count')} "
                f"concurrent checks: ok={result.get('ok')}"
            )
        ],
    }


async def vuln_patch_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan SECURITY-802 surgical vulnerability-patch checks asynchronously.

    Apply-mode verification concurrently awaits SQL-injection + buffer
    overflow fixture patches plus the vuln_patch suite without blocking the
    LangGraph event loop. No-ops for other tickets / dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in VULN_PATCH_TICKETS:
        return {}
    if not state.get("apply"):
        return {"messages": [f"Skipped vuln-patch verification for {selected['id']} (apply=False)"]}

    root = Path(state["root"])
    result = await verify_vuln_patch(root)
    execution = dict(state.get("execution") or {})
    execution["vuln_patch"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Vuln-patch {selected['id']} across {result.get('chunk_count')} "
                f"concurrent checks: ok={result.get('ok')}"
            )
        ],
    }


async def quant_translate_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan QUANT-901 Python→C++ translation checks asynchronously.

    Apply-mode verification concurrently awaits MA-crossover + Black-Scholes
    fixture translations plus the symbotree-quant suite without blocking the
    LangGraph event loop. No-ops for other tickets / dry runs.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in QUANT_TRANSLATE_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [f"Skipped quant-translate verification for {selected['id']} (apply=False)"]
        }

    root = Path(state["root"])
    result = await verify_quant_translate(root)
    execution = dict(state.get("execution") or {})
    execution["quant_translate"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Quant-translate {selected['id']} across {result.get('chunk_count')} "
                f"concurrent checks: ok={result.get('ok')}"
            )
        ],
    }


async def quant_module_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan QUANT-902 execution-module compile/benchmark checks asynchronously.

    Apply-mode verification concurrently awaits MA-crossover ≥10× latency
    bench, Black-Scholes module emission, and the symbotree-quant
    execution_module suite without blocking the LangGraph event loop.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in QUANT_MODULE_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [f"Skipped quant-module verification for {selected['id']} (apply=False)"]
        }

    root = Path(state["root"])
    result = await verify_quant_module(root)
    execution = dict(state.get("execution") or {})
    execution["quant_module"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Quant-module {selected['id']} across {result.get('chunk_count')} "
                f"concurrent checks: ok={result.get('ok')}"
            )
        ],
    }


async def quant_risk_gate_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan QUANT-903 Z3 structural risk-gate accept/reject checks asynchronously.

    Apply-mode verification concurrently awaits sound SMT admission, an
    exception-branch risk-bypass reject (exit 2 / module blocked), and the
    symbotree-quant risk_gate suite without blocking the LangGraph event loop.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in QUANT_RISK_GATE_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [f"Skipped quant-risk-gate verification for {selected['id']} (apply=False)"]
        }

    root = Path(state["root"])
    result = await verify_quant_risk_gate(root)
    execution = dict(state.get("execution") or {})
    execution["quant_risk_gate"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Quant-risk-gate {selected['id']} across {result.get('chunk_count')} "
                f"concurrent checks: ok={result.get('ok')}"
            )
        ],
    }


async def quant_latency_profile_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan QUANT-904 eBPF latency-profiling checks asynchronously.

    Apply-mode verification concurrently awaits CLI `--latency-profile`
    H_node correlation, the symbotree-quant latency_profile suite, and the
    high-frequency simulation fixture without blocking the LangGraph event
    loop.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in QUANT_LATENCY_PROFILE_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                f"Skipped quant-latency-profile verification for {selected['id']} (apply=False)"
            ]
        }

    root = Path(state["root"])
    result = await verify_quant_latency_profile(root)
    execution = dict(state.get("execution") or {})
    execution["quant_latency_profile"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Quant-latency-profile {selected['id']} across {result.get('chunk_count')} "
                f"concurrent checks: ok={result.get('ok')}"
            )
        ],
    }


async def host_parse_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan BOOTSTRAP-701 Stage 1 host-parse checks asynchronously.

    Apply-mode verification concurrently awaits CLI `host-parse --parity`,
    the symbotree-bootstrap host_parse suite, and scripts/host_parse_parity.sh
    without blocking the LangGraph event loop.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in HOST_PARSE_TICKETS:
        return {}
    if not state.get("apply"):
        return {"messages": [f"Skipped host-parse verification for {selected['id']} (apply=False)"]}

    root = Path(state["root"])
    result = await verify_host_parse(root)
    execution = dict(state.get("execution") or {})
    execution["host_parse"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Host-parse {selected['id']} across {result.get('chunk_count')} "
                f"concurrent checks: ok={result.get('ok')}"
            )
        ],
    }


async def self_optimize_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan BOOTSTRAP-702 Stage 2 PGO/Pareto/shadow checks asynchronously.

    Apply-mode verification concurrently awaits CLI `self-optimize`, the
    symbotree-bootstrap self_optimize suite, and the inefficient-sort fixture
    without blocking the LangGraph event loop.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in SELF_OPTIMIZE_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [f"Skipped self-optimize verification for {selected['id']} (apply=False)"]
        }

    root = Path(state["root"])
    result = await verify_self_optimize(root)
    execution = dict(state.get("execution") or {})
    execution["self_optimize"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Self-optimize {selected['id']} across {result.get('chunk_count')} "
                f"concurrent checks: ok={result.get('ok')} "
                f"improvement={result.get('improvement_ratio')}"
            )
        ],
    }


async def self_host_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan BOOTSTRAP-703 Stage 3 full self-hosting checks asynchronously.

    Apply-mode verification concurrently awaits CLI `self-host`, the
    symbotree-bootstrap self_host suite, and the multipass fixture without
    blocking the LangGraph event loop.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in SELF_HOST_TICKETS:
        return {}
    if not state.get("apply"):
        return {"messages": [f"Skipped self-host verification for {selected['id']} (apply=False)"]}

    root = Path(state["root"])
    result = await verify_self_host(root)
    execution = dict(state.get("execution") or {})
    execution["self_host"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Self-host {selected['id']} across {result.get('chunk_count')} "
                f"concurrent checks: ok={result.get('ok')} "
                f"host_independent={result.get('host_independent')}"
            )
        ],
    }


async def release_artifacts_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan CI-1004 release-build / checksum / image-tag checks asynchronously.

    Apply-mode verification concurrently awaits workflow schema, packaging
    dry-run (`scripts/validate_release_pipeline.sh` with TAG=v0.0.1-rc1), and
    Dockerfile/GHCR tag wiring without blocking the LangGraph event loop.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in RELEASE_ARTIFACTS_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                f"Skipped release-artifacts verification for {selected['id']} (apply=False)"
            ]
        }

    root = Path(state["root"])
    result = await verify_release_artifacts(root)
    execution = dict(state.get("execution") or {})
    execution["release_artifacts"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Release artifacts {selected['id']} across {result.get('chunk_count')} "
                f"concurrent checks: ok={result.get('ok')} "
                f"structural_ok={result.get('structural_ok')} "
                f"tag={result.get('test_tag')}"
            )
        ],
    }


async def soak_runtime_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan AUTONOMY-1501 soak-deploy / smoke checks asynchronously.

    Apply-mode verification concurrently awaits soak workflow schema,
    `scripts/validate_soak_pipeline.sh` invariants, and a short crash-inject
    soak smoke without blocking the LangGraph event loop. Full 5-hour soaks
    remain in `.github/workflows/soak-deploy.yml`.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in SOAK_RUNTIME_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [f"Skipped soak-runtime verification for {selected['id']} (apply=False)"]
        }

    root = Path(state["root"])
    result = await verify_soak_runtime(root)
    execution = dict(state.get("execution") or {})
    execution["soak_runtime"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Soak runtime {selected['id']} across {result.get('chunk_count')} "
                f"concurrent checks: ok={result.get('ok')} "
                f"structural_ok={result.get('structural_ok')} "
                f"default_minutes={result.get('default_soak_minutes')}"
            )
        ],
    }


async def remote_mcp_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan AUTONOMY-1502 remote MCP/API gateway checks asynchronously.

    Apply-mode verification starts `symbotreed --listen` with the autonomy
    allowlist and fans auth-failure / tools-list / query+scan / Cursor-config
    checks without blocking the LangGraph event loop.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in REMOTE_MCP_TICKETS:
        return {}
    if not state.get("apply"):
        return {"messages": [f"Skipped remote MCP verification for {selected['id']} (apply=False)"]}

    root = Path(state["root"])
    result = await verify_remote_mcp(root)
    execution = dict(state.get("execution") or {})
    execution["remote_mcp"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Remote MCP {selected['id']} across {result.get('chunk_count')} "
                f"concurrent checks: ok={result.get('ok')} "
                f"listen={result.get('listen')} "
                f"allowlist={result.get('allowlist')}"
            )
        ],
    }


async def local_ci_validate_node(state: OrchestratorState) -> dict[str, Any]:
    """CIOPS-2700 local CI validation chunks (noop for other tickets)."""
    selected = state.get("selected")
    if not selected or selected["id"] not in LOCAL_CI_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                f"Skipped local CI verification for {selected['id']} (apply=False)"
            ]
        }

    root = Path(state["root"])
    result = await verify_local_ci(root, ticket_id=selected["id"])
    execution = dict(state.get("execution") or {})
    execution["local_ci"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Local CI {selected['id']} across {result.get('chunk_count')} "
                f"chunks: ok={result.get('ok')}"
            )
        ],
    }


async def mcpops_validate_node(state: OrchestratorState) -> dict[str, Any]:
    """MCPOPS-3000 MCP-native loop validation chunks (noop for other tickets)."""
    selected = state.get("selected")
    if not selected or selected["id"] not in MCPOPS_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                f"Skipped MCPOPS verification for {selected['id']} (apply=False)"
            ]
        }

    root = Path(state["root"])
    result = await verify_mcpops(root, ticket_id=selected["id"])
    execution = dict(state.get("execution") or {})
    execution["mcpops"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"MCPOPS {selected['id']} across {result.get('chunk_count')} "
                f"chunks: ok={result.get('ok')}"
            )
        ],
    }


async def livebpf_validate_node(state: OrchestratorState) -> dict[str, Any]:
    """TINF-3100 live-bpftime evidence chunks (noop for other tickets)."""
    selected = state.get("selected")
    if not selected or selected["id"] not in LIVEBPF_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                f"Skipped livebpf verification for {selected['id']} (apply=False)"
            ]
        }

    root = Path(state["root"])
    result = await verify_livebpf(root, ticket_id=selected["id"])
    execution = dict(state.get("execution") or {})
    execution["livebpf"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Livebpf {selected['id']} across {result.get('chunk_count')} "
                f"chunks: ok={result.get('ok')}"
            )
        ],
    }


async def warm_sticky_validate_node(state: OrchestratorState) -> dict[str, Any]:
    """TINF-3200 warm sticky host gate chunks (noop for other tickets)."""
    selected = state.get("selected")
    if not selected or selected["id"] not in WARM_STICKY_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                f"Skipped warm-sticky verification for {selected['id']} (apply=False)"
            ]
        }

    root = Path(state["root"])
    result = await verify_warm_sticky(root, ticket_id=selected["id"])
    execution = dict(state.get("execution") or {})
    execution["warm_sticky"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Warm-sticky {selected['id']} across {result.get('chunk_count')} "
                f"chunks: ok={result.get('ok')}"
            )
        ],
    }


async def fs_identity_validate_node(state: OrchestratorState) -> dict[str, Any]:
    """CLOUD-1607 FS identity / E4 gate chunks (noop for other tickets)."""
    selected = state.get("selected")
    if not selected or selected["id"] not in FS_IDENTITY_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                f"Skipped fs-identity verification for {selected['id']} (apply=False)"
            ]
        }

    root = Path(state["root"])
    result = await verify_fs_identity(root, ticket_id=selected["id"])
    execution = dict(state.get("execution") or {})
    execution["fs_identity"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"FS identity {selected['id']} across {result.get('chunk_count')} "
                f"chunks: ok={result.get('ok')}"
            )
        ],
    }


async def world_validate_node(state: OrchestratorState) -> dict[str, Any]:
    """WORLD-3300 living-field gate / clinic evidence chunks (noop for other tickets)."""
    selected = state.get("selected")
    if not selected or selected["id"] not in WORLD_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                f"Skipped world verification for {selected['id']} (apply=False)"
            ]
        }

    root = Path(state["root"])
    result = await verify_world(root, ticket_id=selected["id"])
    execution = dict(state.get("execution") or {})
    execution["world"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"World {selected['id']} across {result.get('chunk_count')} "
                f"chunks: ok={result.get('ok')}"
            )
        ],
    }


async def platopt_validate_node(state: OrchestratorState) -> dict[str, Any]:
    """PLATOPT-3200 cadence / catalog evidence chunks (noop for other tickets)."""
    selected = state.get("selected")
    if not selected or selected["id"] not in PLATOPT_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                f"Skipped platopt verification for {selected['id']} (apply=False)"
            ]
        }

    root = Path(state["root"])
    result = await verify_platopt(root, ticket_id=selected["id"])
    execution = dict(state.get("execution") or {})
    execution["platopt"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Platopt {selected['id']} across {result.get('chunk_count')} "
                f"chunks: ok={result.get('ok')}"
            )
        ],
    }


async def architect_inventory_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan AUTONOMY-1503 architect capability inventory asynchronously.

    Apply-mode verification fans crate-coverage / host-parse inventory /
    ASG / SAST / benchmark analysis without blocking the LangGraph event
    loop. Analysis only — no source mutation.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in ARCHITECT_INVENTORY_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                (f"Skipped architect-inventory verification for {selected['id']} (apply=False)")
            ]
        }

    root = Path(state["root"])
    result = await verify_architect_inventory(root)
    execution = dict(state.get("execution") or {})
    execution["architect_inventory"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Architect inventory {selected['id']} across "
                f"{result.get('chunk_count')} concurrent checks: "
                f"ok={result.get('ok')} "
                f"components={result.get('component_count')} "
                f"findings={result.get('finding_count')} "
                f"h_node_linked={result.get('h_node_linked_findings')}"
            )
        ],
    }


async def heal_queue_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan AUTONOMY-1504 self-heal queue ingest/query asynchronously.

    Apply-mode verification fans known-bug inject / synthetic soak-CI ingest /
    benign dedupe / MCP list_heal_queue without blocking the LangGraph event
    loop. Discovery only — no surgical heal (AUTONOMY-1505).
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in HEAL_QUEUE_TICKETS:
        return {}
    if not state.get("apply"):
        return {"messages": [f"Skipped heal-queue verification for {selected['id']} (apply=False)"]}

    root = Path(state["root"])
    result = await verify_heal_queue(root)
    execution = dict(state.get("execution") or {})
    execution["heal_queue"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Heal queue {selected['id']} across "
                f"{result.get('chunk_count')} concurrent checks: "
                f"ok={result.get('ok')} "
                f"items={result.get('item_count')} "
                f"bug_component={result.get('bug_component')}"
            )
        ],
    }


async def self_heal_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan AUTONOMY-1505 surgical self-heal / optimize asynchronously.

    Apply-mode verification fans poisoned-bug Shadow Graph surgery / micro-opt
    (measurable improvement or H_current=H_cached halt) / Stage-4 O(1) rollback
    without blocking the LangGraph event loop. Never mutates main without gates.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in SELF_HEAL_TICKETS:
        return {}
    if not state.get("apply"):
        return {"messages": [f"Skipped self-heal verification for {selected['id']} (apply=False)"]}

    root = Path(state["root"])
    result = await verify_self_heal(root)
    execution = dict(state.get("execution") or {})
    execution["self_heal"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Self-heal {selected['id']} across "
                f"{result.get('chunk_count')} concurrent checks: "
                f"ok={result.get('ok')} "
                f"healed={result.get('healed')} "
                f"optimized={result.get('optimized')} "
                f"rolled_back={result.get('rolled_back')}"
            )
        ],
    }


async def closed_loop_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan AUTONOMY-1506 closed-loop promote asynchronously.

    Apply-mode verification fans CI gate surface / dry-run plan / apply sandbox
    PR artifacts / regression rollback without blocking the LangGraph event
    loop. Never force-pushes main; durable sources stay untouched.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in CLOSED_LOOP_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [f"Skipped closed-loop verification for {selected['id']} (apply=False)"]
        }

    root = Path(state["root"])
    result = await verify_closed_loop(root)
    execution = dict(state.get("execution") or {})
    execution["closed_loop"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Closed-loop {selected['id']} across "
                f"{result.get('chunk_count')} concurrent checks: "
                f"ok={result.get('ok')} "
                f"main_untouched={result.get('main_untouched')} "
                f"force_push_main={result.get('force_push_main')}"
            )
        ],
    }


async def hosted_mcp_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan CLOUD-1601 hosted MCP ADR structural checks asynchronously.

    Apply-mode verification fans ADR presence / required sections / secret
    hygiene / epic-brief checks without blocking the LangGraph event loop.
    Docs-only — no registry login or Cloud Run deploy.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in HOSTED_MCP_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [f"Skipped hosted MCP ADR verification for {selected['id']} (apply=False)"]
        }

    root = Path(state["root"])
    result = await verify_hosted_mcp(root)
    execution = dict(state.get("execution") or {})
    execution["hosted_mcp"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Hosted MCP ADR {selected['id']} across "
                f"{result.get('chunk_count')} concurrent checks: "
                f"ok={result.get('ok')} "
                f"adr={result.get('adr_path')} "
                f"ghcr_primary={result.get('ghcr_primary')}"
            )
        ],
    }


async def multi_registry_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan CLOUD-1602 multi-registry Hub mirror dry-run checks asynchronously.

    Apply-mode verification fans workflow Hub schema / tag names / secret
    hygiene / docs presence without blocking the LangGraph event loop.
    Never requires Hub credentials and never publishes.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in MULTI_REGISTRY_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [f"Skipped multi-registry verification for {selected['id']} (apply=False)"]
        }

    root = Path(state["root"])
    result = await verify_multi_registry(root)
    execution = dict(state.get("execution") or {})
    execution["multi_registry"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Multi-registry {selected['id']} across "
                f"{result.get('chunk_count')} concurrent checks: "
                f"ok={result.get('ok')} "
                f"ghcr_primary={result.get('ghcr_primary')} "
                f"hub_image={result.get('hub_image')}"
            )
        ],
    }


async def cloud_run_service_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan CLOUD-1603 Cloud Run MCP service packaging checks asynchronously.

    Apply-mode verification fans entrypoint/$PORT/health wiring, gcloud +
    Terraform free-tier skeleton knobs, docs presence, and secret hygiene
    without blocking the LangGraph event loop. Never requires GCP credentials
    and never deploys.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in CLOUD_RUN_SERVICE_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                f"Skipped Cloud Run service verification for {selected['id']} (apply=False)"
            ]
        }

    root = Path(state["root"])
    result = await verify_cloud_run_service(root)
    execution = dict(state.get("execution") or {})
    execution["cloud_run_service"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Cloud Run service {selected['id']} across "
                f"{result.get('chunk_count')} concurrent checks: "
                f"ok={result.get('ok')} "
                f"entrypoint={result.get('entrypoint')} "
                f"region={result.get('region_default')}"
            )
        ],
    }


async def secrets_edge_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan CLOUD-1604 Secret Manager + autonomy-edge checks asynchronously.

    Apply-mode verification fans autonomy-edge preset / mutator denylist,
    Secret Manager wiring in gcloud+Terraform, rotation runbook docs, and
    secret hygiene without blocking the LangGraph event loop. Never requires
    GCP credentials and never reads secret values.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in SECRETS_EDGE_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [f"Skipped secrets/edge verification for {selected['id']} (apply=False)"]
        }

    root = Path(state["root"])
    result = await verify_secrets_edge(root)
    execution = dict(state.get("execution") or {})
    execution["secrets_edge"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Secrets/edge {selected['id']} across "
                f"{result.get('chunk_count')} concurrent checks: "
                f"ok={result.get('ok')} "
                f"allowlist={result.get('allowlist')} "
                f"secret_id={result.get('secret_id')}"
            )
        ],
    }


async def cursor_https_pack_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan CLOUD-1605 Cursor HTTPS MCP pack checks asynchronously.

    Apply-mode verification fans HTTPS example config presence, bridge
    TLS + 401 vs cold-start retry markers, docs/secret hygiene, and the
    offline validate/smoke script without blocking the LangGraph event
    loop. Never requires GCP credentials or a live Cloud Run URL.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in CURSOR_HTTPS_PACK_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                f"Skipped Cursor HTTPS pack verification for {selected['id']} (apply=False)"
            ]
        }

    root = Path(state["root"])
    result = await verify_cursor_https_pack(root)
    execution = dict(state.get("execution") or {})
    execution["cursor_https_pack"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Cursor HTTPS pack {selected['id']} across "
                f"{result.get('chunk_count')} concurrent checks: "
                f"ok={result.get('ok')} "
                f"bridge_tls={result.get('bridge_tls')} "
                f"live_url={result.get('requires_live_cloud_run')}"
            )
        ],
    }


async def live_dress_rehearsal_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan CLOUD-1606 live dress rehearsal / free-tier ops checks asynchronously.

    Apply-mode verification fans ops runbook markers (cold-start, free-tier
    headroom, disable/rollback), smoke script contract, Dockerfile fixture,
    and the offline validate/--dry-run mock without blocking the LangGraph
    event loop. Never requires GCP credentials or a live Cloud Run URL.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in LIVE_DRESS_REHEARSAL_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                f"Skipped live dress rehearsal verification for {selected['id']} (apply=False)"
            ]
        }

    root = Path(state["root"])
    result = await verify_live_dress_rehearsal(root)
    execution = dict(state.get("execution") or {})
    execution["live_dress_rehearsal"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Live dress rehearsal {selected['id']} across "
                f"{result.get('chunk_count')} concurrent checks: "
                f"ok={result.get('ok')} "
                f"short_smoke={result.get('short_hosted_smoke')} "
                f"replaces_soak={result.get('replaces_autonomy_1501_soak')}"
            )
        ],
    }


async def private_mcp_plane_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan SELFOPT-1701 private Cursor MCP control plane checks asynchronously.

    Apply-mode verification fans private-plane runbook markers (edge vs
    private, Cursor Web stdio split-args, gated all), allowlist autonomy vs
    autonomy-edge contract, and the offline validate/--dry-run mock without
    blocking the LangGraph event loop. Never requires a live private host
    and never widens public Cloud Run.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in PRIVATE_MCP_PLANE_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                f"Skipped private MCP plane verification for {selected['id']} (apply=False)"
            ]
        }

    root = Path(state["root"])
    result = await verify_private_mcp_plane(root)
    execution = dict(state.get("execution") or {})
    execution["private_mcp_plane"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Private MCP plane {selected['id']} across "
                f"{result.get('chunk_count')} concurrent checks: "
                f"ok={result.get('ok')} "
                f"private={result.get('private_plane')} "
                f"edge={result.get('public_edge_allow_tools')} "
                f"widens_edge={result.get('widens_public_cloud_run')}"
            )
        ],
    }


async def source_mount_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan SELFOPT-1702 platform source mount checks asynchronously.

    Apply-mode verification fans mount runbook markers (GCE/local/soak),
    heal/bootstrap/crate path contracts, Dockerfile slim-edge invariants,
    and the offline validate/--dry-run mock without blocking the LangGraph
    event loop. Never requires a live private host and never bloats public
    Cloud Run with the full tree.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in SOURCE_MOUNT_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                f"Skipped source mount verification for {selected['id']} (apply=False)"
            ]
        }

    root = Path(state["root"])
    result = await verify_source_mount(root)
    execution = dict(state.get("execution") or {})
    execution["source_mount"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Source mount {selected['id']} across "
                f"{result.get('chunk_count')} concurrent checks: "
                f"ok={result.get('ok')} "
                f"mount={result.get('source_mount')} "
                f"edge={result.get('public_edge_allow_tools')} "
                f"full_tree_edge={result.get('ships_full_tree_on_public_cloud_run')}"
            )
        ],
    }


async def mcp_gap_bridge_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan SELFOPT-1703 MCP gap bridge checks asynchronously.

    Apply-mode verification fans playbook docs (CLI contracts + MCP
    closed-loop alongside), minimal MCP catalog / CLI source contracts,
    autonomy-edge + Z3/BMC/decoder gate markers, and the offline
    validate/--dry-run mock without blocking the LangGraph event loop.
    Never requires a live private host and never widens public Cloud Run.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in MCP_GAP_BRIDGE_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                f"Skipped MCP gap bridge verification for {selected['id']} (apply=False)"
            ]
        }

    root = Path(state["root"])
    result = await verify_mcp_gap_bridge(root)
    execution = dict(state.get("execution") or {})
    execution["mcp_gap_bridge"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"MCP gap bridge {selected['id']} across "
                f"{result.get('chunk_count')} concurrent checks: "
                f"ok={result.get('ok')} "
                f"bridge={result.get('bridge_mode')} "
                f"surface={result.get('mcp_surface_growth')} "
                f"edge={result.get('public_edge_allow_tools')} "
                f"widens_edge={result.get('widens_public_cloud_run')}"
            )
        ],
    }


async def full_heal_iteration_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan SELFOPT-1704 one full Cursor self-heal iteration checks asynchronously.

    Apply-mode verification fans iteration docs / agent prompt pack, sandbox
    + promote-status + durable-fixture contracts, autonomy-edge /
    never-force-push-main markers, and the offline validate/--dry-run mock
    without blocking the LangGraph event loop. Never requires a live private
    host and never widens public Cloud Run.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in FULL_HEAL_ITERATION_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                f"Skipped full heal iteration verification for {selected['id']} (apply=False)"
            ]
        }

    root = Path(state["root"])
    result = await verify_full_heal_iteration(root)
    execution = dict(state.get("execution") or {})
    execution["full_heal_iteration"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Full heal iteration {selected['id']} across "
                f"{result.get('chunk_count')} concurrent checks: "
                f"ok={result.get('ok')} "
                f"mode={result.get('iteration_mode')} "
                f"sandbox={result.get('sandbox_dir')} "
                f"main_untouched={result.get('main_untouched_required')} "
                f"edge={result.get('public_edge_allow_tools')} "
                f"widens_edge={result.get('widens_public_cloud_run')}"
            )
        ],
    }


async def gate_evidence_promote_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan SELFOPT-1705 gate evidence & promote discipline checks asynchronously.

    Apply-mode verification fans gate-evidence docs / agent prompt pack, CI
    workflow + OVERSEER-hook + rollback contracts, autonomy-edge /
    never-force-push-main markers, and the offline validate/--dry-run mock
    without blocking the LangGraph event loop. Never requires a live private
    host and never widens public Cloud Run.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in GATE_EVIDENCE_PROMOTE_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                f"Skipped gate evidence promote verification for {selected['id']} (apply=False)"
            ]
        }

    root = Path(state["root"])
    result = await verify_gate_evidence_promote(root)
    execution = dict(state.get("execution") or {})
    execution["gate_evidence_promote"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"Gate evidence promote {selected['id']} across "
                f"{result.get('chunk_count')} concurrent checks: "
                f"ok={result.get('ok')} "
                f"mode={result.get('discipline_mode')} "
                f"gates={result.get('required_ci_gates')} "
                f"main_untouched={result.get('main_untouched_required')} "
                f"edge={result.get('public_edge_allow_tools')} "
                f"widens_edge={result.get('widens_public_cloud_run')}"
            )
        ],
    }


async def rc3_cut_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan SELFOPT-1706 rc3 cut / catalog-closure checks asynchronously.

    Apply-mode verification fans rc3 cut docs / agent prompt pack, release.yml
    + package-validate + lineage contracts, catalog-closure (no pending
    SELFOPT) + autonomy-edge redeploy notes, and the offline validate/--dry-run
    mock without blocking the LangGraph event loop. Never requires a live tag
    push or private host and never widens public Cloud Run.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in RC3_CUT_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                f"Skipped rc3 cut verification for {selected['id']} (apply=False)"
            ]
        }

    root = Path(state["root"])
    result = await verify_rc3_cut(root)
    execution = dict(state.get("execution") or {})
    execution["rc3_cut"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"RC3 cut {selected['id']} across "
                f"{result.get('chunk_count')} concurrent checks: "
                f"ok={result.get('ok')} "
                f"mode={result.get('cut_mode')} "
                f"tag={result.get('release_tag')} "
                f"edge={result.get('public_edge_allow_tools')} "
                f"epic={result.get('catalog_epic_complete')} "
                f"next_open={result.get('catalog_next_open')} "
                f"widens_edge={result.get('widens_public_cloud_run')}"
            )
        ],
    }


async def pack_context_validate_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan CTXPACK-1801/1803/1901/2001 `pack_context` checks asynchronously.

    Apply-mode verification fans tool-catalog contract, dispatch-point
    budget-clamp, CTXPACK-1803 edit-mode resolution (ambiguity refusal,
    `node_id` disambiguation, echoed identity, rules/prompt-pack
    follow-through), CTXPACK-1901 TypeScript/TSX language coverage (variants,
    grammars, classified kinds, anchored type contracts, corpus fixtures, and
    the frozen 10-fixture STREAM-304 suite), CTXPACK-2001 multi-client delivery
    (generated `instructions` + memory-file channels, per-client config shapes,
    every channel billed, no secret in any snippet), secret-hygiene, and public
    Cloud Run edge-invariant checks concurrently without blocking the event loop.
    No check requires a live `symbotreed` process, a private host, or GPU/model
    weights.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in PACK_CONTEXT_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                f"Skipped pack_context verification for {selected['id']} (apply=False)"
            ]
        }

    root = Path(state["root"])
    result = await verify_pack_context(root)
    execution = dict(state.get("execution") or {})
    execution["pack_context"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"pack_context {selected['id']} across "
                f"{result.get('chunk_count')} concurrent checks: "
                f"ok={result.get('ok')} "
                f"tool={result.get('tool_name')} "
                f"edit_mode={result.get('edit_mode_resolution_ok')} "
                f"language_coverage={result.get('language_coverage_ok')} "
                f"edge={result.get('public_edge_allow_tools')} "
                f"widens_edge={result.get('widens_public_cloud_run')} "
                f"epic_complete={result.get('catalog_epic_complete')} "
                f"next_open={result.get('catalog_next_open')}"
            )
        ],
    }


async def session_accounting_validate_node(state: OrchestratorState) -> dict[str, Any]:
    """Fan CTXPACK-1802/1902 session-accounting checks asynchronously.

    Apply-mode verification fans the Cursor config contract, the agent rules +
    prompt pack contract, the session metrics of the committed accounting
    report — including the CTXPACK-1902 measured economics (first-turn premium,
    break-even turn, the losing one-turn/one-file arm, the first-call raw-token
    threshold) and the rules/prompt-pack follow-through that carries them to a
    client — secret hygiene, and the public Cloud Run edge invariants plus
    catalog closure concurrently. Every check reads committed artifacts, so it
    never requires a live `symbotreed`, a private host, or a GPU.
    """
    selected = state.get("selected")
    if not selected or selected["id"] not in SESSION_ACCOUNTING_TICKETS:
        return {}
    if not state.get("apply"):
        return {
            "messages": [
                f"Skipped session accounting verification for {selected['id']} (apply=False)"
            ]
        }

    root = Path(state["root"])
    result = await verify_session_accounting(root)
    execution = dict(state.get("execution") or {})
    execution["session_accounting"] = result
    skipped = bool(result.get("skipped"))
    if not (skipped or result.get("ok")):
        execution["ok"] = False
    return {
        "execution": execution,
        "messages": [
            (
                f"session accounting {selected['id']} across "
                f"{result.get('chunk_count')} concurrent checks: "
                f"ok={result.get('ok')} "
                f"session_reduction={result.get('session_reduction_ratio')} "
                f"target={result.get('session_target')} "
                f"break_even_turn={result.get('break_even_turn')} "
                f"first_turn_premium={result.get('first_turn_premium_tokens')} "
                f"short_session={result.get('short_session_reduction_ratio')} "
                f"edge={result.get('public_edge_allow_tools')} "
                f"widens_edge={result.get('widens_public_cloud_run')} "
                f"epic={result.get('catalog_epic')} "
                f"epic_complete={result.get('catalog_epic_complete')} "
                f"next_open={result.get('catalog_next_open')}"
            )
        ],
    }


def verify_node(state: OrchestratorState) -> dict[str, Any]:
    execution = state.get("execution") or {}
    selected = state.get("selected") or {}
    ok = bool(execution.get("ok"))
    msg = f"Verified {selected.get('id', '?')}: {'PASS' if ok else 'NEEDS_WORK'}"
    # Loop control: single-ticket runs finish here; multi-ticket continues via router.
    return {"messages": [msg], "done": True}


async def catalog_closure_node(state: OrchestratorState) -> dict[str, Any]:
    """EPIC-000 catalog closure: verify empty catalog + invariant spot-checks.

    Routed when ``select_next`` finds no open ticket. Dry-run confirms
    ``next_open() is None`` and EPIC-000 order/path invariants; apply-mode
    additionally fans a representative async dispatch-node smoke batch
    (CI-1004 schema + SETUP-004 bpftime_env) without blocking the event loop.
    """
    root = Path(state.get("root") or repo_root_from())
    apply = bool(state.get("apply"))
    result = await verify_catalog_closure(root, apply=apply)
    execution = dict(state.get("execution") or {})
    execution["catalog_closure"] = result
    execution["ok"] = bool(result.get("ok"))
    execution["mode"] = "apply" if apply else "dry-run"
    return {
        "execution": execution,
        "done": True,
        "messages": [
            (
                f"Catalog closure: ok={result.get('ok')} "
                f"closed={result.get('closed')} "
                f"tickets={result.get('epic_ticket_count')} "
                f"apply={apply}"
            )
        ],
    }


def route_after_select(
    state: OrchestratorState,
) -> Literal["plan_ticket", "catalog_closure"]:
    if state.get("done") or not state.get("selected"):
        return "catalog_closure"
    return "plan_ticket"


def build_orchestrator_graph():
    graph = StateGraph(OrchestratorState)
    graph.add_node("load_catalog", load_catalog_node)
    graph.add_node("select_next", select_next_node)
    graph.add_node("plan_ticket", plan_node)
    graph.add_node("execute_ticket", execute_node)
    graph.add_node("bpftime_env", bpftime_env_node)
    graph.add_node("dispatch_parse", dispatch_parse_node)
    graph.add_node("differential_scan", differential_scan_node)
    graph.add_node("leak_audit", leak_audit_node)
    graph.add_node("mvcc_stress", mvcc_stress_node)
    graph.add_node("asg_map", asg_map_node)
    graph.add_node("symbol_stream", symbol_stream_node)
    graph.add_node("rank_stream", rank_stream_node)
    graph.add_node("anchor_stream", anchor_stream_node)
    graph.add_node("benchmark_stream", benchmark_stream_node)
    graph.add_node("intent_route", intent_route_node)
    graph.add_node("smt_gatekeep", smt_gatekeep_node)
    graph.add_node("bmc_budget", bmc_budget_node)
    graph.add_node("constrained_decode", constrained_decode_node)
    graph.add_node("ast_surgery", ast_surgery_node)
    graph.add_node("fidelity_surgery", fidelity_surgery_node)
    graph.add_node("dag_lock", dag_lock_node)
    graph.add_node("ast_rollback", ast_rollback_node)
    graph.add_node("cli_framework", cli_framework_node)
    graph.add_node("rpc_daemon", rpc_daemon_node)
    graph.add_node("agentic_eval", agentic_eval_node)
    graph.add_node("bpftime_probe", bpftime_probe_node)
    graph.add_node("usdt_jit_probe", usdt_jit_probe_node)
    graph.add_node("object_staleness", object_staleness_node)
    graph.add_node("ring_buffer_telemetry", ring_buffer_telemetry_node)
    graph.add_node("otel_profiling", otel_profiling_node)
    graph.add_node("sast_scan", sast_scan_node)
    graph.add_node("supply_chain_audit", supply_chain_audit_node)
    graph.add_node("vuln_patch", vuln_patch_node)
    graph.add_node("quant_translate", quant_translate_node)
    graph.add_node("quant_module", quant_module_node)
    graph.add_node("quant_risk_gate", quant_risk_gate_node)
    graph.add_node("quant_latency_profile", quant_latency_profile_node)
    graph.add_node("host_parse", host_parse_node)
    graph.add_node("self_optimize", self_optimize_node)
    graph.add_node("self_host", self_host_node)
    graph.add_node("release_artifacts", release_artifacts_node)
    graph.add_node("soak_runtime", soak_runtime_node)
    graph.add_node("remote_mcp", remote_mcp_node)
    graph.add_node("architect_inventory", architect_inventory_node)
    graph.add_node("heal_queue", heal_queue_node)
    graph.add_node("self_heal", self_heal_node)
    graph.add_node("closed_loop", closed_loop_node)
    graph.add_node("hosted_mcp", hosted_mcp_node)
    graph.add_node("multi_registry", multi_registry_node)
    graph.add_node("cloud_run_service", cloud_run_service_node)
    graph.add_node("secrets_edge", secrets_edge_node)
    graph.add_node("cursor_https_pack", cursor_https_pack_node)
    graph.add_node("live_dress_rehearsal", live_dress_rehearsal_node)
    graph.add_node("private_mcp_plane", private_mcp_plane_node)
    graph.add_node("source_mount", source_mount_node)
    graph.add_node("mcp_gap_bridge", mcp_gap_bridge_node)
    graph.add_node("full_heal_iteration", full_heal_iteration_node)
    graph.add_node("gate_evidence_promote", gate_evidence_promote_node)
    graph.add_node("rc3_cut", rc3_cut_node)
    graph.add_node("pack_context_validate", pack_context_validate_node)
    graph.add_node("session_accounting_validate", session_accounting_validate_node)
    graph.add_node("local_ci_validate", local_ci_validate_node)
    graph.add_node("mcpops_validate", mcpops_validate_node)
    graph.add_node("livebpf_validate", livebpf_validate_node)
    graph.add_node("warm_sticky_validate", warm_sticky_validate_node)
    graph.add_node("platopt_validate", platopt_validate_node)
    graph.add_node("world_validate", world_validate_node)
    graph.add_node("fs_identity_validate", fs_identity_validate_node)
    graph.add_node("verify_ticket", verify_node)
    graph.add_node("catalog_closure", catalog_closure_node)

    graph.add_edge(START, "load_catalog")
    graph.add_edge("load_catalog", "select_next")
    graph.add_conditional_edges(
        "select_next",
        route_after_select,
        {"plan_ticket": "plan_ticket", "catalog_closure": "catalog_closure"},
    )
    graph.add_edge("catalog_closure", END)
    graph.add_edge("plan_ticket", "execute_ticket")
    graph.add_edge("execute_ticket", "bpftime_env")
    graph.add_edge("bpftime_env", "dispatch_parse")
    graph.add_edge("dispatch_parse", "differential_scan")
    graph.add_edge("differential_scan", "leak_audit")
    graph.add_edge("leak_audit", "mvcc_stress")
    graph.add_edge("mvcc_stress", "asg_map")
    graph.add_edge("asg_map", "symbol_stream")
    graph.add_edge("symbol_stream", "rank_stream")
    graph.add_edge("rank_stream", "anchor_stream")
    graph.add_edge("anchor_stream", "benchmark_stream")
    graph.add_edge("benchmark_stream", "intent_route")
    graph.add_edge("intent_route", "smt_gatekeep")
    graph.add_edge("smt_gatekeep", "bmc_budget")
    graph.add_edge("bmc_budget", "constrained_decode")
    graph.add_edge("constrained_decode", "ast_surgery")
    graph.add_edge("ast_surgery", "fidelity_surgery")
    graph.add_edge("fidelity_surgery", "dag_lock")
    graph.add_edge("dag_lock", "ast_rollback")
    graph.add_edge("ast_rollback", "cli_framework")
    graph.add_edge("cli_framework", "rpc_daemon")
    graph.add_edge("rpc_daemon", "agentic_eval")
    graph.add_edge("agentic_eval", "bpftime_probe")
    graph.add_edge("bpftime_probe", "usdt_jit_probe")
    graph.add_edge("usdt_jit_probe", "object_staleness")
    graph.add_edge("object_staleness", "ring_buffer_telemetry")
    graph.add_edge("ring_buffer_telemetry", "otel_profiling")
    graph.add_edge("otel_profiling", "sast_scan")
    graph.add_edge("sast_scan", "supply_chain_audit")
    graph.add_edge("supply_chain_audit", "vuln_patch")
    graph.add_edge("vuln_patch", "quant_translate")
    graph.add_edge("quant_translate", "quant_module")
    graph.add_edge("quant_module", "quant_risk_gate")
    graph.add_edge("quant_risk_gate", "quant_latency_profile")
    graph.add_edge("quant_latency_profile", "host_parse")
    graph.add_edge("host_parse", "self_optimize")
    graph.add_edge("self_optimize", "self_host")
    graph.add_edge("self_host", "release_artifacts")
    graph.add_edge("release_artifacts", "soak_runtime")
    graph.add_edge("soak_runtime", "remote_mcp")
    graph.add_edge("remote_mcp", "architect_inventory")
    graph.add_edge("architect_inventory", "heal_queue")
    graph.add_edge("heal_queue", "self_heal")
    graph.add_edge("self_heal", "closed_loop")
    graph.add_edge("closed_loop", "hosted_mcp")
    graph.add_edge("hosted_mcp", "multi_registry")
    graph.add_edge("multi_registry", "cloud_run_service")
    graph.add_edge("cloud_run_service", "secrets_edge")
    graph.add_edge("secrets_edge", "cursor_https_pack")
    graph.add_edge("cursor_https_pack", "live_dress_rehearsal")
    graph.add_edge("live_dress_rehearsal", "private_mcp_plane")
    graph.add_edge("private_mcp_plane", "source_mount")
    graph.add_edge("source_mount", "mcp_gap_bridge")
    graph.add_edge("mcp_gap_bridge", "full_heal_iteration")
    graph.add_edge("full_heal_iteration", "gate_evidence_promote")
    graph.add_edge("gate_evidence_promote", "rc3_cut")
    graph.add_edge("rc3_cut", "pack_context_validate")
    graph.add_edge("pack_context_validate", "session_accounting_validate")
    graph.add_edge("session_accounting_validate", "local_ci_validate")
    graph.add_edge("local_ci_validate", "mcpops_validate")
    graph.add_edge("mcpops_validate", "livebpf_validate")
    graph.add_edge("livebpf_validate", "warm_sticky_validate")
    graph.add_edge("warm_sticky_validate", "platopt_validate")
    graph.add_edge("platopt_validate", "world_validate")
    graph.add_edge("world_validate", "fs_identity_validate")
    graph.add_edge("fs_identity_validate", "verify_ticket")
    graph.add_edge("verify_ticket", END)
    return graph.compile()


async def run_orchestrator_async(
    *,
    root: Path | None = None,
    phase: int | None = None,
    ticket_id: str | None = None,
    dry_run: bool = True,
    apply: bool = False,
    max_tickets: int = 1,
) -> OrchestratorState:
    app = build_orchestrator_graph()
    initial: OrchestratorState = {
        "root": str(root or repo_root_from()),
        "phase": phase,
        "ticket_id": ticket_id,
        "dry_run": dry_run,
        "apply": apply,
        "max_tickets": max_tickets,
        "completed": [],
        "messages": [],
        "done": False,
    }
    return await app.ainvoke(initial)


def run_orchestrator(
    *,
    root: Path | None = None,
    phase: int | None = None,
    ticket_id: str | None = None,
    dry_run: bool = True,
    apply: bool = False,
    max_tickets: int = 1,
) -> OrchestratorState:
    """Synchronous convenience wrapper around `run_orchestrator_async`.

    The compiled graph contains async nodes (`bpftime_env`, SETUP-004;
    `dispatch_parse`, PARSER-103; `differential_scan`, CACHE-202; `leak_audit`,
    CACHE-203; `mvcc_stress`, CACHE-204; `asg_map`, PARSER-104;
    `symbol_stream`, STREAM-301; `rank_stream`, STREAM-302; `anchor_stream`,
    STREAM-303; `intent_route`, ENGINE-401; `smt_gatekeep`, ENGINE-402;
    `bmc_budget`, ENGINE-403; `constrained_decode`, ENGINE-404; `ast_surgery`,
    DECODER-501; `fidelity_surgery`, DECODER-502; `dag_lock`, DECODER-503;
    `ast_rollback`, DECODER-504; `cli_framework`, CLI-1101; `rpc_daemon`,
    CLI-1102; `agentic_eval`, QA-1202; `bpftime_probe`, INSTRUMENT-601;
    `usdt_jit_probe`, INSTRUMENT-603; `object_staleness`, INSTRUMENT-602;
    `ring_buffer_telemetry`, INSTRUMENT-604; `otel_profiling`, OBS-1301;
    `sast_scan`, CI-1003; `supply_chain_audit`, SECURITY-801; `vuln_patch`,
    SECURITY-802; `quant_translate`, QUANT-901; `quant_module`, QUANT-902;
    `quant_risk_gate`, QUANT-903; `quant_latency_profile`, QUANT-904;
    `host_parse`, BOOTSTRAP-701; `self_optimize`, BOOTSTRAP-702;
    `self_host`, BOOTSTRAP-703; `release_artifacts`, CI-1004;
    `soak_runtime`, AUTONOMY-1501; `remote_mcp`, AUTONOMY-1502;
    `architect_inventory`, AUTONOMY-1503; `heal_queue`, AUTONOMY-1504;
    `self_heal`, AUTONOMY-1505; `closed_loop`, AUTONOMY-1506;
    `hosted_mcp`, CLOUD-1601; `multi_registry`, CLOUD-1602;
    `cloud_run_service`, CLOUD-1603; `secrets_edge`, CLOUD-1604;
    `cursor_https_pack`, CLOUD-1605; `live_dress_rehearsal`, CLOUD-1606;
    `private_mcp_plane`, SELFOPT-1701; `source_mount`, SELFOPT-1702;
    `mcp_gap_bridge`, SELFOPT-1703; `full_heal_iteration`, SELFOPT-1704;
    `gate_evidence_promote`, SELFOPT-1705; `rc3_cut`, SELFOPT-1706;
    `pack_context_validate`, CTXPACK-1801/1803/1901/2001/2003;
    `session_accounting_validate`, CTXPACK-1802/1902/2002;
    `local_ci_validate`, CIOPS retirement; `mcpops_validate`, MCPOPS-3000;
    `livebpf_validate`, TINF-3100; `warm_sticky_validate`, TINF-3200;
    `platopt_validate`, PLATOPT-3200; `world_validate`, WORLD-3300; `fs_identity_validate`, CLOUD-1607 E4; `catalog_closure`, EPIC-000 empty-catalog
    regression) that await subprocesses without blocking the event loop, so
    the graph must be driven via `ainvoke`. This wrapper preserves the
    existing synchronous call signature for callers (CLI, tests) that don't
    run their own event loop.
    """
    return asyncio.run(
        run_orchestrator_async(
            root=root,
            phase=phase,
            ticket_id=ticket_id,
            dry_run=dry_run,
            apply=apply,
            max_tickets=max_tickets,
        )
    )


def plan_phase(phase: int, root: Path | None = None) -> dict[str, Any]:
    """Plan all tickets in a phase without executing side effects."""
    catalog = load_catalog(root or repo_root_from())
    tickets = catalog.by_phase(phase)
    return {
        "phase": phase,
        "summary": catalog.summary(phase),
        "plans": [plan_ticket(t) for t in tickets],
    }
