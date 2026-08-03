#!/usr/bin/env python3
"""CTXPACK-1802 offline session token accounting harness.

Reuses STREAM-304 `approx_cl100k` counting rules (byte-compatible port) and
`symbotree stream --benchmark` per-file metrics. Compares a packed
(`pack_context` comprehend) multi-turn session against a raw-read baseline
over the documented `samples/benchmark/` task list.

Never requires GPU, a live private host, or a live Cloud Run call.
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]

SESSION_REDUCTION_TARGET = 0.40
FILE_BODY_REDUCTION_TARGET = 0.75
TOKENIZER_ID = "approx_cl100k_offline"
PACK_SCHEMA_PREFIX_REF = "symbotree-stream-schema-v1"

BENCHMARK_TASKS: list[dict[str, str]] = [
    {
        "id": "t00_payments",
        "path": "samples/benchmark/r00_payments_ledger/main.cpp",
        "user_turn": "Summarize structural intent of the payments ledger module.",
    },
    {
        "id": "t01_risk",
        "path": "samples/benchmark/r01_risk_gateway/main.cpp",
        "user_turn": "Locate risk-check vs order-execute structure.",
    },
    {
        "id": "t02_router",
        "path": "samples/benchmark/r02_order_router/main.cpp",
        "user_turn": "Rank the order-router control flow for navigation.",
    },
    {
        "id": "t03_inventory",
        "path": "samples/benchmark/r03_inventory_svc/main.py",
        "user_turn": "Map inventory service functions without reading bodies.",
    },
    {
        "id": "t04_auth",
        "path": "samples/benchmark/r04_auth_bff/main.js",
        "user_turn": "Identify auth BFF entrypoints and call sites.",
    },
    {
        "id": "t05_settlement",
        "path": "samples/benchmark/r05_settlement_core/SettlementCore.java",
        "user_turn": "Outline SettlementCore type/method structure.",
    },
    {
        "id": "t06_market",
        "path": "samples/benchmark/r06_market_data/main.rs",
        "user_turn": "Comprehend market-data module markers.",
    },
    {
        "id": "t07_compliance",
        "path": "samples/benchmark/r07_compliance_rules/main.kt",
        "user_turn": "List compliance-rule functions from the packed stream.",
    },
    {
        "id": "t08_etl",
        "path": "samples/benchmark/r08_reporting_etl/main.py",
        "user_turn": "Navigate reporting ETL stages structurally.",
    },
    {
        "id": "t09_shm",
        "path": "samples/benchmark/r09_shared_memory_bridge/main.cpp",
        "user_turn": "Find shared-memory / alloc anchors without raw dump.",
    },
]

SESSION_SYSTEM_PROMPT = """You are a Symbotree coding agent.
When pack_context is available, default to mode=comprehend for any code reading.
Use mode=edit only with exactly one H_node hash. Never raw-cat whole files.
Reference schema_ref=symbotree-stream-schema-v1 after the first packed reply;
never re-send the static STREAM schema prefix. Keep Z3/BMC/decoder gates on.
Do not widen public Cloud Run autonomy-edge. Packing only — never self-heal.
"""

SESSION_TOOL_SCHEMAS = """
tools:
- name: pack_context
  description: CTXPACK read-only session context packing. comprehend returns
    thresholded symbol stream; edit requires exactly one H_node hash.
  inputSchema: {paths, path, hash, mode, threshold, depth, budget_tokens, session_id}
- name: query_ast_node
  description: Look up a cached AST node by path or H_node hash.
  inputSchema: {path, hash}
"""


def approx_cl100k_count(text: str) -> int:
    """Byte-compatible port of STREAM-304 `ApproxCl100kTokenizer::count`.

    Matches Rust `ch.is_ascii_alphanumeric() || ch == '_'` (ASCII only), not
    Python's Unicode-aware `str.isalnum()`.
    """
    tokens = 0
    chars = list(text)
    i = 0
    n = len(chars)

    def _is_ascii_alnum(ch: str) -> bool:
        return ("a" <= ch <= "z") or ("A" <= ch <= "Z") or ("0" <= ch <= "9")

    while i < n:
        ch = chars[i]
        if ch.isspace():
            i += 1
            continue
        if _is_ascii_alnum(ch) or ch == "_":
            i += 1
            while i < n and (_is_ascii_alnum(chars[i]) or chars[i] == "_"):
                i += 1
            tokens += 1
        else:
            tokens += 1
            i += 1
    return tokens


def _locate_symbotree_binary(root: Path) -> str | None:
    for candidate in (
        root / "target" / "debug" / "symbotree",
        root / "target" / "release" / "symbotree",
        shutil.which("symbotree"),
    ):
        if candidate is None:
            continue
        path = Path(candidate)
        if path.is_file() and os.access(path, os.X_OK):
            return str(path)
    return None


def _load_static_prefix_tokens(root: Path) -> int:
    """Count STATIC_STREAM_SCHEMA_PREFIX from the STREAM-304 Rust source."""
    bench = root / "crates" / "symbotree-stream" / "src" / "benchmark.rs"
    text = bench.read_text(encoding="utf-8")
    marker = 'pub const STATIC_STREAM_SCHEMA_PREFIX: &str = r#"'
    start = text.find(marker)
    if start < 0:
        raise RuntimeError("STATIC_STREAM_SCHEMA_PREFIX not found in benchmark.rs")
    start = text.find('r#"', start) + 3
    end = text.find('"#;', start)
    if end < 0:
        raise RuntimeError("STATIC_STREAM_SCHEMA_PREFIX terminator missing")
    return approx_cl100k_count(text[start:end])


def _run_stream_benchmark(root: Path, files: list[str]) -> dict[str, Any]:
    binary = _locate_symbotree_binary(root)
    if binary is not None:
        cmd = [binary]
    elif shutil.which("cargo") is not None:
        cmd = [
            "cargo",
            "run",
            "--quiet",
            "-p",
            "symbotree-cli",
            "--bin",
            "symbotree",
            "--",
        ]
    else:
        raise RuntimeError("neither a built symbotree binary nor cargo is available")

    cmd.extend(["--format", "json", "stream", "--benchmark", "--threshold-percentile", "80"])
    cmd.extend(files)

    with tempfile.TemporaryDirectory(prefix="ctxpack-1802-") as tmp:
        cache = str(Path(tmp) / "ast.db")
        full = cmd[:]
        # Insert --cache before the stream subcommand when using cargo/binary.
        if "stream" in full:
            idx = full.index("stream")
            full[idx:idx] = ["--cache", cache]
        else:
            full.extend(["--cache", cache])
        proc = subprocess.run(
            full,
            cwd=str(root),
            check=False,
            capture_output=True,
            text=True,
            env={**os.environ, "RUST_LOG": "error"},
        )
    if proc.returncode != 0:
        raise RuntimeError(
            f"stream --benchmark failed ({proc.returncode}): {proc.stderr[-2000:]}"
        )
    # CLI may emit log lines before JSON; find the top-level object.
    stdout = proc.stdout.strip()
    decoder = json.JSONDecoder()
    for i, ch in enumerate(stdout):
        if ch != "{":
            continue
        try:
            obj, _ = decoder.raw_decode(stdout[i:])
        except json.JSONDecodeError:
            continue
        if isinstance(obj, dict) and (
            "token_reduction" in obj or "files" in obj or "reduction_ratio" in obj
        ):
            return obj
    raise RuntimeError(f"could not parse benchmark JSON from CLI output:\n{stdout[:2000]}")


def _extract_file_reports(bench: dict[str, Any]) -> list[dict[str, Any]]:
    tr = bench.get("token_reduction") or bench
    files = tr.get("files")
    if not isinstance(files, list) or not files:
        raise RuntimeError("benchmark JSON missing token_reduction.files")
    return files


def account_session(root: Path) -> dict[str, Any]:
    paths = [t["path"] for t in BENCHMARK_TASKS]
    for rel in paths:
        if not (root / rel).is_file():
            raise FileNotFoundError(rel)

    bench = _run_stream_benchmark(root, paths)
    file_reports = _extract_file_reports(bench)
    by_path = {str(f.get("path")): f for f in file_reports}

    system_t = approx_cl100k_count(SESSION_SYSTEM_PROMPT)
    schema_t = approx_cl100k_count(SESSION_TOOL_SCHEMAS)
    prefix_t = _load_static_prefix_tokens(root)
    schema_ref_t = approx_cl100k_count(PACK_SCHEMA_PREFIX_REF)

    raw_hist = 0
    packed_hist = 0
    raw_session = 0
    packed_session = 0
    context_loss_any = False
    tasks_out: list[dict[str, Any]] = []
    total_source = 0
    total_stream = 0

    for idx, task in enumerate(BENCHMARK_TASKS):
        report = by_path.get(task["path"])
        if report is None:
            # CLI may emit absolute or shortened paths — match by suffix.
            report = next(
                (
                    f
                    for p, f in by_path.items()
                    if p.endswith(task["path"]) or task["path"].endswith(p)
                ),
                None,
            )
        if report is None:
            raise RuntimeError(f"no benchmark report for {task['path']}")

        source = (root / task["path"]).read_text(encoding="utf-8")
        source_tokens = int(report.get("source_tokens") or approx_cl100k_count(source))
        stream_tokens = int(report.get("ranked_stream_tokens") or 0)
        file_reduction = float(report.get("reduction_ratio") or 0.0)
        context_loss = bool(report.get("context_loss"))
        context_loss_any = context_loss_any or context_loss
        total_source += source_tokens
        total_stream += stream_tokens

        user_t = approx_cl100k_count(task["user_turn"])
        raw_reply = json.dumps(
            {"tool": "Read", "path": task["path"], "content": source},
            separators=(",", ":"),
        )
        raw_reply_t = approx_cl100k_count(raw_reply)

        packed_stub = {
            "tool": "pack_context",
            "mode": "comprehend",
            "path": task["path"],
            "stream_tokens": stream_tokens,
            "reduction_ratio": file_reduction,
            "context_loss": context_loss,
            "schema_ref": PACK_SCHEMA_PREFIX_REF,
            "schema_emitted": idx == 0,
        }
        packed_reply_t = approx_cl100k_count(json.dumps(packed_stub, separators=(",", ":")))
        packed_reply_t += stream_tokens
        if idx == 0:
            packed_reply_t += prefix_t
        else:
            packed_reply_t += schema_ref_t

        raw_session += system_t + schema_t + raw_hist + user_t + raw_reply_t
        packed_session += system_t + schema_t + packed_hist + user_t + packed_reply_t
        raw_hist += user_t + raw_reply_t
        packed_hist += user_t + packed_reply_t

        tasks_out.append(
            {
                "id": task["id"],
                "path": task["path"],
                "source_tokens": source_tokens,
                "ranked_stream_tokens": stream_tokens,
                "file_reduction_ratio": file_reduction,
                "context_loss": context_loss,
                "raw_reply_tokens": raw_reply_t,
                "packed_reply_tokens": packed_reply_t,
                "schema_emitted": idx == 0,
            }
        )

    file_body_reduction = (
        0.0 if total_source == 0 else 1.0 - (total_stream / total_source)
    )
    session_reduction = (
        0.0 if raw_session == 0 else 1.0 - (packed_session / raw_session)
    )
    tr = bench.get("token_reduction") or bench

    return {
        "ok": (
            session_reduction + 1e-12 >= SESSION_REDUCTION_TARGET
            and file_body_reduction + 1e-12 >= FILE_BODY_REDUCTION_TARGET
            and not context_loss_any
        ),
        "ticket": "CTXPACK-1802",
        "tokenizer": TOKENIZER_ID,
        "offline": True,
        "requires_gpu": False,
        "requires_live_host": False,
        "requires_live_cloud_run": False,
        "requires_live_daemon": False,
        "task_count": len(tasks_out),
        "system_prompt_tokens": system_t,
        "tool_schema_tokens": schema_t,
        "static_prefix_tokens": prefix_t,
        "raw_session_tokens": raw_session,
        "packed_session_tokens": packed_session,
        "session_reduction_ratio": session_reduction,
        "meets_session_target": session_reduction + 1e-12 >= SESSION_REDUCTION_TARGET,
        "context_loss": context_loss_any,
        "file_body_reduction_ratio": file_body_reduction,
        "meets_file_body_target": file_body_reduction + 1e-12 >= FILE_BODY_REDUCTION_TARGET,
        "stream304_reduction_ratio": float(tr.get("reduction_ratio") or file_body_reduction),
        "public_edge_allow_tools": "autonomy-edge",
        "widens_public_cloud_run": False,
        "tasks": tasks_out,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--root",
        type=Path,
        default=ROOT,
        help="Repository root (default: parent of scripts/)",
    )
    parser.add_argument(
        "--json-out",
        type=Path,
        default=None,
        help="Optional path to write the JSON report",
    )
    args = parser.parse_args(argv)
    root = args.root.resolve()
    try:
        report = account_session(root)
    except Exception as exc:  # noqa: BLE001 — top-level CLI boundary
        err = {
            "ok": False,
            "ticket": "CTXPACK-1802",
            "error": str(exc),
            "requires_live_daemon": False,
            "widens_public_cloud_run": False,
        }
        print(json.dumps(err, indent=2, sort_keys=True))
        return 1
    text = json.dumps(report, indent=2, sort_keys=True)
    print(text)
    if args.json_out is not None:
        args.json_out.write_text(text + "\n", encoding="utf-8")
    return 0 if report.get("ok") else 2


if __name__ == "__main__":
    sys.exit(main())
