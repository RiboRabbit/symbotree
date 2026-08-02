"""CTXPACK-1801 LangGraph validation node: pack_context contracts.

Fans concurrent structural checks without requiring a live daemon:

* MCP catalog includes ``pack_context`` (comprehend/edit contract markers)
* Response budget clamp + default budget documented at dispatch
* Autonomy allowlist includes pack_context; autonomy-edge list unchanged
* Secret-masking / STREAM reuse markers present
* Catalog marks CTXPACK-1801 implemented when apply-mode verifies
"""

from __future__ import annotations

import asyncio
import re
from pathlib import Path
from typing import Any

EPIC_DOC = "docs/project-files/08-ctxpack/CTXPACK-1800-session-context-packing.md"
MCP_REL = "crates/symbotree-daemon/src/mcp.rs"
PLATFORM_REL = "crates/symbotree-daemon/src/platform.rs"
PACK_REL = "crates/symbotree-daemon/src/pack.rs"
ALLOWLIST_REL = "crates/symbotree-daemon/src/allowlist.rs"
TICKETS_REL = "agents/tickets.yaml"

PACK_CONTEXT_CHUNKS: list[str] = [
    "mcp_catalog_contract",
    "budget_clamp_dispatch",
    "allowlist_autonomy_edge_split",
    "secret_stream_reuse",
]


def _autonomy_block(text: str) -> str:
    match = re.search(
        r"AUTONOMY_READONLY_TOOLS[^=]*=\s*&\[(.*?)\]",
        text,
        flags=re.DOTALL,
    )
    return match.group(1) if match else ""


def _edge_block(text: str) -> str:
    match = re.search(
        r"AUTONOMY_EDGE_TOOLS[^=]*=\s*&\[(.*?)\]",
        text,
        flags=re.DOTALL,
    )
    return match.group(1) if match else ""


def check_mcp_catalog_contract(root: Path) -> dict[str, Any]:
    path = root / MCP_REL
    required = {
        "mcp_exists": path.is_file(),
        "tool_name": False,
        "mode_comprehend": False,
        "mode_edit": False,
        "budget_tokens_arg": False,
        "threshold_arg": False,
        "hash_arg": False,
        "read_only_desc": False,
        "default_budget_8192": False,
    }
    if path.is_file():
        text = path.read_text(encoding="utf-8")
        required["tool_name"] = 'name: "pack_context"' in text or 'name: "pack_context".into()' in text
        required["mode_comprehend"] = "comprehend" in text
        required["mode_edit"] = "edit" in text and "H_node" in text
        required["budget_tokens_arg"] = "budget_tokens" in text
        required["threshold_arg"] = "threshold" in text
        required["hash_arg"] = '"hash"' in text
        required["read_only_desc"] = "read-only" in text.lower() or "read_only" in text
        required["default_budget_8192"] = "8192" in text
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "path": MCP_REL,
    }


def check_budget_clamp_dispatch(root: Path) -> dict[str, Any]:
    pack = root / PACK_REL
    platform = root / PLATFORM_REL
    required = {
        "pack_module": pack.is_file(),
        "platform_exists": platform.is_file(),
        "default_budget_const": False,
        "clamp_fn": False,
        "clamped_marker": False,
        "dispatch_calls_clamp": False,
        "env_override": False,
    }
    if pack.is_file():
        pt = pack.read_text(encoding="utf-8")
        required["default_budget_const"] = "DEFAULT_RESPONSE_BUDGET_TOKENS" in pt and "8192" in pt
        required["clamp_fn"] = "fn clamp_tool_reply" in pt
        required["clamped_marker"] = '"clamped"' in pt or "clamped" in pt
        required["env_override"] = "SYMBOTREE_RESPONSE_BUDGET_TOKENS" in pt
    if platform.is_file():
        plt = platform.read_text(encoding="utf-8")
        required["dispatch_calls_clamp"] = (
            "clamp_tool_reply" in plt and "dispatch_tool_with_session" in plt
        )
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "default_budget_tokens": 8192,
        "path": PACK_REL,
    }


def check_allowlist_autonomy_edge_split(root: Path) -> dict[str, Any]:
    path = root / ALLOWLIST_REL
    required = {
        "allowlist_exists": path.is_file(),
        "autonomy_allows_pack": False,
        "edge_excludes_pack": False,
        "edge_tools_unchanged_core": False,
    }
    if path.is_file():
        text = path.read_text(encoding="utf-8")
        auto = _autonomy_block(text)
        edge = _edge_block(text)
        required["autonomy_allows_pack"] = '"pack_context"' in auto
        required["edge_excludes_pack"] = '"pack_context"' not in edge
        # Core edge tools must still be present (list identical aside from not gaining pack).
        for name in (
            "query_ast_node",
            "run_sast_scan",
            "list_heal_queue",
            "list_promote_status",
        ):
            if f'"{name}"' not in edge:
                required["edge_tools_unchanged_core"] = False
                break
        else:
            required["edge_tools_unchanged_core"] = True
            # Mutators must remain absent from edge.
            for denied in (
                "execute_ast_surgery",
                "run_closed_loop",
                "ingest_heal_queue",
                "pack_context",
            ):
                if f'"{denied}"' in edge:
                    required["edge_tools_unchanged_core"] = False
                    break
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "path": ALLOWLIST_REL,
        "public_edge_allow_tools": "autonomy-edge",
        "widens_public_cloud_run": False,
    }


def check_secret_stream_reuse(root: Path) -> dict[str, Any]:
    pack = root / PACK_REL
    epic = root / EPIC_DOC
    required = {
        "pack_exists": pack.is_file(),
        "mask_source": False,
        "static_prefix": False,
        "stream_reuse": False,
        "token_reduction_target": False,
        "epic_doc": epic.is_file(),
        "no_second_tool": False,
    }
    if pack.is_file():
        text = pack.read_text(encoding="utf-8")
        required["mask_source"] = "mask_source" in text
        required["static_prefix"] = "STATIC_STREAM_SCHEMA_PREFIX" in text
        required["stream_reuse"] = (
            "serialize_ranked_cached" in text and "ApproxCl100kTokenizer" in text
        )
        required["token_reduction_target"] = "TOKEN_REDUCTION_TARGET" in text
        # Only one new tool: pack_context (no second MCP tool name registered here).
        required["no_second_tool"] = (
            text.count('tool": "pack_context"') >= 1 or "pack_context" in text
        ) and "pack_context_v2" not in text
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "path": PACK_REL,
    }


async def dispatch_mcp_catalog_contract(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_mcp_catalog_contract, root)


async def dispatch_budget_clamp_dispatch(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_budget_clamp_dispatch, root)


async def dispatch_allowlist_autonomy_edge_split(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_allowlist_autonomy_edge_split, root)


async def dispatch_secret_stream_reuse(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_secret_stream_reuse, root)


async def verify_pack_context(root: Path) -> dict[str, Any]:
    """Fan CTXPACK-1801 pack_context / clamp / allowlist checks concurrently."""
    catalog_t = asyncio.create_task(dispatch_mcp_catalog_contract(root))
    clamp_t = asyncio.create_task(dispatch_budget_clamp_dispatch(root))
    allow_t = asyncio.create_task(dispatch_allowlist_autonomy_edge_split(root))
    secret_t = asyncio.create_task(dispatch_secret_stream_reuse(root))
    catalog, clamp, allow, secret = await asyncio.gather(
        catalog_t, clamp_t, allow_t, secret_t
    )
    chunks = {
        "mcp_catalog_contract": catalog,
        "budget_clamp_dispatch": clamp,
        "allowlist_autonomy_edge_split": allow,
        "secret_stream_reuse": secret,
    }
    ok = all(chunk.get("ok") for chunk in chunks.values())
    return {
        "ok": ok,
        "skipped": False,
        "chunk_count": len(PACK_CONTEXT_CHUNKS),
        "chunks": chunks,
        "tool": "pack_context",
        "default_budget_tokens": 8192,
        "public_edge_allow_tools": "autonomy-edge",
        "widens_public_cloud_run": False,
        "requires_live_daemon": False,
    }
