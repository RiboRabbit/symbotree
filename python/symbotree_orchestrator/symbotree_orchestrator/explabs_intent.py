"""Propose one SurgeryIntent via gpt-6-astra from a thresholded symbol stream.

Source-free: only structural fields go to the model. The CLI proposes; it does
not apply surgery, bypass Z3, or write Rust HTTP clients.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import sys
import tempfile
from pathlib import Path
from typing import Any, Callable

from symbotree_orchestrator.explabs_llm import (
    ExplabsError,
    MODEL_ID,
    _message_text,
    chat_completions,
    require_api_key,
)

ALLOWED_REPLACEMENT_KINDS = frozenset(
    {"secure_copy", "secure_alloc", "risk_guard", "secure_node"}
)
HASH_RE = re.compile(r"^[0-9a-f]{64}$")
SYMBOL_FIELDS = ("hash", "name", "op", "kind", "node_id", "score")
INTENT_FIELDS = frozenset({"target_hash", "operation", "rationale"})
FORBIDDEN_RATIONALE = ("{", "}", ";", "\n", "```", "int ", "return ")
PROPOSE_MAX_TOKENS = 512

Transport = Callable[[list[dict[str, Any]]], str]


class IntentProposalError(ExplabsError):
    """Invalid Astra output or unusable symbol stream."""


def _hash_of(item: dict[str, Any]) -> str | None:
    raw = item.get("hash")
    if raw is None and isinstance(item.get("symbol"), dict):
        raw = item["symbol"].get("hash")
    if isinstance(raw, dict):
        raw = raw.get("0") or raw.get("hash")
    if isinstance(raw, str) and raw:
        return raw
    return None


def load_symbols(doc: Any) -> list[dict[str, Any]]:
    if isinstance(doc, dict):
        rows = doc.get("symbols")
        if rows is None:
            raise IntentProposalError("symbols document must contain a `symbols` array")
    elif isinstance(doc, list):
        rows = doc
    else:
        raise IntentProposalError("symbols document must be an object or array")
    if not isinstance(rows, list) or not rows:
        raise IntentProposalError("symbols array is empty")
    projected: list[dict[str, Any]] = []
    for row in rows:
        if not isinstance(row, dict):
            continue
        nested = row.get("symbol") if isinstance(row.get("symbol"), dict) else {}
        merged = {**nested, **row}
        digest = _hash_of(merged)
        if not digest or not HASH_RE.fullmatch(digest):
            continue
        item: dict[str, Any] = {"hash": digest}
        for field in SYMBOL_FIELDS:
            if field == "hash":
                continue
            value = merged.get(field)
            if value is not None:
                item[field] = value
        projected.append(item)
    if not projected:
        raise IntentProposalError("no 64-hex structural hashes in the symbol stream")
    return projected


def _system_prompt() -> str:
    kinds = ", ".join(sorted(ALLOWED_REPLACEMENT_KINDS))
    return (
        "You select one SurgeryIntent for Symbotree. Reply with JSON only, no markdown. "
        "Shape: {\"target_hash\":\"<64 lowercase hex>\",\"operation\":<op>,\"rationale\":\"...\"}. "
        "operation is \"excise\" or {\"replace\":{\"replacement_kind\":\"<kind>\"}} "
        f"or {{\"inject\":{{\"replacement_kind\":\"<kind>\"}}}}. kind is one of: {kinds}. "
        "target_hash must be one hash from the supplied symbols. "
        "rationale is one short clause: no code, no braces, no semicolons, no newlines. "
        "Do not add other fields. Do not emit source."
    )


def _user_prompt(symbols: list[dict[str, Any]]) -> str:
    return json.dumps({"symbols": symbols}, separators=(",", ":"))


def _parse_json_object(text: str) -> dict[str, Any]:
    start = text.find("{")
    end = text.rfind("}")
    if start < 0 or end <= start:
        raise IntentProposalError("Astra reply is not a JSON object")
    try:
        parsed = json.loads(text[start : end + 1])
    except json.JSONDecodeError as exc:
        raise IntentProposalError("Astra reply is malformed JSON") from exc
    if not isinstance(parsed, dict):
        raise IntentProposalError("Astra reply is not a JSON object")
    return parsed


def _validate_operation(operation: Any) -> Any:
    if operation == "excise":
        return "excise"
    if not isinstance(operation, dict) or len(operation) != 1:
        raise IntentProposalError("operation must be excise, replace, or inject")
    ((name, body),) = operation.items()
    if name not in {"replace", "inject"}:
        raise IntentProposalError(f"operation `{name}` is not admitted")
    if not isinstance(body, dict) or set(body) != {"replacement_kind"}:
        raise IntentProposalError("replace/inject must contain only replacement_kind")
    kind = body.get("replacement_kind")
    if kind not in ALLOWED_REPLACEMENT_KINDS:
        raise IntentProposalError(f"replacement_kind `{kind}` is not admitted")
    return {name: {"replacement_kind": kind}}


def validate_intent(raw: dict[str, Any], hashes: set[str]) -> dict[str, Any]:
    extra = set(raw) - INTENT_FIELDS
    if extra:
        raise IntentProposalError(f"intent has forbidden fields: {sorted(extra)}")
    missing = INTENT_FIELDS - set(raw)
    if missing:
        raise IntentProposalError(f"intent missing fields: {sorted(missing)}")
    digest = raw.get("target_hash")
    if not isinstance(digest, str) or not HASH_RE.fullmatch(digest):
        raise IntentProposalError("target_hash is not a 64-char lowercase hex NodeHash")
    if digest not in hashes:
        raise IntentProposalError("target_hash is not in the supplied symbol stream")
    rationale = raw.get("rationale")
    if not isinstance(rationale, str) or not rationale.strip():
        raise IntentProposalError("rationale must be a non-empty string")
    if any(token in rationale for token in FORBIDDEN_RATIONALE):
        raise IntentProposalError("rationale embeds syntax or Markdown")
    operation = _validate_operation(raw.get("operation"))
    return {
        "target_hash": digest,
        "operation": operation,
        "rationale": rationale.strip(),
    }


def _default_transport(messages: list[dict[str, Any]]) -> str:
    completion = chat_completions(
        messages,
        model=MODEL_ID,
        extra={"max_tokens": PROPOSE_MAX_TOKENS, "temperature": 0},
    )
    text = _message_text(completion)
    if not text.strip():
        raise IntentProposalError("Astra reply was empty or truncated")
    return text


def propose_intent(
    doc: Any,
    *,
    transport: Transport | None = None,
    out_path: Path | None = None,
) -> dict[str, Any]:
    symbols = load_symbols(doc)
    hashes = {item["hash"] for item in symbols}
    messages = [
        {"role": "system", "content": _system_prompt()},
        {"role": "user", "content": _user_prompt(symbols)},
    ]
    sender = transport or _default_transport
    parsed = _parse_json_object(sender(messages))
    intent = validate_intent(parsed, hashes)
    if out_path is not None:
        write_intent_atomic(out_path, intent)
    return intent


def write_intent_atomic(path: Path, intent: dict[str, Any]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    payload = json.dumps(intent, indent=2) + "\n"
    fd, tmp_name = tempfile.mkstemp(prefix=".intent.", suffix=".json", dir=path.parent)
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as handle:
            handle.write(payload)
            handle.flush()
            os.fsync(handle.fileno())
        os.replace(tmp_name, path)
    except Exception:
        if os.path.exists(tmp_name):
            os.unlink(tmp_name)
        raise


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Propose one SurgeryIntent via gpt-6-astra (source-free)."
    )
    parser.add_argument("--symbols", required=True, type=Path, help="Thresholded symbol JSON")
    parser.add_argument("--out", required=True, type=Path, help="Intent JSON output path")
    args = parser.parse_args(argv)
    try:
        require_api_key()
        doc = json.loads(args.symbols.read_text(encoding="utf-8"))
        intent = propose_intent(doc, out_path=args.out)
    except FileNotFoundError as exc:
        print(f"missing file: {exc.filename}", file=sys.stderr)
        return 2
    except (json.JSONDecodeError, ExplabsError, OSError) as exc:
        print(str(exc), file=sys.stderr)
        return 2
    print(json.dumps(intent, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
