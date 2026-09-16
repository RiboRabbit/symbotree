"""Async CTXPACK-1801/1803/1901 `pack_context` validation (LangGraph).

Fans concurrent *structural* checks against the Rust MCP daemon source and
`agents/tickets.yaml` without requiring a live `symbotreed` process:

* Tool catalog contract: `pack_context` is registered in `mcp.rs` with the
  documented `comprehend`/`edit` schema (paths|hash, mode, threshold, depth,
  budget_tokens).
* Dispatch + budget clamp: `platform.rs` defines the `pack_context` request
  type and applies the response budget clamp (`clamped: true` marker) at the
    single MCP dispatch point, for every tool reply — and no reply is *built* to
  outgrow that clamp: `query_ast_node`'s whole-file index and `hash` enumeration
  are bounded, report their true totals, and name the narrowing arguments
  (CTXPACK-1903). `comprehend` applies rule R4b's own remedy when a snippet-sized
  file reports `context_loss`, re-packing at the cutoffs the rule names and
  announcing the escalation only when it happened (CTXPACK-1904).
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
* CTXPACK-1901 language coverage: `Language::Typescript` / `Language::Tsx`
  exist with their extensions wired through `from_path`, both tree-sitter
  grammars are loaded, TS-only declaration kinds classify, TS type contracts
  are anchored, the polyglot corpus carries both variants, and the STREAM-304
  benchmark suite is still exactly 10 fixtures.
* CTXPACK-2001 multi-client delivery: the packed-context discipline reaches
  clients that do not read `.cursor/rules/*.mdc`. One source of truth (the
  `.mdc`) generates the `InitializeResult.instructions` string and a portable
  memory-file artifact; every client's config shape is documented and printable;
  the `instructions` channel carries R1b's measured carve-out and R4's
  once-per-session prefix rule; and the accounting harness bills
  `max(channels)` so no client is a free ride. No snippet carries a secret.
* Catalog: `agents/tickets.yaml` marks CTXPACK-1801..1804 `implemented`; later
  CTXPACK tickets may be open, and the node reports the next open one rather
  than requiring an empty catalog.

Never requires a live daemon, a private host, or GPU/model weights, and never
embeds or asserts against a plaintext secret value.
"""

from __future__ import annotations

import asyncio
import json
import re
import subprocess
import sys
from pathlib import Path
from typing import Any

MCP_REL_PATH = "crates/symbotree-daemon/src/mcp.rs"
HARNESS_REL_PATH = "crates/symbotree-daemon/src/session_accounting.rs"
PLATFORM_REL_PATH = "crates/symbotree-daemon/src/platform.rs"
ALLOWLIST_REL_PATH = "crates/symbotree-daemon/src/allowlist.rs"
STREAM_LIB_REL_PATH = "crates/symbotree-stream/src/lib.rs"
CACHE_LIB_REL_PATH = "crates/symbotree-cache/src/lib.rs"
DAEMON_RPC_TEST_REL_PATH = "crates/symbotree-daemon/tests/daemon_rpc.rs"
AGENT_RULES_REL_PATH = ".cursor/rules/symbotree-pack-context.mdc"
PROMPT_PACK_REL_PATH = "docs/project-files/08-ctxpack/CTXPACK-1802-agent-prompt-pack.md"
BENCHMARK_REL_PATH = "samples/benchmark"
TICKETS_REL_PATH = "agents/tickets.yaml"

# CTXPACK-1901 language-coverage surfaces.
WORKSPACE_MANIFEST_REL_PATH = "Cargo.toml"
PARSER_MANIFEST_REL_PATH = "crates/symbotree-parser/Cargo.toml"
CORE_LIB_REL_PATH = "crates/symbotree-core/src/lib.rs"
CORE_ASG_REL_PATH = "crates/symbotree-core/src/asg.rs"
PARSER_LIB_REL_PATH = "crates/symbotree-parser/src/lib.rs"
PARSER_ASG_REL_PATH = "crates/symbotree-parser/src/asg.rs"
POLYGLOT_TEST_REL_PATH = "crates/symbotree-parser/tests/polyglot_corpus.rs"
CLASSIFY_REL_PATH = "crates/symbotree-stream/src/classify.rs"
ANCHOR_REL_PATH = "crates/symbotree-stream/src/anchor.rs"
RANK_REL_PATH = "crates/symbotree-stream/src/rank.rs"
STREAM_BENCHMARK_REL_PATH = "crates/symbotree-stream/src/benchmark.rs"
CACHE_LIB_REL_PATH = "crates/symbotree-cache/src/lib.rs"
CORPUS_MANIFEST_REL_PATH = "samples/hello/corpus/MANIFEST.txt"
BENCHMARK_MANIFEST_REL_PATH = "samples/benchmark/MANIFEST.txt"
SESSION_TASKS_REL_PATH = "samples/benchmark/session/session-tasks.json"

#: PARSER-101 corpus size, per language directory.
FILES_PER_LANGUAGE = 10

#: STREAM-304 benchmark suite size. CTXPACK-1901 must leave this frozen: the
#: committed CTXPACK-1802 session report is measured over exactly these
#: fixtures, and expanding the suite is a separate ticket.
BENCHMARK_FIXTURE_COUNT = 10

#: `Language::from_path` extensions CTXPACK-1901 adds, per variant.
TYPESCRIPT_EXTENSIONS: tuple[str, ...] = (".ts", ".mts", ".cts")
TSX_EXTENSIONS: tuple[str, ...] = (".tsx",)

#: TypeScript-only Tree-sitter kinds that STREAM-301 must classify; without
#: them a TS agent cannot see the type shape it has to navigate by.
TYPESCRIPT_STREAM_KINDS: tuple[str, ...] = (
    "interface_declaration",
    "type_alias_declaration",
    "enum_declaration",
    "abstract_class_declaration",
    "method_signature",
    "property_signature",
    "function_signature",
    "ambient_declaration",
)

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
    "language_coverage",
    "multi_client_delivery",
    "pack_path_hotpath",
    "pack_path_graph_fuse",
    "pack_path_dense_pagerank",
    "heal_path_surgery_install",
    "heal_path_install_planner",
    "heal_path_root_child_install",
    "secret_hygiene",
    "edge_invariant",
    "catalog_status",
]

# CTXPACK-2001 multi-client delivery surfaces.
DELIVERY_REL_PATH = "crates/symbotree-daemon/src/delivery.rs"
DELIVERY_BIN_REL_PATH = "crates/symbotree-daemon/src/bin/delivery_channels.rs"
MEMORY_FILE_REL_PATH = "docs/project-files/08-ctxpack/CTXPACK-2001-packed-context-memory.md"
MULTI_CLIENT_DOC_REL_PATH = "docs/project-files/08-ctxpack/CTXPACK-2001-multi-client-mcp.md"
LOCAL_BRIDGE_REL_PATH = "scripts/cursor_local_mcp.py"
REMOTE_BRIDGE_REL_PATH = "scripts/cursor_remote_mcp.py"
CLAUDE_CONFIG_REL_PATH = ".mcp.json"
SESSION_REPORT_REL_PATH = "docs/project-files/08-ctxpack/CTXPACK-1802-session-report.json"

#: Client config shapes `--print-config` must be able to emit.
CONFIG_CLIENTS: tuple[str, ...] = ("cursor", "gemini", "claude", "generic")

#: Delivery channels the report must bill; `packed_rules_tokens` is their max.
DELIVERY_CHANNELS: tuple[str, ...] = ("mdc", "instructions", "memory_file")

#: Rule ids every channel must carry.
DELIVERY_RULE_IDS: tuple[str, ...] = (
    "R1",
    "R1b",
    "R2",
    "R3",
    "R4",
    "R4b",
    "R4c",
    "R5",
    "R6",
    "R7",
)


def _read_source(root: Path, rel: str) -> str:
    path = root / rel
    return path.read_text(encoding="utf-8") if path.is_file() else ""


def _load_json(root: Path, rel: str) -> dict[str, Any]:
    text = _read_source(root, rel)
    if not text:
        return {}
    try:
        parsed = json.loads(text)
    except json.JSONDecodeError:
        return {}
    return parsed if isinstance(parsed, dict) else {}


def _load_report(root: Path) -> dict[str, Any]:
    return _load_json(root, SESSION_REPORT_REL_PATH)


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
    """CTXPACK-1801 clamp wiring, plus CTXPACK-1903 bounded replies.

    The clamp is only a safety net if no reply is *designed* to exceed it:
    `query_ast_node`'s whole-file index and its `hash` enumeration both used to
    scale with the file, so they came back as `clamped: true` previews with no
    structured rows on an ordinary source file — on the very call rule R3 tells
    a client to make. Both are now bounded, report their true totals, and name
    the narrowing arguments.

    CTXPACK-1904 covers the mirror-image problem on the other side of the same
    reply budget: a snippet-sized file loses its last control-flow marker to the
    percentile cutoff, so `comprehend` now re-packs it at the cutoffs rule R4b
    names instead of handing the client a stream it declared unfaithful.

    CTXPACK-2003 puts a floor under that ladder. A percentile cutoff on a
    four-symbol stream is coarse by construction, so no rung of `[60, 40]` can
    save `samples/hello/corpus/kotlin/04_point.kt` — only 0 would. Below
    `MIN_THRESHOLD_PRE_SYMBOLS` thresholding is skipped entirely, in `rank.rs`
    where the cutoff is applied so every caller agrees, reported only when it
    applied, and provably unable to engage on the frozen STREAM-304 suite.
    """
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
        # CTXPACK-1903: no reply may be built to outgrow the clamp.
        "index_reply_bounded": False,
        "hash_matches_bounded": False,
        "bounded_replies_report_totals": False,
        "bounded_replies_name_the_narrowing": False,
        "budget_fit_test_present": False,
        "complete_reply_test_present": False,
        # CTXPACK-1904: the daemon applies rule R4b's own remedy.
        "threshold_fallbacks_match_r4b": False,
        "escalates_on_context_loss": False,
        "escalation_is_reported": False,
        "escalation_only_when_it_happened": False,
        "escalation_test_present": False,
        # CTXPACK-2003: an absolute floor beneath the percentile, because a
        # percentile on a four-symbol stream is coarse by construction.
        "threshold_floor_in_rank": False,
        "threshold_floor_sized_by_measurement": False,
        "threshold_floor_reported_only_when_applied": False,
        "threshold_floor_and_ladder_never_fight": False,
        "threshold_floor_repro_test_present": False,
        "threshold_floor_frozen_suite_guard": False,
        # CTXPACK-1905: the same defect class in run_sast_scan, plus the
        # dispatch-point guard both bounded-reply bugs were missing.
        "scan_results_bounded": False,
        "scan_node_ids_bounded": False,
        "scan_aggregates_cover_every_path": False,
        "scan_truncation_reported": False,
        "scan_budget_test_present": False,
        "dispatch_point_guard_present": False,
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
        # LIVE-0012 replaced path-only `.take(MAX_INDEXED_NODES_REPORTED)` with
        # `rank_path_only_index_page(..., MAX_INDEXED_NODES_REPORTED)` (named-decl
        # priority within fixed L). Either form bounds the index reply.
        required["index_reply_bounded"] = "MAX_INDEXED_NODES_REPORTED" in text and (
            ".take(MAX_INDEXED_NODES_REPORTED)" in text
            or "rank_path_only_index_page(" in text
        )
        required["hash_matches_bounded"] = (
            "MAX_HASH_MATCHES_REPORTED" in text
            and ".take(MAX_HASH_MATCHES_REPORTED)" in text
        )
        required["bounded_replies_report_totals"] = all(
            field in text
            for field in (
                '"indexed_node_count"',
                '"returned_node_count"',
                '"index_truncated"',
                '"returned_match_count"',
                '"matches_truncated"',
            )
        )
        required["bounded_replies_name_the_narrowing"] = (
            "fn query_narrowing_hints(" in text and '"narrow_with"' in text
        )
        required["budget_fit_test_present"] = (
            "query_ast_node_replies_fit_the_default_budget_on_the_largest_first_party_file"
            in text
        )
        required["complete_reply_test_present"] = (
            "query_ast_node_still_returns_complete_replies_when_they_fit" in text
        )
        # The ladder has to be the cutoffs rule R4b names, or the shipped
        # guidance and the shipped behavior drift apart.
        required["threshold_fallbacks_match_r4b"] = (
            "PACK_THRESHOLD_FALLBACKS: [f64; 2] = [60.0, 40.0]" in text
            and "60, then 40" in _read_source(root, AGENT_RULES_REL_PATH)
        )
        required["escalates_on_context_loss"] = (
            "fn pack_file_at_threshold(" in text
            and "for fallback in PACK_THRESHOLD_FALLBACKS" in text
        )
        required["escalation_is_reported"] = all(
            field in text
            for field in (
                "effective_threshold_percentile",
                "context_loss_recovered",
                '"threshold_escalated_files"',
            )
        )
        # Emitted only when it happened, so an unescalated reply stays exactly
        # what the CTXPACK-1802 harness measured.
        required["escalation_only_when_it_happened"] = (
            'skip_serializing_if = "Option::is_none"' in text
            and "escalated.then_some(" in text
            and "if escalated_paths > 0 {" in text
        )
        required["escalation_test_present"] = (
            "comprehend_recovers_snippet_context_loss_at_a_lower_cutoff" in text
        )
        # The floor lives where the cutoff is applied, so every caller — the MCP
        # tool, the CLI, the STREAM-304 benchmark path — behaves the same way.
        rank = _read_source(root, RANK_REL_PATH)
        required["threshold_floor_in_rank"] = (
            "pub const MIN_THRESHOLD_PRE_SYMBOLS: usize = 5;" in rank
            and "pre_threshold_count < MIN_THRESHOLD_PRE_SYMBOLS" in rank
        )
        # Sized by measurement, with the evidence recorded beside the constant.
        required["threshold_floor_sized_by_measurement"] = all(
            marker in rank
            for marker in ("04_point.kt", "271", "435", "0.6667", "TOKEN_REDUCTION_TARGET")
        )
        # Reported only when it applied, so unfloored replies stay byte-for-byte
        # what CTXPACK-1802 measured.
        required["threshold_floor_reported_only_when_applied"] = (
            'skip_serializing_if = "std::ops::Not::not"' in rank
            and "packed.threshold_floor_applied.then_some(true)" in text
            and "if floored_paths > 0 {" in text
        )
        # The floor and the CTXPACK-1904 ladder must never both apply to a file.
        required["threshold_floor_and_ladder_never_fight"] = (
            "threshold floor and escalation must be mutually exclusive" in text
            and "fn threshold_floor_and_escalation_never_both_apply_across_the_corpus("
            in text
        )
        required["threshold_floor_repro_test_present"] = (
            "fn comprehend_skips_thresholding_below_the_symbol_floor_on_04_point_kt("
            in text
        )
        # And it must be provably unable to engage on the frozen suite.
        required["threshold_floor_frozen_suite_guard"] = (
            "fn threshold_floor_sits_far_below_every_stream_304_fixture(" in rank
        )
        required["scan_results_bounded"] = "MAX_SCAN_RESULTS_REPORTED" in text
        required["scan_node_ids_bounded"] = (
            "MAX_SCAN_NODE_IDS_REPORTED" in text and "fn sample_node_ids(" in text
        )
        # The verdict must not depend on the bound: `scanned` / `changed_files` /
        # `failures` are still accumulated over every requested path.
        required["scan_aggregates_cover_every_path"] = (
            '"scanned": paths.len()' in text and '"changed_files": changed_files' in text
        )
        required["scan_truncation_reported"] = all(
            field in text
            for field in (
                '"returned_result_count"',
                '"results_truncated"',
                '"invalidated_node_count"',
                "fn scan_narrowing_hints(",
            )
        )
        required["scan_budget_test_present"] = (
            "run_sast_scan_reply_fits_the_default_budget_for_a_large_changed_batch" in text
        )
        # The guard the bounded-reply bugs were missing: exercise the tools
        # *through* the single dispatch point, where the clamp actually lives.
        required["dispatch_point_guard_present"] = (
            "read_only_tool_replies_survive_the_dispatch_point_on_realistic_input" in text
        )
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


def check_language_coverage(root: Path) -> dict[str, Any]:
    """CTXPACK-1901: `pack_context` actually covers TypeScript and TSX.

    Static inspection only — the Rust fixture tests own the measured reduction
    and byte-exactness. This node guards the *coverage contract*: both grammars
    reach `Language`, every extension resolves, the TS-only declaration kinds
    classify, TS type contracts are anchored, the polyglot corpus carries both
    variants, and the frozen STREAM-304 benchmark suite is left alone.
    """
    workspace_manifest = _read_source(root, WORKSPACE_MANIFEST_REL_PATH)
    parser_manifest = _read_source(root, PARSER_MANIFEST_REL_PATH)
    core = _read_source(root, CORE_LIB_REL_PATH)
    core_asg = _read_source(root, CORE_ASG_REL_PATH)
    parser = _read_source(root, PARSER_LIB_REL_PATH)
    parser_asg = _read_source(root, PARSER_ASG_REL_PATH)
    cache = _read_source(root, CACHE_LIB_REL_PATH)
    classify = _read_source(root, CLASSIFY_REL_PATH)
    anchor = _read_source(root, ANCHOR_REL_PATH)
    rank = _read_source(root, RANK_REL_PATH)
    polyglot = _read_source(root, POLYGLOT_TEST_REL_PATH)
    platform = _read_source(root, PLATFORM_REL_PATH)
    corpus_manifest = [
        line.strip()
        for line in _read_source(root, CORPUS_MANIFEST_REL_PATH).splitlines()
        if line.strip()
    ]
    benchmark_fixtures = [
        line.strip()
        for line in _read_source(root, BENCHMARK_MANIFEST_REL_PATH).splitlines()
        if line.strip()
    ]

    corpus_counts: dict[str, int] = {}
    for name, suffix in (("typescript", ".ts"), ("tsx", ".tsx")):
        directory = root / "samples/hello/corpus" / name
        corpus_counts[name] = (
            len([p for p in directory.iterdir() if p.suffix == suffix])
            if directory.is_dir()
            else 0
        )

    session_tasks = _read_source(root, SESSION_TASKS_REL_PATH)
    unclassified_kinds = [
        kind for kind in TYPESCRIPT_STREAM_KINDS if f'"{kind}"' not in classify
    ]

    required = {
        # Dependency: one crate, both grammars, at the sibling grammars' series.
        "workspace_dependency": "tree-sitter-typescript" in workspace_manifest,
        "parser_dependency": "tree-sitter-typescript" in parser_manifest,
        "typescript_grammar_wired": "tree_sitter_typescript::LANGUAGE_TYPESCRIPT" in parser,
        "tsx_grammar_wired": "tree_sitter_typescript::LANGUAGE_TSX" in parser,
        # Two variants: `.tsx` is a distinct grammar, never an alias.
        "typescript_variant": "Typescript," in core,
        "tsx_variant": "Tsx," in core,
        "as_str_typescript": '"typescript"' in core,
        "as_str_tsx": '"tsx"' in core,
        "display_name_typescript": '"TypeScript"' in core_asg,
        "display_name_tsx": '"TSX"' in core_asg,
        "from_path_extensions": all(
            f'.ends_with("{ext}")' in core
            for ext in TYPESCRIPT_EXTENSIONS + TSX_EXTENSIONS
        ),
        # No catch-all may silently degrade a language: a cached TS file must
        # round-trip to Typescript/Tsx rather than Unknown, and the ASG symbol
        # table must name TS declarations.
        "cached_language_round_trip": '"typescript" => Language::Typescript' in cache
        and '"tsx" => Language::Tsx' in cache,
        "asg_symbol_kinds": "Language::Typescript | Language::Tsx" in parser_asg,
        # STREAM-301 classification + STREAM-303 anchoring of type contracts.
        "typescript_kinds_classified": not unclassified_kinds,
        "type_contracts_anchored": "fn is_type_contract_kind(" in anchor
        and "TypeContract" in anchor,
        "anchors_scoped_to_typescript": "fn anchors_type_contracts(" in anchor,
        "rank_passes_language": "discover_in_language(" in rank,
        # Polyglot corpus: both variants, full fixture sets, in the required list.
        "corpus_typescript_fixtures": corpus_counts["typescript"] == FILES_PER_LANGUAGE,
        "corpus_tsx_fixtures": corpus_counts["tsx"] == FILES_PER_LANGUAGE,
        "corpus_manifest_lists_typescript": sum(
            1 for entry in corpus_manifest if entry.startswith("typescript/")
        )
        == FILES_PER_LANGUAGE,
        "corpus_manifest_lists_tsx": sum(
            1 for entry in corpus_manifest if entry.startswith("tsx/")
        )
        == FILES_PER_LANGUAGE,
        "polyglot_required_typescript": "Language::Typescript," in polyglot,
        "polyglot_required_tsx": "Language::Tsx," in polyglot,
        # The STREAM-304 benchmark suite stays frozen at 10 fixtures, and the
        # session task list still covers every one of them.
        "benchmark_suite_frozen": len(benchmark_fixtures) == BENCHMARK_FIXTURE_COUNT,
        "benchmark_count_asserted": "STREAM-304 requires 10 enterprise fixtures" in platform,
        "benchmark_fixtures_all_tasked": bool(benchmark_fixtures)
        and all(fixture in session_tasks for fixture in benchmark_fixtures),
        "no_typescript_benchmark_fixture": not any(
            fixture.endswith((".ts", ".tsx")) for fixture in benchmark_fixtures
        ),
        # Quality is proven on dedicated TS fixtures instead.
        "typescript_quality_test": (
            "comprehend_meets_stream_304_target_on_typescript_and_tsx_fixtures" in platform
        ),
        "typescript_edit_contract_test": (
            "edit_mode_keeps_the_1803_contract_on_repeated_typescript_structure" in platform
        ),
        "typescript_masking_test": (
            "secret_masking_survives_typescript_comprehend_and_edit" in platform
        ),
        "typescript_extension_test": (
            "comprehend_and_edit_cover_every_typescript_extension" in platform
        ),
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "unclassified_kinds": unclassified_kinds,
        "corpus_counts": corpus_counts,
        "benchmark_fixture_count": len(benchmark_fixtures),
        "languages": ["typescript", "tsx"],
        "requires_live_daemon": False,
        "expands_benchmark_suite": False,
        "path": CORE_LIB_REL_PATH,
    }


def _mdc_rule_bodies(rules: str) -> dict[str, str]:
    """Rule id -> whitespace-normalized body, parsed from the canonical `.mdc`."""
    bodies: dict[str, str] = {}
    current: str | None = None
    buffer: list[str] = []
    for line in rules.splitlines():
        if line.startswith("## "):
            if current:
                bodies[current] = " ".join(" ".join(buffer).split())
            heading = line[3:]
            current = heading.split(" — ", 1)[0].strip()
            buffer = []
            continue
        if current:
            buffer.append(line)
    if current:
        bodies[current] = " ".join(" ".join(buffer).split())
    return bodies


def _print_config(root: Path, client: str) -> tuple[bool, dict[str, Any] | None, str]:
    """Run the bridge's `--print-config <client>` and parse the snippet."""
    try:
        proc = subprocess.run(
            [
                sys.executable,
                str(root / LOCAL_BRIDGE_REL_PATH),
                "--workspace",
                str(root),
                "--print-config",
                client,
            ],
            capture_output=True,
            text=True,
            timeout=60,
            check=False,
        )
    except (OSError, subprocess.SubprocessError) as exc:
        return False, None, f"{client}: {exc}"
    if proc.returncode != 0:
        return False, None, f"{client}: exit {proc.returncode}"
    try:
        return True, json.loads(proc.stdout), proc.stdout
    except json.JSONDecodeError as exc:
        return False, None, f"{client}: {exc}"


def check_multi_client_delivery(root: Path) -> dict[str, Any]:
    """CTXPACK-2001: the discipline travels, is generated, and is billed.

    `pack_context` was always protocol-portable; the rules were not. This chunk
    guards the delivery *contract* rather than any client's behaviour: one
    canonical source generates the other channels, every client's config shape is
    printable and valid for that client, the `instructions` channel carries the
    two facts a bare client cannot infer (R1b's measured carve-out, R4's
    once-per-session prefix), the committed memory file has not drifted from the
    `.mdc`, the report bills every channel, and no snippet leaks a secret.
    """
    delivery = _read_source(root, DELIVERY_REL_PATH)
    mcp = _read_source(root, MCP_REL_PATH)
    harness = _read_source(root, HARNESS_REL_PATH)
    rules = _read_source(root, AGENT_RULES_REL_PATH)
    memory = _read_source(root, MEMORY_FILE_REL_PATH)
    doc = _read_source(root, MULTI_CLIENT_DOC_REL_PATH)
    pack = _read_source(root, PROMPT_PACK_REL_PATH)
    local_bridge = _read_source(root, LOCAL_BRIDGE_REL_PATH)
    remote_bridge = _read_source(root, REMOTE_BRIDGE_REL_PATH)

    snippets: dict[str, Any] = {}
    snippet_texts: dict[str, str] = {}
    config_errors: list[str] = []
    for client in CONFIG_CLIENTS:
        ok, parsed, text = _print_config(root, client)
        if ok and parsed is not None:
            snippets[client] = parsed
            snippet_texts[client] = text
        else:
            config_errors.append(text)

    def entry(client: str) -> dict[str, Any]:
        servers = (snippets.get(client) or {}).get("mcpServers") or {}
        return servers.get("symbotree-local") or {}

    cursor_entry = entry("cursor")
    gemini_entry = entry("gemini")
    claude_entry = entry("claude")
    generic = snippets.get("generic") or {}

    report = _load_report(root)
    channels = report.get("delivery_channels") or {}
    channel_tokens = {
        name: channels.get(f"{name}_tokens")
        for name in DELIVERY_CHANNELS
    }
    billed = report.get("packed_rules_tokens")

    # Drift: every rule body in the canonical `.mdc` must appear verbatim in the
    # generated memory file. Cheaper than re-implementing the generator here, and
    # it fails for the reason that matters — the copy stopped matching.
    mdc_bodies = _mdc_rule_bodies(rules)
    memory_normalized = " ".join(memory.split())
    drifted_rules = [
        rule_id
        for rule_id, body in mdc_bodies.items()
        if body and body not in memory_normalized
    ]

    secret_hits: list[str] = []
    for client, text in snippet_texts.items():
        for name, pattern in FORBIDDEN_SECRET_PATTERNS:
            if pattern.search(text):
                secret_hits.append(f"--print-config {client}:{name}")

    required = {
        # One source of truth, generated channels.
        "generator_exists": bool(delivery),
        "generator_reads_the_canonical_rules": 'include_str!("../../../.cursor/rules/'
        in delivery,
        "generator_emits_instructions": "pub fn mcp_instructions(" in delivery,
        "generator_emits_memory_file": "pub fn memory_file(" in delivery,
        "generator_bin_exists": (root / DELIVERY_BIN_REL_PATH).is_file(),
        "instructions_channel_wired": "crate::delivery::mcp_instructions()" in mcp,
        "memory_file_committed": bool(memory),
        "memory_file_is_generated": "generated channel: do not edit" in memory,
        "memory_file_not_drifted": not drifted_rules,
        "channels_cover_every_rule_id": all(
            rule_id in memory for rule_id in DELIVERY_RULE_IDS
        ),
        # Drift guards, by test name.
        "drift_test_present": (
            "fn every_channel_carries_every_rule_and_is_not_materially_cheaper("
            in delivery
        ),
        "cheaper_channel_guarded": "MIN_CHANNEL_TOKEN_SHARE" in delivery,
        "instructions_carry_r1b_and_r4_test": (
            "fn instructions_carry_the_measured_carve_out_and_the_prefix_rule(" in delivery
        ),
        "stale_artifact_test": (
            "fn committed_memory_file_artifact_is_not_stale(" in delivery
        ),
        "truncation_test": (
            "fn instructions_survive_the_shortest_client_truncation(" in delivery
        ),
        # Bill the worst-case client.
        "harness_reports_channels": "pub struct DeliveryChannels" in harness
        and "delivery_channel_tokens()" in harness,
        "harness_bills_the_max": "channels.billed_tokens" in harness,
        "report_reports_every_channel": all(
            isinstance(value, int) for value in channel_tokens.values()
        ),
        "report_bills_the_max": isinstance(billed, int)
        and billed == max(v for v in channel_tokens.values() if isinstance(v, int))
        if all(isinstance(v, int) for v in channel_tokens.values())
        else False,
        "report_names_the_billed_channel": channels.get("billed_channel")
        in DELIVERY_CHANNELS,
        "report_lists_rule_ids": list(channels.get("rule_ids") or [])
        == list(DELIVERY_RULE_IDS),
        "billing_test_present": (
            "fn delivery_channels_bill_the_worst_case_client(" in harness
        ),
        # Every client's config shape, emitted and valid for that client.
        "print_config_all_clients": not config_errors,
        "cursor_shape_unchanged": cursor_entry.get("command") in ("python3", "python")
        and any("${workspaceFolder}" in str(a) for a in cursor_entry.get("args") or []),
        # Gemini CLI has no `type` key and does not interpolate ${workspaceFolder}.
        # Args must be absolute host paths (`/` on POSIX, `X:\` on Windows).
        "gemini_shape_valid": bool(gemini_entry)
        and "type" not in gemini_entry
        and all(
            "${workspaceFolder}" not in str(a) for a in gemini_entry.get("args") or []
        )
        and any(
            (s := str(a)).startswith("/")
            or (len(s) >= 3 and s[1] == ":" and s[2] in "\\/")
            for a in gemini_entry.get("args") or []
        ),
        # Claude Code requires an explicit stdio type.
        "claude_shape_requires_stdio_type": claude_entry.get("type") == "stdio",
        "generic_shape_states_transport": generic.get("transport") == "stdio"
        and "auth" in generic,
        "committed_claude_config": (
            ((_load_json(root, CLAUDE_CONFIG_REL_PATH).get("mcpServers") or {}).get(
                "symbotree-local"
            )
            or {}).get("type")
            == "stdio"
        ),
        # The bridges are generic, and say so.
        "local_bridge_documents_any_client": "generic stdio MCP server" in local_bridge,
        "remote_bridge_documents_any_client": "generic stdio MCP server"
        in remote_bridge,
        "bridges_not_renamed": (root / LOCAL_BRIDGE_REL_PATH).is_file()
        and (root / REMOTE_BRIDGE_REL_PATH).is_file(),
        # Documented, copy-pasteable, per client.
        "doc_covers_every_client": bool(doc)
        and all(
            marker in doc
            for marker in ("Cursor CLI", "Gemini CLI", "Claude Code CLI", "other MCP client")
        ),
        "doc_states_no_auth_wiring": "no client-side auth wiring" in doc
        or "auth wiring" in doc,
        "prompt_pack_has_multi_client_section": "Multi-client delivery" in pack,
        # Secret hygiene across every emitted snippet.
        "no_secret_in_snippets": not secret_hits,
        "no_allow_tools_all": all(
            "SYMBOTREE_ALLOW_TOOLS=all" not in text for text in snippet_texts.values()
        ),
        # Untouched surfaces this ticket must not have grown.
        # Product MCP catalog after cinf/local-CI removal: 17 tools. Pin so
        # CTXPACK tickets still cannot sneak an 18th product tool.
        "no_new_mcp_tool": mcp.count('name: "') == 17,
        "threshold_fallbacks_unchanged": "PACK_THRESHOLD_FALLBACKS: [f64; 2] = [60.0, 40.0]"
        in _read_source(root, PLATFORM_REL_PATH),
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "config_errors": config_errors,
        "drifted_rules": drifted_rules,
        "secret_hits": secret_hits,
        "channel_tokens": channel_tokens,
        "billed_channel": channels.get("billed_channel"),
        "packed_rules_tokens": billed,
        "clients": list(CONFIG_CLIENTS),
        "requires_live_daemon": False,
        "adds_mcp_tool": False,
        "migrates_mcp_protocol": False,
        "path": DELIVERY_REL_PATH,
    }


def check_pack_path_hotpath(root: Path) -> dict[str, Any]:
    """CTXPACK-2101..2103: pack/cache hot-path cleanup contracts (static).

    No live daemon. Asserts the three measured cleanups without requiring the
    later tickets' code to be present yet — missing warm-skip / prepare-hoist
    flags stay False until those tickets land; catalog_status tracks next_open.
    """
    platform = _read_source(root, PLATFORM_REL_PATH)
    rank = _read_source(root, RANK_REL_PATH)
    stream_bench = _read_source(root, STREAM_BENCHMARK_REL_PATH)
    cache = _read_source(root, CACHE_LIB_REL_PATH)

    # Isolate pack_file_at_threshold body for the "no serialize_cached" assert.
    pack_fn = ""
    if "fn pack_file_at_threshold" in platform:
        start = platform.index("fn pack_file_at_threshold")
        # Next top-level fn after pack_file_at_threshold.
        rest = platform[start + 1 :]
        end_rel = rest.find("\nfn ")
        pack_fn = platform[start : start + 1 + end_rel] if end_rel != -1 else platform[start:]

    comprehend = ""
    if "fn pack_context_comprehend" in platform:
        start = platform.index("fn pack_context_comprehend")
        rest = platform[start + 1 :]
        end_rel = rest.find("\nfn ")
        comprehend = platform[start : start + 1 + end_rel] if end_rel != -1 else platform[start:]

    recompute = ""
    if "fn recompute_ancestor_hashes" in cache:
        start = cache.index("fn recompute_ancestor_hashes")
        rest = cache[start + 1 :]
        end_rel = rest.find("\nfn ")
        recompute = cache[start : start + 1 + end_rel] if end_rel != -1 else cache[start:]

    required = {
        "pre_had_control_flow_field": "pre_had_control_flow" in rank,
        "pre_had_func_field": "pre_had_func" in rank,
        "pre_had_serde_skip": (
            'skip_serializing_if = "std::ops::Not::not"' in rank
            and "pre_had_control_flow" in rank
        ),
        "pre_had_recorded_before_retain": (
            "pre_had_control_flow" in rank and "ranked.retain" in rank
        ),
        "pack_file_no_extra_serialize_cached": (
            "fn pack_file_at_threshold" in platform
            and "serialize_cached(" not in pack_fn
            and "serialize_ranked_cached" in pack_fn
        ),
        "pack_uses_ranked_pre_had": "ranked.pre_had_control_flow" in pack_fn,
        "benchmark_keeps_unranked_serialize": (
            "serialize_cached" in stream_bench
            and "unranked_stream_tokens" in stream_bench
        ),
        "benchmark_uses_ranked_pre_had": "ranked.pre_had_control_flow" in stream_bench,
        # CTXPACK-2102 (optional until implemented)
        "warm_skip_masked_source_hash": (
            "mask_source(&raw_source)" in comprehend
            and "source_hash" in comprehend
            and "masked_digest" in comprehend
        ),
        "warm_hit_cred_test": "secret_bearing_file_warm_hits_on_second_comprehend" in platform,
        "one_cache_outside_loop": (
            "let mut cache = open_cache" in comprehend
            and "for path in" in comprehend
            and comprehend.find("let mut cache = open_cache")
            < comprehend.find("for path in")
        ),
        # CTXPACK-2103 (optional until implemented)
        "ancestor_prepare_hoisted": (
            "let mut parent_stmt = tx.prepare" in recompute
            and recompute.find("let mut parent_stmt") < recompute.find("while let Some(node_id)")
        ),
    }
    # Soft-require every hot-path contract once CTXPACK-2103 lands.
    hard = {k: v for k, v in required.items()}
    missing = [name for name, ok in hard.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "ctxpack_2101_ok": not missing,
        "ctxpack_2102_ok": all(
            required[k]
            for k in (
                "warm_skip_masked_source_hash",
                "warm_hit_cred_test",
                "one_cache_outside_loop",
            )
        ),
        "ctxpack_2103_ok": required["ancestor_prepare_hoisted"],
        "requires_live_daemon": False,
        "path": PLATFORM_REL_PATH,
    }


def check_pack_path_graph_fuse(root: Path) -> dict[str, Any]:
    """CTXPACK-2201..2203: ranked-path graph-fuse contracts (static).

    CTXPACK-2203 closeout: 2201+2202 fuse flags plus freeze/ratchet hold are hard.
    """
    rank = _read_source(root, RANK_REL_PATH)
    epic = _read_source(
        root, "docs/project-files/08-ctxpack/CTXPACK-2200-pack-path-graph-fuse.md"
    )
    ticket_2203 = _read_source(
        root, "docs/project-files/08-ctxpack/CTXPACK-2203-graph-fuse-freeze-proof.md"
    )
    harness = _read_source(root, "crates/symbotree-daemon/src/real_repo_baseline.rs")
    session_report = root / "docs/project-files/08-ctxpack/CTXPACK-1802-session-report.json"
    manifest_lines = [
        line.strip()
        for line in _read_source(root, BENCHMARK_MANIFEST_REL_PATH).splitlines()
        if line.strip()
    ]

    ranked_fn = ""
    if "fn serialize_ranked_cached" in rank:
        start = rank.index("fn serialize_ranked_cached")
        rest = rank[start + 1 :]
        end_rel = rest.find("\npub fn ")
        if end_rel == -1:
            end_rel = rest.find("\nfn ")
        ranked_fn = rank[start : start + 1 + end_rel] if end_rel != -1 else rank[start:]

    # CTXPACK-2201: from_cache must not appear inside serialize_ranked_cached.
    single_ast = (
        "fn serialize_ranked_cached" in rank
        and "StructuralGraph::from_cache(" not in ranked_fn
        and "from_ast" in ranked_fn
        and "subtree_as_ast" in ranked_fn
        and ranked_fn.count("subtree_as_ast") == 1
    )
    # CTXPACK-2202: ranked glue fetches ASG at most once AND serialize_from_cached_root
    # no longer queries edges itself (edges are threaded in).
    serialize_src = _read_source(root, "crates/symbotree-stream/src/serialize.rs")
    from_root_fn = ""
    if "fn serialize_from_cached_root" in serialize_src:
        start = serialize_src.index("fn serialize_from_cached_root")
        rest = serialize_src[start + 1 :]
        end_rel = rest.find("\npub fn ")
        if end_rel == -1:
            end_rel = rest.find("\nfn ")
        from_root_fn = (
            serialize_src[start : start + 1 + end_rel] if end_rel != -1 else serialize_src[start:]
        )
    asg_fetches = ranked_fn.count("asg_edges(") if ranked_fn else 99
    single_asg = (
        single_ast
        and asg_fetches <= 1
        and "fn serialize_from_cached_root" in serialize_src
        and "asg_edges(" not in from_root_fn
        and "ranked_path_needs_asg" in rank
    )

    # CTXPACK-2203: STREAM-302 / STREAM-304 / CTXPACK-2002 freeze hold — I/O fuse
    # must not have rewritten damping, floor, or the ratchet gates. Public API
    # still returns HashMap<u64, f64>; dense storage ownership moved to
    # CTXPACK-2300 / pack_path_dense_pagerank (2303) — this pin is not
    # "HashMap PageRank forever".
    freeze_suite_hold = (
        single_asg
        and "damping: 0.85" in rank
        and "MIN_THRESHOLD_PRE_SYMBOLS: usize = 5" in rank
        and "SEMANTIC_ANCHOR_SCORE" in rank
        and "pub fn pagerank(" in rank
        and "HashMap<u64, f64>" in rank  # public API return type (dense is pagerank-local)
        and "fn compare_to_baseline(" in harness
        and "fn ratchet_fails_on_a_regression_and_passes_on_an_improvement(" in harness
        and session_report.is_file()
        and len(manifest_lines) == 10
        and "Complete" in epic
        and "Implemented" in ticket_2203
        and "CTXPACK-2300" in epic
        and "CTXPACK-2400" in epic
    )

    required = {
        "epic_doc_present": bool(epic) and "CTXPACK-2200" in epic,
        "serialize_ranked_cached_present": "fn serialize_ranked_cached" in rank,
        "serialize_from_cached_root_present": "fn serialize_from_cached_root" in serialize_src,
        "single_ast_materialization": single_ast,
        "single_asg_fetch": single_asg,
        "from_cache_api_retained": "fn from_cache" in rank or "pub fn from_cache" in rank,
        "freeze_suite_hold": freeze_suite_hold,
    }
    missing = [name for name, ok in required.items() if not ok]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "asg_edges_fetches_in_ranked": asg_fetches,
        "stream_304_fixture_count": len(manifest_lines),
        "ctxpack_2201_ok": required["single_ast_materialization"],
        "ctxpack_2202_ok": required["single_asg_fetch"],
        "ctxpack_2203_ok": required["freeze_suite_hold"],
        "requires_live_daemon": False,
        "path": RANK_REL_PATH,
    }


def check_pack_path_dense_pagerank(root: Path) -> dict[str, Any]:
    """CTXPACK-2301..2303: dense PageRank contracts (static).

    CTXPACK-2303 closeout: design + dense impl + freeze/ratchet hold are hard.
    Equality mode ratified: bit-identical dense 0..n baseline (ε fallback unused).
    """
    rank = _read_source(root, RANK_REL_PATH)
    epic = _read_source(
        root, "docs/project-files/08-ctxpack/CTXPACK-2300-dense-pagerank.md"
    )
    ticket_2301 = _read_source(
        root, "docs/project-files/08-ctxpack/CTXPACK-2301-dense-adjacency-design.md"
    )
    ticket_2302 = _read_source(
        root, "docs/project-files/08-ctxpack/CTXPACK-2302-dense-pagerank-impl.md"
    )
    ticket_2303 = _read_source(
        root, "docs/project-files/08-ctxpack/CTXPACK-2303-dense-pagerank-freeze-proof.md"
    )
    tickets = _read_source(root, TICKETS_REL_PATH)
    harness = _read_source(root, "crates/symbotree-daemon/src/real_repo_baseline.rs")
    session_report = root / "docs/project-files/08-ctxpack/CTXPACK-1802-session-report.json"
    manifest_lines = [
        line.strip()
        for line in _read_source(root, BENCHMARK_MANIFEST_REL_PATH).splitlines()
        if line.strip()
    ]

    def status_of(ticket_id: str) -> str | None:
        match = re.search(
            rf"- id: {re.escape(ticket_id)}\n(?:(?!\s*- id: ).*\n)*?        status: (\w+)",
            tickets,
        )
        return match.group(1) if match else None

    status_2301 = status_of("CTXPACK-2301")
    status_2302 = status_of("CTXPACK-2302")
    status_2303 = status_of("CTXPACK-2303")

    # Historical name: densification was deferred until 2302. After 2302,
    # densified pagerank-local storage is allowed; this pin must NOT imply
    # "HashMap PageRank forever". Freeze ownership is freeze_suite_dense_hold.
    hashmap_until_2302 = (
        status_2302 == "implemented"
        or (
            "pub fn pagerank(" in rank
            and "HashMap<u64, f64>" in rank
            and "adjacency: HashMap<u64, Vec<u64>>" in rank
        )
    )
    # Hard once 2301 lands: design doc names CSR layout, freeze contract, and
    # measured before-state counters (acceptance currency).
    ticket_2301_l = ticket_2301.lower()
    ticket_2303_l = ticket_2303.lower()
    design_spike = (
        bool(ticket_2301)
        and "HashMap" in ticket_2301
        and "freeze" in ticket_2301_l
        and ("counter" in ticket_2301_l or "alloc" in ticket_2301_l)
        and ("CSR" in ticket_2301 or "offsets" in ticket_2301)
        and "bit-identical" in ticket_2301_l
        and ("before-state" in ticket_2301_l or "before state" in ticket_2301_l)
        and ("1771" in ticket_2301 or "hashmap_constructs" in ticket_2301_l)
        and status_2301 == "implemented"
        and "Implemented" in ticket_2301
    )
    # Hard once 2302 lands: dense CSR inbound + Vec ping-pong; public API kept.
    dense_impl = (
        status_2302 == "implemented"
        and "pub fn pagerank(" in rank
        and "HashMap<u64, f64>" in rank
        and "Implemented" in ticket_2302
        and (
            ("inbound_off" in rank and "Vec<f64>" in rank)
            or "inbound_adj" in rank
            or ("csr" in rank.lower() and "Vec<f64>" in rank)
        )
    )
    # Hard once 2303 lands: freeze / ratchet / bit-identical ratification / epic close.
    freeze_dense_hold = (
        status_2301 == "implemented"
        and status_2302 == "implemented"
        and status_2303 == "implemented"
        and dense_impl
        and "damping: 0.85" in rank
        and "MIN_THRESHOLD_PRE_SYMBOLS: usize = 5" in rank
        and "SEMANTIC_ANCHOR_SCORE" in rank
        and "ctxpack_2302_dense_vs_hashmap_equality_on_stream_304" in rank
        and "fn compare_to_baseline(" in harness
        and "fn ratchet_fails_on_a_regression_and_passes_on_an_improvement(" in harness
        and session_report.is_file()
        and len(manifest_lines) == 10
        and "Complete" in epic
        and "Implemented" in ticket_2303
        and "bit-identical" in ticket_2303_l
        and "ratif" in ticket_2303_l
        and "10/10" in ticket_2303
        and "CTXPACK-2400" in epic  # still parked
    )

    required = {
        "epic_doc_present": bool(epic) and "CTXPACK-2300" in epic,
        "ticket_docs_present": bool(ticket_2301)
        and bool(ticket_2302)
        and bool(ticket_2303),
        "phase21_catalog_present": "epic: CTXPACK-2300" in tickets
        and status_2301 is not None
        and status_2302 is not None
        and status_2303 is not None,
        "hashmap_pagerank_until_2302": hashmap_until_2302,
        "stream_302_pins_present": "damping: 0.85" in rank
        and "MIN_THRESHOLD_PRE_SYMBOLS: usize = 5" in rank
        and "SEMANTIC_ANCHOR_SCORE" in rank
        and "pub fn pagerank(" in rank,
        "ctxpack_2400_parked": "CTXPACK-2400" in epic,
        "no_mcp_allowlist_widen_in_epic": "autonomy-edge" in epic.lower()
        or "SYMBOTREE_ALLOW_TOOLS=all" in epic,
        "design_spike_landed": design_spike,
        "dense_pagerank_implemented": dense_impl,
        "freeze_suite_dense_hold": freeze_dense_hold,
    }
    # Soft until tickets land: design / impl / freeze closeout.
    soft = {
        "design_spike_landed",
        "dense_pagerank_implemented",
        "freeze_suite_dense_hold",
    }
    if status_2301 == "implemented":
        soft.discard("design_spike_landed")
    if status_2302 == "implemented":
        soft.discard("dense_pagerank_implemented")
    if status_2303 == "implemented":
        soft.discard("freeze_suite_dense_hold")

    missing = [name for name, ok in required.items() if not ok and name not in soft]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "soft": sorted(soft),
        "status_2301": status_2301,
        "status_2302": status_2302,
        "status_2303": status_2303,
        "stream_304_fixture_count": len(manifest_lines),
        "ctxpack_2301_ok": required["design_spike_landed"]
        if status_2301 == "implemented"
        else required["epic_doc_present"] and required["ticket_docs_present"],
        "ctxpack_2302_ok": required["dense_pagerank_implemented"],
        "ctxpack_2303_ok": required["freeze_suite_dense_hold"],
        "requires_live_daemon": False,
        "path": RANK_REL_PATH,
    }


def check_heal_path_surgery_install(root: Path) -> dict[str, Any]:
    """CTXPACK-2401..2403: surgical heal-path cache install contracts (static).

    CTXPACK-2403 closeout: architecture + surgical commit + freeze hold are hard.
    Freeze pins ratified under shipped single-target Replace surgical commit;
    after-state currency cited from CTXPACK-2402 (install=1, upsert=0, deleted=56).
    """
    rollback = _read_source(root, "crates/symbotree-decoder/src/rollback.rs")
    cache_lib = _read_source(root, "crates/symbotree-cache/src/lib.rs")
    epic = _read_source(
        root, "docs/project-files/08-ctxpack/CTXPACK-2400-surgical-heal-cache-install.md"
    )
    ticket_2401 = _read_source(
        root, "docs/project-files/08-ctxpack/CTXPACK-2401-heal-loop-architecture.md"
    )
    ticket_2402 = _read_source(
        root, "docs/project-files/08-ctxpack/CTXPACK-2402-surgical-commit-impl.md"
    )
    ticket_2403 = _read_source(
        root, "docs/project-files/08-ctxpack/CTXPACK-2403-surgical-commit-freeze.md"
    )
    tickets = _read_source(root, TICKETS_REL_PATH)
    before_state_test = root / "crates/symbotree-decoder/tests/ctxpack_2401_before_state.rs"
    after_state_test = root / "crates/symbotree-decoder/tests/ctxpack_2402_after_state.rs"
    after_state_src = _read_source(
        root, "crates/symbotree-decoder/tests/ctxpack_2402_after_state.rs"
    )

    def status_of(ticket_id: str) -> str | None:
        match = re.search(
            rf"- id: {re.escape(ticket_id)}\n(?:(?!\s*- id: ).*\n)*?        status: (\w+)",
            tickets,
        )
        return match.group(1) if match else None

    status_2401 = status_of("CTXPACK-2401")
    status_2402 = status_of("CTXPACK-2402")
    status_2403 = status_of("CTXPACK-2403")

    ticket_2401_l = ticket_2401.lower()
    ticket_2403_l = ticket_2403.lower()
    # Hard once 2401 lands: architecture doc + measured before-state + no rewrite.
    design_spike = (
        bool(ticket_2401)
        and "Implemented" in ticket_2401
        and status_2401 == "implemented"
        and ("before-state" in ticket_2401_l or "before state" in ticket_2401_l)
        and ("197" in ticket_2401 or "nodes_deleted" in ticket_2401_l)
        and ("56" in ticket_2401 or "surgical" in ticket_2401_l)
        and ("legality" in ticket_2401_l or "install_subtree" in ticket_2401)
        and "freeze" in ticket_2401_l
        and before_state_test.is_file()
        and "CacheWriteChurnSnapshot" in cache_lib
        and "take_last_cache_write_churn" in cache_lib
        # Honesty pin: 2401 must not rewrite commit off upsert_parse yet.
        and "upsert_parse" in rollback
        and "fn commit(" in rollback
    )
    # Soft until 2402: surgical commit prefers install_subtree on the heal path.
    surgical_impl = (
        status_2402 == "implemented"
        and "Implemented" in ticket_2402
        and "install_subtree" in rollback
        and "commit_cache_surgical" in rollback
        and "update_source_hash" in cache_lib
        and after_state_test.is_file()
    )
    # Hard once 2403 lands: freeze suites + after-state currency + epic complete.
    freeze_hold = (
        status_2401 == "implemented"
        and status_2402 == "implemented"
        and status_2403 == "implemented"
        and surgical_impl
        and "Complete" in epic
        and "Implemented" in ticket_2403
        and "fidelity" in ticket_2403_l
        and "merkle" in ticket_2403_l
        and "rollback" in ticket_2403_l
        and ("mvcc" in ticket_2403_l or "CAS" in ticket_2403)
        and "ratif" in ticket_2403_l
        # After-state currency from 2402 must be cited and still asserted.
        and "install_subtree_count" in after_state_src
        and "full_upsert_count" in after_state_src
        and "verify_merkle" in after_state_src
        and ("nodes_deleted" in ticket_2403_l or "56" in ticket_2403)
        and ("0" in ticket_2403 and "1" in ticket_2403)
        and (
            (root / "crates/symbotree-decoder/tests/strict_fidelity.rs").is_file()
            and (root / "crates/symbotree-decoder/tests/ast_memory_rollback.rs").is_file()
            and (root / "crates/symbotree-decoder/tests/subtree_surgery.rs").is_file()
            and (root / "crates/symbotree-decoder/tests/topo_dag_lock.rs").is_file()
            and (root / "crates/symbotree-cache/tests/mvcc_concurrency.rs").is_file()
        )
        # Honesty: do not open CTXPACK-2500; park Excise/Inject planner.
        and ("CTXPACK-2500" in ticket_2403 or "2500" in ticket_2403)
        and ("park" in ticket_2403_l or "out of scope" in ticket_2403_l)
        and ("excise" in ticket_2403_l or "inject" in ticket_2403_l)
    )

    required = {
        "epic_doc_present": bool(epic) and "CTXPACK-2400" in epic,
        "ticket_docs_present": bool(ticket_2401)
        and bool(ticket_2402)
        and bool(ticket_2403),
        "phase22_catalog_present": "epic: CTXPACK-2400" in tickets
        and status_2401 is not None
        and status_2402 is not None
        and status_2403 is not None,
        "install_subtree_primitive_present": "fn install_subtree(" in cache_lib
        or "pub fn install_subtree(" in cache_lib,
        "commit_still_upserts_until_2402": status_2402 == "implemented"
        or ("upsert_parse" in rollback and "fn commit(" in rollback),
        "no_mcp_allowlist_widen_in_epic": "autonomy-edge" in epic.lower()
        or "SYMBOTREE_ALLOW_TOOLS=all" in epic,
        "no_pack_context_reopen": "pack_context" in epic.lower()
        and ("not" in epic.lower() or "does **not**" in epic or "does not" in epic.lower()),
        "design_spike_landed": design_spike,
        "surgical_commit_implemented": surgical_impl,
        "freeze_suite_surgery_hold": freeze_hold,
    }
    soft = {
        "design_spike_landed",
        "surgical_commit_implemented",
        "freeze_suite_surgery_hold",
    }
    if status_2401 == "implemented":
        soft.discard("design_spike_landed")
    if status_2402 == "implemented":
        soft.discard("surgical_commit_implemented")
    if status_2403 == "implemented":
        soft.discard("freeze_suite_surgery_hold")

    missing = [name for name, ok in required.items() if not ok and name not in soft]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "soft": sorted(soft),
        "status_2401": status_2401,
        "status_2402": status_2402,
        "status_2403": status_2403,
        "ctxpack_2401_ok": required["design_spike_landed"]
        if status_2401 == "implemented"
        else required["epic_doc_present"] and required["ticket_docs_present"],
        "ctxpack_2402_ok": required["surgical_commit_implemented"],
        "ctxpack_2403_ok": required["freeze_suite_surgery_hold"],
        "requires_live_daemon": False,
        "path": "crates/symbotree-decoder/src/rollback.rs",
    }


def check_heal_path_install_planner(root: Path) -> dict[str, Any]:
    """CTXPACK-2501..2503: Excise/Inject/LCA install planner contracts (static).

    CTXPACK-2501: architecture + before-state hard; planner rewrite / freeze soft.
    """
    rollback = _read_source(root, "crates/symbotree-decoder/src/rollback.rs")
    epic = _read_source(
        root,
        "docs/project-files/08-ctxpack/CTXPACK-2500-excise-inject-lca-install-planner.md",
    )
    ticket_2501 = _read_source(
        root, "docs/project-files/08-ctxpack/CTXPACK-2501-install-planner-architecture.md"
    )
    ticket_2502 = _read_source(
        root, "docs/project-files/08-ctxpack/CTXPACK-2502-install-planner-impl.md"
    )
    ticket_2503 = _read_source(
        root, "docs/project-files/08-ctxpack/CTXPACK-2503-install-planner-freeze.md"
    )
    tickets = _read_source(root, TICKETS_REL_PATH)
    before_state_test = root / "crates/symbotree-decoder/tests/ctxpack_2501_before_state.rs"
    before_state_src = _read_source(
        root, "crates/symbotree-decoder/tests/ctxpack_2501_before_state.rs"
    )
    after_state_test = root / "crates/symbotree-decoder/tests/ctxpack_2502_after_state.rs"
    after_state_src = _read_source(
        root, "crates/symbotree-decoder/tests/ctxpack_2502_after_state.rs"
    )

    def status_of(ticket_id: str) -> str | None:
        match = re.search(
            rf"- id: {re.escape(ticket_id)}\n(?:(?!\s*- id: ).*\n)*?        status: (\w+)",
            tickets,
        )
        return match.group(1) if match else None

    status_2501 = status_of("CTXPACK-2501")
    status_2502 = status_of("CTXPACK-2502")
    status_2503 = status_of("CTXPACK-2503")

    ticket_2501_l = ticket_2501.lower()
    # Hard once 2501 lands: architecture + measured F2 before-state + no rewrite.
    design_spike = (
        bool(ticket_2501)
        and "Implemented" in ticket_2501
        and status_2501 == "implemented"
        and ("before-state" in ticket_2501_l or "before state" in ticket_2501_l)
        and ("197" in ticket_2501 or "nodes_deleted" in ticket_2501_l)
        and ("legality" in ticket_2501_l or "l3b" in ticket_2501_l or "l3c" in ticket_2501_l)
        and ("excise" in ticket_2501_l and "inject" in ticket_2501_l)
        and "freeze" in ticket_2501_l
        and before_state_test.is_file()
        and "full_upsert_count" in before_state_src
        and "multi_intent" in before_state_src
        and "Excise" in before_state_src
        and "Inject" in before_state_src
        # Honesty pin: 2501 must not extend surgical surface yet.
        and "commit_cache_surgical" in rollback
        and "single-target Replace" in rollback
    )
    # Soft until 2502: planner prefers N× / LCA install beyond Replace-only.
    planner_impl = (
        status_2502 == "implemented"
        and "Implemented" in ticket_2502
        and after_state_test.is_file()
        and "install_subtree_count" in after_state_src
        and "full_upsert_count" in after_state_src
        and (
            "L3b" in after_state_src
            or "l3b" in after_state_src.lower()
            or "disjoint" in after_state_src.lower()
            or "L3c" in after_state_src
            or "lca" in after_state_src.lower()
        )
        and (
            "L3b" in rollback
            or "l3b" in rollback.lower()
            or "disjoint" in rollback.lower()
            or "lca" in rollback.lower()
            or "L3c" in rollback
        )
    )
    # Soft until 2503: freeze hold under new install shapes.
    # Hard once 2503 lands: freeze suites + after-state currency + epic complete.
    ticket_2503_l = ticket_2503.lower()
    freeze_hold = (
        status_2501 == "implemented"
        and status_2502 == "implemented"
        and status_2503 == "implemented"
        and planner_impl
        and "Complete" in epic
        and "Implemented" in ticket_2503
        and "fidelity" in ticket_2503_l
        and "merkle" in ticket_2503_l
        and "rollback" in ticket_2503_l
        and ("mvcc" in ticket_2503_l or "CAS" in ticket_2503)
        and "ratif" in ticket_2503_l
        # After-state currency from 2502 must be cited and still asserted.
        and "install_subtree_count" in after_state_src
        and "full_upsert_count" in after_state_src
        and "verify_merkle" in after_state_src
        and ("nodes_deleted" in ticket_2503_l or "56" in ticket_2503)
        and ("0" in ticket_2503 and "1" in ticket_2503)
        and (
            (root / "crates/symbotree-decoder/tests/strict_fidelity.rs").is_file()
            and (root / "crates/symbotree-decoder/tests/ast_memory_rollback.rs").is_file()
            and (root / "crates/symbotree-decoder/tests/subtree_surgery.rs").is_file()
            and (root / "crates/symbotree-decoder/tests/topo_dag_lock.rs").is_file()
            and (root / "crates/symbotree-cache/tests/mvcc_concurrency.rs").is_file()
        )
        # Honesty: do not invent CTXPACK-2600; document remaining F2; no root install.
        and ("CTXPACK-2600" in ticket_2503 or "2600" in ticket_2503)
        and ("park" in ticket_2503_l or "out of scope" in ticket_2503_l)
        and ("f2" in ticket_2503_l or "root" in ticket_2503_l)
        and (
            "do **not**" in ticket_2503_l
            or "do not" in ticket_2503_l
            or "not ratified" in ticket_2503_l
        )
    )

    required = {
        "epic_doc_present": bool(epic) and "CTXPACK-2500" in epic,
        "ticket_docs_present": bool(ticket_2501)
        and bool(ticket_2502)
        and bool(ticket_2503),
        "phase23_catalog_present": "epic: CTXPACK-2500" in tickets
        and status_2501 is not None
        and status_2502 is not None
        and status_2503 is not None,
        "no_mcp_allowlist_widen_in_epic": "autonomy-edge" in epic.lower()
        or "SYMBOTREE_ALLOW_TOOLS=all" in epic,
        "no_pack_context_reopen": "pack_context" in epic.lower()
        and ("not" in epic.lower() or "does **not**" in epic or "does not" in epic.lower()),
        "design_spike_landed": design_spike,
        "planner_implemented": planner_impl,
        "freeze_suite_planner_hold": freeze_hold,
        # Honesty: Replace surgical path still present; F2 refuse still in source
        # until 2502 lands.
        "replace_surgical_path_preserved": "commit_cache_surgical" in rollback
        and "install_subtree" in rollback,
    }
    soft = {
        "design_spike_landed",
        "planner_implemented",
        "freeze_suite_planner_hold",
    }
    if status_2501 == "implemented":
        soft.discard("design_spike_landed")
    if status_2502 == "implemented":
        soft.discard("planner_implemented")
    if status_2503 == "implemented":
        soft.discard("freeze_suite_planner_hold")

    missing = [name for name, ok in required.items() if not ok and name not in soft]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "soft": sorted(soft),
        "status_2501": status_2501,
        "status_2502": status_2502,
        "status_2503": status_2503,
        "ctxpack_2501_ok": required["design_spike_landed"]
        if status_2501 == "implemented"
        else required["epic_doc_present"] and required["ticket_docs_present"],
        "ctxpack_2502_ok": required["planner_implemented"],
        "ctxpack_2503_ok": required["freeze_suite_planner_hold"],
        "requires_live_daemon": False,
        "path": "crates/symbotree-decoder/src/rollback.rs",
    }


def check_heal_path_root_child_install(root: Path) -> dict[str, Any]:
    """CTXPACK-2601..2603: root-child (L3d/L3e) F2 closeout contracts (static).

    CTXPACK-2601: architecture + before-state hard; L3d/L3e rewrite / freeze soft.
    """
    rollback = _read_source(root, "crates/symbotree-decoder/src/rollback.rs")
    epic = _read_source(
        root,
        "docs/project-files/08-ctxpack/CTXPACK-2600-root-child-surgical-install.md",
    )
    ticket_2601 = _read_source(
        root, "docs/project-files/08-ctxpack/CTXPACK-2601-root-child-architecture.md"
    )
    ticket_2602 = _read_source(
        root, "docs/project-files/08-ctxpack/CTXPACK-2602-root-child-impl.md"
    )
    ticket_2603 = _read_source(
        root, "docs/project-files/08-ctxpack/CTXPACK-2603-root-child-freeze.md"
    )
    tickets = _read_source(root, TICKETS_REL_PATH)
    before_state_test = root / "crates/symbotree-decoder/tests/ctxpack_2601_before_state.rs"
    before_state_src = _read_source(
        root, "crates/symbotree-decoder/tests/ctxpack_2601_before_state.rs"
    )
    after_state_test = root / "crates/symbotree-decoder/tests/ctxpack_2602_after_state.rs"
    after_state_src = _read_source(
        root, "crates/symbotree-decoder/tests/ctxpack_2602_after_state.rs"
    )

    def status_of(ticket_id: str) -> str | None:
        match = re.search(
            rf"- id: {re.escape(ticket_id)}\n(?:(?!\s*- id: ).*\n)*?        status: (\w+)",
            tickets,
        )
        return match.group(1) if match else None

    status_2601 = status_of("CTXPACK-2601")
    status_2602 = status_of("CTXPACK-2602")
    status_2603 = status_of("CTXPACK-2603")

    ticket_2601_l = ticket_2601.lower()
    # Hard once 2601 lands: architecture + measured R1/R2 before-state + no rewrite
    # at 2601 time. After 2602, L3d/L3e appear in rollback.rs (expected).
    honesty_no_l3d_yet = "L3d" not in rollback
    if status_2602 == "implemented":
        honesty_no_l3d_yet = True  # 2602 may (must) extend surgical surface
    design_spike = (
        bool(ticket_2601)
        and "Implemented" in ticket_2601
        and status_2601 == "implemented"
        and ("before-state" in ticket_2601_l or "before state" in ticket_2601_l)
        and ("197" in ticket_2601 or "nodes_deleted" in ticket_2601_l)
        and ("l3d" in ticket_2601_l and "l3e" in ticket_2601_l)
        and ("excise" in ticket_2601_l and "inject" in ticket_2601_l)
        and "freeze" in ticket_2601_l
        and ("root-child" in ticket_2601_l or "root child" in ticket_2601_l)
        and before_state_test.is_file()
        and "full_upsert_count" in before_state_src
        and "root_excise" in before_state_src
        and "Inject" in before_state_src
        # Honesty pin: 2601 must not extend surgical surface until 2602 lands.
        and "commit_cache_surgical" in rollback
        and "root-level install not ratified" in rollback
        and honesty_no_l3d_yet
    )
    # Soft until 2602: L3d/L3e root-child install beyond F3 refuse.
    planner_impl = (
        status_2602 == "implemented"
        and "Implemented" in ticket_2602
        and after_state_test.is_file()
        and "install_subtree_count" in after_state_src
        and "full_upsert_count" in after_state_src
        and (
            "L3d" in after_state_src
            or "l3d" in after_state_src.lower()
            or "root_child" in after_state_src.lower()
            or "L3e" in after_state_src
        )
        and (
            "L3d" in rollback
            or "l3d" in rollback.lower()
            or "root-child" in rollback.lower()
            or "root_child" in rollback.lower()
        )
    )
    # Soft until 2603: freeze hold under L3d/L3e.
    # Hard once 2603 lands: freeze suites + after-state currency + epic complete.
    ticket_2603_l = ticket_2603.lower()
    freeze_suite = root / "crates/symbotree-decoder/tests/ctxpack_2603_freeze.rs"
    freeze_suite_src = _read_source(
        root, "crates/symbotree-decoder/tests/ctxpack_2603_freeze.rs"
    )
    freeze_hold = (
        status_2601 == "implemented"
        and status_2602 == "implemented"
        and status_2603 == "implemented"
        and planner_impl
        and "Complete" in epic
        and "Implemented" in ticket_2603
        and "fidelity" in ticket_2603_l
        and "merkle" in ticket_2603_l
        and "rollback" in ticket_2603_l
        and ("mvcc" in ticket_2603_l or "CAS" in ticket_2603)
        # After-state currency from 2602 must be cited and still asserted.
        and freeze_suite.is_file()
        and "install_subtree_count" in freeze_suite_src
        and "full_upsert_count" in freeze_suite_src
        and "verify_merkle" in freeze_suite_src
        and ("nodes_deleted" in ticket_2603_l or "29" in ticket_2603)
        and ("56" in ticket_2603 and "76" in ticket_2603)
        and (
            (root / "crates/symbotree-decoder/tests/strict_fidelity.rs").is_file()
            and (root / "crates/symbotree-decoder/tests/ast_memory_rollback.rs").is_file()
            and (root / "crates/symbotree-decoder/tests/subtree_surgery.rs").is_file()
            and (root / "crates/symbotree-decoder/tests/topo_dag_lock.rs").is_file()
            and (root / "crates/symbotree-cache/tests/mvcc_concurrency.rs").is_file()
        )
        # Honesty: do not invent CTXPACK-2700; R3 F2 held; no naive root DoD.
        and ("CTXPACK-2700" in ticket_2603 or "2700" in ticket_2603)
        and ("park" in ticket_2603_l or "out of scope" in ticket_2603_l)
        and (
            "do **not**" in ticket_2603_l
            or "do not" in ticket_2603_l
            or "not ratified" in ticket_2603_l
        )
        and (
            "overlapping install roots without containment" in freeze_suite_src
            or "R3" in freeze_suite_src
        )
    )

    required = {
        "epic_doc_present": bool(epic) and "CTXPACK-2600" in epic,
        "ticket_docs_present": bool(ticket_2601)
        and bool(ticket_2602)
        and bool(ticket_2603),
        "phase24_catalog_present": "epic: CTXPACK-2600" in tickets
        and status_2601 is not None
        and status_2602 is not None
        and status_2603 is not None,
        "no_mcp_allowlist_widen_in_epic": "autonomy-edge" in epic.lower()
        or "SYMBOTREE_ALLOW_TOOLS=all" in epic,
        "no_pack_context_reopen": "pack_context" in epic.lower()
        and ("not" in epic.lower() or "does **not**" in epic or "does not" in epic.lower()),
        "no_naive_root_install_as_dod": "whole-file root" in ticket_2601_l
        or "naive" in ticket_2601_l
        or "not ratified" in ticket_2601_l
        or "reject" in ticket_2601_l,
        "design_spike_landed": design_spike,
        "planner_implemented": planner_impl,
        "freeze_suite_root_child_hold": freeze_hold,
        "f3_refuse_still_present_until_2602": "root-level install not ratified" in rollback,
    }
    soft = {
        "design_spike_landed",
        "planner_implemented",
        "freeze_suite_root_child_hold",
    }
    if status_2601 == "implemented":
        soft.discard("design_spike_landed")
    if status_2602 == "implemented":
        soft.discard("planner_implemented")
        # After 2602, F3 refuse text may change; drop honesty-until-2602 hard pin.
        soft.add("f3_refuse_still_present_until_2602")
    if status_2603 == "implemented":
        soft.discard("freeze_suite_root_child_hold")
        # Freeze closeout: refuse string still held; soft set empty for this chunk.
        soft.discard("f3_refuse_still_present_until_2602")

    missing = [name for name, ok in required.items() if not ok and name not in soft]
    return {
        "ok": not missing,
        "skipped": False,
        "required": required,
        "missing": missing,
        "soft": sorted(soft),
        "status_2601": status_2601,
        "status_2602": status_2602,
        "status_2603": status_2603,
        "ctxpack_2601_ok": required["design_spike_landed"]
        if status_2601 == "implemented"
        else required["epic_doc_present"] and required["ticket_docs_present"],
        "ctxpack_2602_ok": required["planner_implemented"],
        "ctxpack_2603_ok": required["freeze_suite_root_child_hold"],
        "requires_live_daemon": False,
        "path": "crates/symbotree-decoder/src/rollback.rs",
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
        "ctxpack_1804_implemented": False,
        "ctxpack_1900_epic_present": False,
        "ctxpack_1901_implemented": False,
        "ctxpack_1905_implemented": False,
        "ctxpack_2000_epic_present": False,
        "ctxpack_2001_implemented": False,
        "ctxpack_2002_implemented": False,
        "ctxpack_2003_implemented": False,
        "ctxpack_2100_epic_present": False,
        "ctxpack_2101_implemented": False,
        "ctxpack_2102_implemented": False,
        "ctxpack_2103_implemented": False,
        "ctxpack_2200_epic_present": False,
        "ctxpack_2201_implemented": False,
        "ctxpack_2202_implemented": False,
        "ctxpack_2203_implemented": False,
        "ctxpack_2300_epic_present": False,
        "ctxpack_2301_present": False,
        "ctxpack_2302_present": False,
        "ctxpack_2303_present": False,
        "ctxpack_2400_epic_present": False,
        "ctxpack_2401_present": False,
        "ctxpack_2401_implemented": False,
        "ctxpack_2402_present": False,
        "ctxpack_2402_implemented": False,
        "ctxpack_2403_present": False,
        "ctxpack_2403_implemented": False,
        "ctxpack_2500_epic_present": False,
        "ctxpack_2501_present": False,
        "ctxpack_2501_implemented": False,
        "ctxpack_2502_present": False,
        "ctxpack_2502_implemented": False,
        "ctxpack_2503_present": False,
        "ctxpack_2503_implemented": False,
        "ctxpack_2600_epic_present": False,
        "ctxpack_2601_present": False,
        "ctxpack_2601_implemented": False,
        "ctxpack_2602_present": False,
        "ctxpack_2602_implemented": False,
        "ctxpack_2603_present": False,
        "ctxpack_2603_implemented": False,
        "epic_prior_tickets_implemented": False,
        "benchmark_fixtures_present": benchmark_dir.is_dir(),
    }
    next_open: str | None = None
    if tickets_path.is_file():
        text = tickets_path.read_text(encoding="utf-8")

        def status_of(ticket_id: str) -> str | None:
            match = re.search(
                rf"- id: {re.escape(ticket_id)}\n(?:(?!\s*- id: ).*\n)*?        status: (\w+)",
                text,
            )
            return match.group(1) if match else None

        required["ctxpack_1801_implemented"] = status_of("CTXPACK-1801") == "implemented"
        required["ctxpack_1802_present"] = status_of("CTXPACK-1802") is not None
        required["ctxpack_1803_implemented"] = status_of("CTXPACK-1803") == "implemented"
        required["ctxpack_1804_implemented"] = status_of("CTXPACK-1804") == "implemented"
        # CTXPACK-1900 continues the epic; its tickets carry the new epic id.
        required["ctxpack_1900_epic_present"] = "epic: CTXPACK-1900" in text
        required["ctxpack_1901_implemented"] = status_of("CTXPACK-1901") == "implemented"
        required["ctxpack_1905_implemented"] = status_of("CTXPACK-1905") == "implemented"
        # CTXPACK-2000 continues it again, and closes with CTXPACK-2003.
        required["ctxpack_2000_epic_present"] = "epic: CTXPACK-2000" in text
        required["ctxpack_2001_implemented"] = status_of("CTXPACK-2001") == "implemented"
        required["ctxpack_2002_implemented"] = status_of("CTXPACK-2002") == "implemented"
        required["ctxpack_2003_implemented"] = status_of("CTXPACK-2003") == "implemented"
        # CTXPACK-2100 pack/cache hot-path cleanup (closed).
        required["ctxpack_2100_epic_present"] = "epic: CTXPACK-2100" in text
        required["ctxpack_2101_implemented"] = status_of("CTXPACK-2101") == "implemented"
        required["ctxpack_2102_implemented"] = status_of("CTXPACK-2102") == "implemented"
        required["ctxpack_2103_implemented"] = status_of("CTXPACK-2103") == "implemented"
        # CTXPACK-2200 graph fuse (closed).
        required["ctxpack_2200_epic_present"] = "epic: CTXPACK-2200" in text
        required["ctxpack_2201_implemented"] = status_of("CTXPACK-2201") == "implemented"
        required["ctxpack_2202_implemented"] = status_of("CTXPACK-2202") == "implemented"
        required["ctxpack_2203_implemented"] = status_of("CTXPACK-2203") == "implemented"
        # CTXPACK-2300 dense PageRank (complete after CTXPACK-2303).
        required["ctxpack_2300_epic_present"] = "epic: CTXPACK-2300" in text
        required["ctxpack_2301_present"] = status_of("CTXPACK-2301") is not None
        required["ctxpack_2302_present"] = status_of("CTXPACK-2302") is not None
        required["ctxpack_2303_present"] = status_of("CTXPACK-2303") is not None
        # CTXPACK-2400 surgical heal-path install (complete after CTXPACK-2403).
        required["ctxpack_2400_epic_present"] = "epic: CTXPACK-2400" in text
        required["ctxpack_2401_present"] = status_of("CTXPACK-2401") is not None
        required["ctxpack_2401_implemented"] = status_of("CTXPACK-2401") == "implemented"
        required["ctxpack_2402_present"] = status_of("CTXPACK-2402") is not None
        required["ctxpack_2402_implemented"] = status_of("CTXPACK-2402") == "implemented"
        required["ctxpack_2403_present"] = status_of("CTXPACK-2403") is not None
        required["ctxpack_2403_implemented"] = status_of("CTXPACK-2403") == "implemented"
        # CTXPACK-2500 Excise/Inject/LCA install planner (open after product ask).
        required["ctxpack_2500_epic_present"] = "epic: CTXPACK-2500" in text
        required["ctxpack_2501_present"] = status_of("CTXPACK-2501") is not None
        required["ctxpack_2501_implemented"] = status_of("CTXPACK-2501") == "implemented"
        required["ctxpack_2502_present"] = status_of("CTXPACK-2502") is not None
        required["ctxpack_2502_implemented"] = status_of("CTXPACK-2502") == "implemented"
        required["ctxpack_2503_present"] = status_of("CTXPACK-2503") is not None
        required["ctxpack_2503_implemented"] = status_of("CTXPACK-2503") == "implemented"
        # CTXPACK-2600 root-child F2 closeout (open after architect/product ask).
        required["ctxpack_2600_epic_present"] = "epic: CTXPACK-2600" in text
        required["ctxpack_2601_present"] = status_of("CTXPACK-2601") is not None
        required["ctxpack_2601_implemented"] = status_of("CTXPACK-2601") == "implemented"
        required["ctxpack_2602_present"] = status_of("CTXPACK-2602") is not None
        required["ctxpack_2602_implemented"] = status_of("CTXPACK-2602") == "implemented"
        required["ctxpack_2603_present"] = status_of("CTXPACK-2603") is not None
        required["ctxpack_2603_implemented"] = status_of("CTXPACK-2603") == "implemented"
        pending_ctxpack = re.findall(
            r"- id: (CTXPACK-\d+)\n(?:(?!\s*- id: ).*\n)*?        status: (?!implemented)\w+",
            text,
        )
        next_open = pending_ctxpack[0] if pending_ctxpack else None
        prior_missing = []
        for prefix in ("AUTONOMY-15", "SELFOPT-17"):
            pending = re.findall(
                rf"- id: ({re.escape(prefix)}\d+)\n(?:(?!\s*- id: ).*\n)*?        status: (?!implemented)\w+",
                text,
            )
            prior_missing.extend(pending)
        # Hosted MCP epic only (CLOUD-1601..1606). Phase 28 E4 (CLOUD-1607+)
        # is a product-asked successor and must not reopen CTXPACK priors.
        prior_missing.extend(
            re.findall(
                r"- id: (CLOUD-160[1-6])\n(?:(?!\s*- id: ).*\n)*?"
                r"        status: (?!implemented)\w+",
                text,
            )
        )
        required["epic_prior_tickets_implemented"] = not prior_missing
    missing = [name for name, ok in required.items() if not ok]
    # Soft-fail: 2502/2503 implementation is progressive; presence is hard.
    soft: set[str] = set()
    if required.get("ctxpack_2500_epic_present"):
        # 2501 may land before 2502/2503; don't hard-fail on unimplemented.
        soft.update(
            {
                # implemented flags for later tickets are not in required map as
                # hard implemented checks — presence only.
            }
        )
    hard_missing = [m for m in missing if m not in soft]
    if required.get("ctxpack_2600_epic_present"):
        # Progressive: 2601 may land before 2602/2603; once 2603 lands all hard.
        if not required.get("ctxpack_2603_implemented"):
            soft.update({"ctxpack_2602_implemented", "ctxpack_2603_implemented"})
        hard_missing = [m for m in missing if m not in soft]
        epic = "CTXPACK-2600"
        closed_epic = "CTXPACK-2600" if next_open is None else "CTXPACK-2500"
    elif required.get("ctxpack_2500_epic_present"):
        epic = "CTXPACK-2500"
        closed_epic = "CTXPACK-2500" if next_open is None else "CTXPACK-2400"
    elif required.get("ctxpack_2400_epic_present"):
        epic = "CTXPACK-2400"
        closed_epic = "CTXPACK-2400" if next_open is None else "CTXPACK-2300"
    elif required.get("ctxpack_2300_epic_present"):
        epic = "CTXPACK-2300"
        closed_epic = "CTXPACK-2300" if next_open is None else "CTXPACK-2200"
    elif required.get("ctxpack_2200_epic_present"):
        epic = "CTXPACK-2200"
        closed_epic = "CTXPACK-2200" if next_open is None else "CTXPACK-2100"
    else:
        epic = "CTXPACK-2100"
        closed_epic = "CTXPACK-2100"
    return {
        "ok": not hard_missing,
        "skipped": False,
        "required": required,
        "missing": hard_missing,
        "next_open": next_open,
        "epic": epic,
        "closed_epic": closed_epic,
        "epic_complete": next_open is None,
        "path": TICKETS_REL_PATH,
    }


async def dispatch_tool_catalog_contract(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_tool_catalog_contract, root)


async def dispatch_dispatch_and_budget_clamp(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_dispatch_and_budget_clamp, root)


async def dispatch_edit_mode_resolution(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_edit_mode_resolution, root)


async def dispatch_language_coverage(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_language_coverage, root)


async def dispatch_multi_client_delivery(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_multi_client_delivery, root)


async def dispatch_pack_path_hotpath(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_pack_path_hotpath, root)


async def dispatch_pack_path_graph_fuse(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_pack_path_graph_fuse, root)


async def dispatch_pack_path_dense_pagerank(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_pack_path_dense_pagerank, root)


async def dispatch_heal_path_surgery_install(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_heal_path_surgery_install, root)


async def dispatch_heal_path_install_planner(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_heal_path_install_planner, root)


async def dispatch_heal_path_root_child_install(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_heal_path_root_child_install, root)


async def dispatch_secret_hygiene(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_secret_hygiene, root)


async def dispatch_edge_invariant(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_edge_invariant, root)


async def dispatch_catalog_status(root: Path) -> dict[str, Any]:
    return await asyncio.to_thread(check_catalog_status, root)


async def verify_pack_context(root: Path) -> dict[str, Any]:
    """Fan CTXPACK-1801/1803/1901 `pack_context` structural checks concurrently.

    Every check is a static source/text inspection — no live `symbotreed`
    process, private host, or GPU is required.
    """
    catalog_t = asyncio.create_task(dispatch_tool_catalog_contract(root))
    dispatch_t = asyncio.create_task(dispatch_dispatch_and_budget_clamp(root))
    edit_t = asyncio.create_task(dispatch_edit_mode_resolution(root))
    language_t = asyncio.create_task(dispatch_language_coverage(root))
    delivery_t = asyncio.create_task(dispatch_multi_client_delivery(root))
    hotpath_t = asyncio.create_task(dispatch_pack_path_hotpath(root))
    fuse_t = asyncio.create_task(dispatch_pack_path_graph_fuse(root))
    dense_t = asyncio.create_task(dispatch_pack_path_dense_pagerank(root))
    heal_t = asyncio.create_task(dispatch_heal_path_surgery_install(root))
    planner_t = asyncio.create_task(dispatch_heal_path_install_planner(root))
    root_child_t = asyncio.create_task(dispatch_heal_path_root_child_install(root))
    secret_t = asyncio.create_task(dispatch_secret_hygiene(root))
    edge_t = asyncio.create_task(dispatch_edge_invariant(root))
    catalog_status_t = asyncio.create_task(dispatch_catalog_status(root))
    (
        catalog,
        dispatch,
        edit,
        language,
        delivery,
        hotpath,
        fuse,
        dense,
        heal,
        planner,
        root_child,
        secret,
        edge,
        catalog_status,
    ) = await asyncio.gather(
        catalog_t,
        dispatch_t,
        edit_t,
        language_t,
        delivery_t,
        hotpath_t,
        fuse_t,
        dense_t,
        heal_t,
        planner_t,
        root_child_t,
        secret_t,
        edge_t,
        catalog_status_t,
    )
    chunks = {
        "tool_catalog_contract": catalog,
        "dispatch_and_budget_clamp": dispatch,
        "edit_mode_resolution": edit,
        "language_coverage": language,
        "multi_client_delivery": delivery,
        "pack_path_hotpath": hotpath,
        "pack_path_graph_fuse": fuse,
        "pack_path_dense_pagerank": dense,
        "heal_path_surgery_install": heal,
        "heal_path_install_planner": planner,
        "heal_path_root_child_install": root_child,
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
        "tickets": [
            "CTXPACK-1801",
            "CTXPACK-1803",
            "CTXPACK-1901",
            "CTXPACK-2001",
            "CTXPACK-2101",
            "CTXPACK-2102",
            "CTXPACK-2103",
            "CTXPACK-2201",
            "CTXPACK-2202",
            "CTXPACK-2203",
            "CTXPACK-2301",
            "CTXPACK-2302",
            "CTXPACK-2303",
            "CTXPACK-2401",
            "CTXPACK-2402",
            "CTXPACK-2403",
            "CTXPACK-2501",
            "CTXPACK-2502",
            "CTXPACK-2503",
            "CTXPACK-2601",
            "CTXPACK-2602",
            "CTXPACK-2603",
        ],
        "tool_name": "pack_context",
        "edit_mode_resolution_ok": edit.get("ok"),
        "language_coverage_ok": language.get("ok"),
        "packed_languages": language.get("languages"),
        # CTXPACK-2001: the discipline now travels beyond Cursor, and every
        # channel it travels on is billed.
        "multi_client_delivery_ok": delivery.get("ok"),
        "delivery_clients": delivery.get("clients"),
        "delivery_channel_tokens": delivery.get("channel_tokens"),
        "delivery_billed_channel": delivery.get("billed_channel"),
        # CTXPACK-2101..2103 pack/cache hot-path cleanup.
        "pack_path_hotpath_ok": hotpath.get("ok"),
        "ctxpack_2101_ok": hotpath.get("ctxpack_2101_ok"),
        "ctxpack_2102_ok": hotpath.get("ctxpack_2102_ok"),
        "ctxpack_2103_ok": hotpath.get("ctxpack_2103_ok"),
        "pack_path_graph_fuse_ok": fuse.get("ok"),
        "ctxpack_2201_ok": fuse.get("ctxpack_2201_ok"),
        "ctxpack_2202_ok": fuse.get("ctxpack_2202_ok"),
        "ctxpack_2203_ok": fuse.get("ctxpack_2203_ok"),
        "pack_path_dense_pagerank_ok": dense.get("ok"),
        "ctxpack_2301_ok": dense.get("ctxpack_2301_ok"),
        "ctxpack_2302_ok": dense.get("ctxpack_2302_ok"),
        "ctxpack_2303_ok": dense.get("ctxpack_2303_ok"),
        "heal_path_surgery_install_ok": heal.get("ok"),
        "ctxpack_2401_ok": heal.get("ctxpack_2401_ok"),
        "ctxpack_2402_ok": heal.get("ctxpack_2402_ok"),
        "ctxpack_2403_ok": heal.get("ctxpack_2403_ok"),
        "heal_path_install_planner_ok": planner.get("ok"),
        "ctxpack_2501_ok": planner.get("ctxpack_2501_ok"),
        "ctxpack_2502_ok": planner.get("ctxpack_2502_ok"),
        "ctxpack_2503_ok": planner.get("ctxpack_2503_ok"),
        "heal_path_root_child_install_ok": root_child.get("ok"),
        "ctxpack_2601_ok": root_child.get("ctxpack_2601_ok"),
        "ctxpack_2602_ok": root_child.get("ctxpack_2602_ok"),
        "ctxpack_2603_ok": root_child.get("ctxpack_2603_ok"),
        "secret_hygiene_ok": secret.get("ok"),
        "edge_invariant_ok": edge.get("ok"),
        "catalog_status_ok": catalog_status.get("ok"),
        "expands_benchmark_suite": False,
        "adds_mcp_tool": False,
        "migrates_mcp_protocol": False,
        "changes_cache_hashing": False,
        "public_edge_allow_tools": "autonomy-edge",
        "public_edge_url": PUBLIC_EDGE_URL,
        "secret_id": SECRET_ID,
        "widens_public_cloud_run": False,
        "requires_live_daemon": False,
        "requires_gpu": False,
        "mcp_surface_growth": "none",
        "catalog_epic": catalog_status.get("epic"),
        "catalog_closed_epic": catalog_status.get("closed_epic"),
        "catalog_epic_complete": catalog_status.get("epic_complete"),
        "catalog_next_open": catalog_status.get("next_open"),
    }
