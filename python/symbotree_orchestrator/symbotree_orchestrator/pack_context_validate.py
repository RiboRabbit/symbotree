"""Async CTXPACK-1801/1803 `pack_context` tool / budget-clamp validation (LangGraph).

Fans concurrent *structural* checks against the Rust MCP daemon source and
`agents/tickets.yaml` without requiring a live `symbotreed` process:

* Tool catalog contract: `pack_context` is registered in `mcp.rs` with the
  documented `comprehend`/`edit` schema (paths|hash, mode, threshold, depth,
  budget_tokens).
* Dispatch + budget clamp: `platform.rs` defines the `pack_context` request
  type and applies the response budget clamp (`clamped: true` marker) at the
  single MCP dispatch point, for every tool reply.
* Secret hygiene: `pack_context`'s handlers route packed payloads through the
  CACHE-203 secret-masking guard before egress, and no plaintext token/secret
  literal is embedded in the Rust source itself.
* Public Cloud Run edge invariant: `pack_context` ships in the `autonomy`
  preset (and the unrestricted local default) but is absent from
  `AUTONOMY_EDGE_TOOLS`, so the public edge tool set is unchanged.
* CTXPACK-1803 edit-mode resolution: `edit` resolves its target over every node
  sharing the requested structural H_node (`nodes_by_hash`, not the
  first-match `node_by_hash`), narrows it with the `node_id` / `content_hash`
  arguments on the same tool schema, refuses an ambiguous target with its
  candidate spans, echoes the resolved identity, and is followed through on the
  CTXPACK-1802 delivery surfaces (rule R3 + prompt pack pass `node_id` and say
  a refusal is answered by narrowing).
* Catalog: `agents/tickets.yaml` marks CTXPACK-1801 and CTXPACK-1803
  `implemented` alongside CTXPACK-1802, which closes CTXPACK-1800 (no pending
  CTXPACK ticket, so `next_open` is `None`).

Never requires a live daemon, a private host, or GPU/model weights, and never
embeds or asserts against a plaintext secret value.
"""

from __future__ import annotations

import asyncio
import re
from pathlib import Path
from typing import Any

MCP_REL_PATH = "crates/symbotree-daemon/src/mcp.rs"
PLATFORM_REL_PATH = "crates/symbotree-daemon/src/platform.rs"
ALLOWLIST_REL_PATH = "crates/symbotree-daemon/src/allowlist.rs"
STREAM_LIB_REL_PATH = "crates/symbotree-stream/src/lib.rs"
CACHE_LIB_REL_PATH = "crates/symbotree-cache/src/lib.rs"
DAEMON_RPC_TEST_REL_PATH = "crates/symbotree-daemon/tests/daemon_rpc.rs"
AGENT_RULES_REL_PATH = ".cursor/rules/symbotree-pack-context.mdc"
PROMPT_PACK_REL_PATH = "docs/project-files/08-ctxpack/CTXPACK-1802-agent-prompt-pack.md"
BENCHMARK_REL_PATH = "samples/benchmark"
TICKETS_REL_PATH = "agents/tickets.yaml"

PUBLIC_EDGE_URL = "https://symbotreed-mcp-54204228771.us-central1.run.app"
SECRET_ID = "symbotree-mcp-rpc-token"

# The exact pre-CTXPACK-1801 public Cloud Run `autonomy-edge` tool set. This
# ticket must never add an entry here — the scope sentinel forbids widening
# the public allowlist.
PRE_CTXPACK_1801_EDGE_TOOLS: tuple[str, ...] = (
    "query_ast_node",
    "run_sast_scan",
    "list_probe_targets",
    "list_stale_objects",
    "list_telemetry_events",
    "drain_probe_telemetry",
    "list_heal_queue",
    "list_promote_status",
)

FORBIDDEN_SECRET_PATTERNS: list[tuple[str, re.Pattern[str]]] = [
    (
        "rpc_token_assignment",
        re.compile(r"(?i)SYMBOTREE_RPC_TOKEN\s*=\s*['\"][^'\"]{8,}"),
    ),
    (
        "private_key_block",
        re.compile(r"-----BEGIN (?:RSA |EC )?PRIVATE KEY-----"),
    ),
]

PACK_CONTEXT_CHUNKS: list[str] = [
    "tool_catalog_contract",
    "dispatch_and_budget_clamp",
    "edit_mode_resolution",
    "secret_hygiene",
    "edge_invariant",
    "catalog_status",
]


def _read_source(root: Path, rel: str) -> str:
    path = root / rel
    return path.read_text(encoding="utf-8") if path.is_file() else ""


def check_tool_catalog_contract(root: Path) -> dict[str, Any]:
    path = root / MCP_REL_PATH
    required = {
        "mcp_exists": path.is_file(),
        "registers_pack_context": False,
        "documents_comprehend": False,
        "documents_edit": False,
        "documents_h_node": False,
        "documents_clamp_marker": False,
        "schema_paths": False,
        "schema_hash": False,
        "schema_mode": False,
        "schema_threshold": False,
        "schema_depth": False,
        "schema_budget_tokens": False,
        "catalog_test_covers_pack_context": False,
        "secret_hygiene": True,
    }
    secret_hits: list[str] = []
    if path.is_file():
        text = path.read_text(encoding="utf-8")
        required["registers_pack_context"] = 'name: "pack_context"' in text
        required["documents_comprehend"] = "comprehend" in text
        required["documents_edit"] = '"edit"' in text or "`edit`" in text
        required["documents_h_node"] = "H_node" in text
        required["documents_clamp_marker"] = "clamped" in text
        required["schema_paths"] = '"paths"' in text
        required["schema_hash"] = '"hash"' in text
        required["schema_mode"] = '"mode"' in text
        required["schema_threshold"] = '"threshold"' in text
        required["schema_depth"] = '"depth"' in text
        required["schema_budget_tokens"] = '"budget_tokens"' in text
        required["catalog_test_covers_pack_context"] = (
            'names.contains(&"pack_context".into())' in text
        )
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(text):
                secret_hits.append(f"{MCP_REL_PATH}:{name}")
        required["secret_hygiene"] = not secret_hits
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "secret_hits": secret_hits,
        "path": MCP_REL_PATH,
    }


def check_dispatch_and_budget_clamp(root: Path) -> dict[str, Any]:
    path = root / PLATFORM_REL_PATH
    required = {
        "platform_exists": path.is_file(),
        "defines_pack_context_request": False,
        "defines_pack_context_fn": False,
        "comprehend_mode_handled": False,
        "edit_mode_handled": False,
        "refuses_multi_file_edit": False,
        "refuses_whole_file_edit": False,
        "dispatch_wires_pack_context": False,
        "single_dispatch_point": False,
        "clamp_fn_present": False,
        "clamp_marker_true": False,
        "clamp_applies_to_every_reply": False,
        "default_budget_documented": False,
        "schema_prefix_once_per_session": False,
        "secret_hygiene": True,
    }
    secret_hits: list[str] = []
    if path.is_file():
        text = path.read_text(encoding="utf-8")
        required["defines_pack_context_request"] = "struct PackContextRequest" in text
        required["defines_pack_context_fn"] = "pub fn pack_context(" in text
        required["comprehend_mode_handled"] = "fn pack_context_comprehend(" in text
        required["edit_mode_handled"] = "fn pack_context_edit(" in text
        required["refuses_multi_file_edit"] = "refuses multi-file dumps" in text
        required["refuses_whole_file_edit"] = "refuses whole-file dumps" in text
        required["dispatch_wires_pack_context"] = '"pack_context" => {' in text
        required["single_dispatch_point"] = "fn dispatch_tool_with_probes(" in text
        required["clamp_fn_present"] = "fn apply_response_budget_clamp(" in text
        required["clamp_marker_true"] = '"clamped": true' in text
        required["clamp_applies_to_every_reply"] = (
            "apply_response_budget_clamp(result, budget_tokens)" in text
        )
        required["default_budget_documented"] = "DEFAULT_RESPONSE_BUDGET_TOKENS" in text
        required["schema_prefix_once_per_session"] = "claim_schema_prefix" in text
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(text):
                secret_hits.append(f"{PLATFORM_REL_PATH}:{name}")
        required["secret_hygiene"] = not secret_hits
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "secret_hits": secret_hits,
        "path": PLATFORM_REL_PATH,
    }


def check_edit_mode_resolution(root: Path) -> dict[str, Any]:
    """CTXPACK-1803: `edit` names one node or refuses, and says so everywhere.

    Static inspection only — the Rust fixture tests own the runtime behavior;
    this node guards the *contract*: the first-match resolution is gone, the
    disambiguators live on the one existing tool schema, an ambiguous target is
    refused with candidates instead of substituted, the reply echoes the
    resolved identity, and the CTXPACK-1802 delivery surfaces teach it.
    """
    platform = _read_source(root, PLATFORM_REL_PATH)
    mcp = _read_source(root, MCP_REL_PATH)
    cache = _read_source(root, CACHE_LIB_REL_PATH)
    rpc_test = _read_source(root, DAEMON_RPC_TEST_REL_PATH)
    rules = _read_source(root, AGENT_RULES_REL_PATH)
    pack = _read_source(root, PROMPT_PACK_REL_PATH)
    rules_lower = rules.lower()
    pack_lower = pack.lower()
    required = {
        "platform_exists": bool(platform),
        # Resolution is over the full match set, not the first row.
        "resolves_over_match_set": "fn resolve_edit_target(" in platform
        and "nodes_by_hash(" in platform,
        "no_first_match_resolution": "node_by_hash(path" not in platform
        and ".node_by_hash(" not in platform,
        "reuses_existing_cache_api": "pub fn nodes_by_hash(" in cache,
        # Disambiguators on the existing request type / tool schema.
        "request_accepts_node_id": "pub node_id: Option<u64>" in platform,
        "request_accepts_content_hash": "pub content_hash: Option<String>" in platform,
        "schema_offers_node_id": '"node_id"' in mcp,
        "schema_offers_content_hash": '"content_hash"' in mcp,
        "schema_documents_disambiguation": "node_id" in mcp and "hash_match_count" in mcp,
        # Refusal posture, matching the multi-file / whole-file refusals.
        "refuses_ambiguous_hash": "refuses an ambiguous H_node" in platform,
        "refusal_lists_candidates": "fn render_edit_candidates(" in platform
        and all(
            field in platform
            for field in ('"node_id": node.node_id', '"start_byte"', '"end_byte"')
        ),
        "refusal_is_bounded": "MAX_EDIT_CANDIDATES_REPORTED" in platform,
        "refuses_multi_file_edit": "refuses multi-file dumps" in platform,
        "refuses_whole_file_edit": "refuses whole-file dumps" in platform,
        # Success echoes the resolved identity.
        "echoes_node_id": '"node_id": hit.node_id' in platform,
        "echoes_content_hash": '"content_hash": hit.content_hash.0' in platform,
        "echoes_hash_match_count": '"hash_match_count": hash_match_count' in platform,
        # Fixture + repro coverage, and the untouched CTXPACK-1801 guarantees.
        "fixture_test_present": "edit_mode_refuses_ambiguous_h_nodes_and_resolves_them_by_node_id"
        in platform,
        "report_repro_test_present": (
            "edit_mode_returns_the_span_query_ast_node_located_for_the_report_repro" in platform
        ),
        "rpc_test_passes_node_id": '"node_id": node_id' in rpc_test,
        "masking_retained": "secret_guard(bytes)" in platform,
        "schema_prefix_once_per_session": "claim_schema_prefix" in platform,
        # CTXPACK-1802 delivery path teaches the contract.
        "rules_pass_node_id": '"node_id"' in rules,
        "rules_answer_refusal_by_narrowing": "narrowing" in rules_lower,
        "prompt_pack_passes_node_id": "node_id" in pack,
        "prompt_pack_answers_refusal_by_narrowing": "narrow" in pack_lower,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "path": PLATFORM_REL_PATH,
        "cache_api": "AstCache::nodes_by_hash",
        "adds_mcp_tool": False,
        "changes_cache_hashing": False,
    }


def check_secret_hygiene(root: Path) -> dict[str, Any]:
    platform_path = root / PLATFORM_REL_PATH
    required = {
        "platform_exists": platform_path.is_file(),
        "secret_guard_defined": False,
        "secret_guard_used_in_comprehend": False,
        "secret_guard_used_in_edit": False,
        "masks_before_edit_slice": False,
        "no_plaintext_secret_literals": True,
    }
    secret_hits: list[str] = []
    if platform_path.is_file():
        text = platform_path.read_text(encoding="utf-8")
        required["secret_guard_defined"] = "fn secret_guard(text: &str)" in text
        required["secret_guard_used_in_comprehend"] = text.count("secret_guard(") >= 2
        required["secret_guard_used_in_edit"] = "secret_guard(bytes)" in text
        required["masks_before_edit_slice"] = "mask_source(&raw_source).text" in text
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(text):
                secret_hits.append(f"{PLATFORM_REL_PATH}:{name}")
        required["no_plaintext_secret_literals"] = not secret_hits
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "secret_hits": secret_hits,
        "path": PLATFORM_REL_PATH,
    }


def check_edge_invariant(root: Path) -> dict[str, Any]:
    path = root / ALLOWLIST_REL_PATH
    required = {
        "allowlist_exists": path.is_file(),
        "pack_context_in_autonomy": False,
        "pack_context_absent_from_edge": False,
        "edge_tool_list_unchanged": False,
        "edge_test_present": False,
    }
    if path.is_file():
        text = path.read_text(encoding="utf-8")
        autonomy_block_match = re.search(
            r"AUTONOMY_READONLY_TOOLS[^=]*=\s*&\[(.*?)\];",
            text,
            re.DOTALL,
        )
        edge_block_match = re.search(
            r"AUTONOMY_EDGE_TOOLS[^=]*=\s*&\[(.*?)\];",
            text,
            re.DOTALL,
        )
        autonomy_block = autonomy_block_match.group(1) if autonomy_block_match else ""
        edge_block = edge_block_match.group(1) if edge_block_match else ""
        required["pack_context_in_autonomy"] = '"pack_context"' in autonomy_block
        required["pack_context_absent_from_edge"] = '"pack_context"' not in edge_block
        edge_tools = sorted(re.findall(r'"([a-z_]+)"', edge_block))
        required["edge_tool_list_unchanged"] = edge_tools == sorted(
            PRE_CTXPACK_1801_EDGE_TOOLS
        )
        required["edge_test_present"] = (
            "ctxpack_1801_leaves_the_public_edge_tool_list_unchanged" in text
        )
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "path": ALLOWLIST_REL_PATH,
        "public_edge_url": PUBLIC_EDGE_URL,
        "secret_id": SECRET_ID,
        "widens_public_cloud_run": False,
    }


def check_catalog_status(root: Path) -> dict[str, Any]:
    tickets_path = root / TICKETS_REL_PATH
    benchmark_dir = root / BENCHMARK_REL_PATH
    required = {
        "tickets_exist": tickets_path.is_file(),
        "ctxpack_1801_implemented": False,
        "ctxpack_1802_present": False,
        "ctxpack_1803_implemented": False,
        "epic_prior_tickets_implemented": False,
        "benchmark_fixtures_present": benchmark_dir.is_dir(),
    }
    next_open: str | None = None
    if tickets_path.is_file():
        text = tickets_path.read_text(encoding="utf-8")
        m_1801 = re.search(
            r"- id: CTXPACK-1801\n(?:(?!\s*- id: ).*\n)*?        status: (\w+)",
            text,
        )
        required["ctxpack_1801_implemented"] = bool(
            m_1801 and m_1801.group(1) == "implemented"
        )
        m_1802 = re.search(
            r"- id: CTXPACK-1802\n(?:(?!\s*- id: ).*\n)*?        status: (\w+)",
            text,
        )
        required["ctxpack_1802_present"] = bool(m_1802)
        m_1803 = re.search(
            r"- id: CTXPACK-1803\n(?:(?!\s*- id: ).*\n)*?        status: (\w+)",
            text,
        )
        required["ctxpack_1803_implemented"] = bool(
            m_1803 and m_1803.group(1) == "implemented"
        )
        pending_ctxpack = re.findall(
            r"- id: (CTXPACK-\d+)\n(?:(?!\s*- id: ).*\n)*?        status: (?!implemented)\w+",
            text,
        )
        next_open = pending_ctxpack[0] if pending_ctxpack else None
        prior_missing = []
        for prefix in ("AUTONOMY-15", "CLOUD-16", "SELFOPT-17"):
            pending = re.findall(
                rf"- id: ({re.escape(prefix)}\d+)\n(?:(?!\s*- id: ).*\n)*?        status: (?!implemented)\w+",
                text,
            )
            prior_missing.extend(pending)
        required["epic_prior_tickets_implemented"] = not prior_missing
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "next_open": next_open,
        "epic": "CTXPACK-1800",
        "epic_complete": next_open is None,
        "path": TICKETS_REL_PATH,
    }


async def dispatch_tool_catalog_contract(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_tool_catalog_contract, root)


async def dispatch_dispatch_and_budget_clamp(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_dispatch_and_budget_clamp, root)


async def dispatch_edit_mode_resolution(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_edit_mode_resolution, root)


async def dispatch_secret_hygiene(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_secret_hygiene, root)


async def dispatch_edge_invariant(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_edge_invariant, root)


async def dispatch_catalog_status(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_catalog_status, root)


async def verify_pack_context(root: Path) -> dict[str, Any]:
    """Fan CTXPACK-1801/1803 `pack_context` structural checks concurrently.

    Every check is a static source/text inspection — no live `symbotreed`
    process, private host, or GPU is required.
    """
    catalog_t = asyncio.create_task(dispatch_tool_catalog_contract(root))
    dispatch_t = asyncio.create_task(dispatch_dispatch_and_budget_clamp(root))
    edit_t = asyncio.create_task(dispatch_edit_mode_resolution(root))
    secret_t = asyncio.create_task(dispatch_secret_hygiene(root))
    edge_t = asyncio.create_task(dispatch_edge_invariant(root))
    catalog_status_t = asyncio.create_task(dispatch_catalog_status(root))
    catalog, dispatch, edit, secret, edge, catalog_status = await asyncio.gather(
        catalog_t, dispatch_t, edit_t, secret_t, edge_t, catalog_status_t
    )
    chunks = {
        "tool_catalog_contract": catalog,
        "dispatch_and_budget_clamp": dispatch,
        "edit_mode_resolution": edit,
        "secret_hygiene": secret,
        "edge_invariant": edge,
        "catalog_status": catalog_status,
    }
    ok = all(chunk.get("ok") for chunk in chunks.values())
    return {
        "ok": ok,
        "skipped": False,
        "chunk_count": len(PACK_CONTEXT_CHUNKS),
        "chunks": chunks,
        "ticket": "CTXPACK-1801",
        "tickets": ["CTXPACK-1801", "CTXPACK-1803"],
        "tool_name": "pack_context",
        "edit_mode_resolution_ok": edit.get("ok"),
        "adds_mcp_tool": False,
        "changes_cache_hashing": False,
        "public_edge_allow_tools": "autonomy-edge",
        "public_edge_url": PUBLIC_EDGE_URL,
        "secret_id": SECRET_ID,
        "widens_public_cloud_run": False,
        "requires_live_daemon": False,
        "catalog_epic": "CTXPACK-1800",
        "catalog_epic_complete": catalog_status.get("epic_complete"),
        "catalog_next_open": catalog_status.get("next_open"),
    }
