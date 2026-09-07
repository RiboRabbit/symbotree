"""OpenAI-compatible `gpt-6-astra` client via the Experiential Labs gateway.

Chat Completions go to ``https://api.experientiallabs.ai/v1`` with
``EXPLABS_API_KEY``. Streaming and tool-call payloads pass through unchanged.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import urllib.error
import urllib.request
from typing import Any

API_KEY_ENV = "EXPLABS_API_KEY"
ORIGIN = "https://api.experientiallabs.ai"
CHAT_BASE_URL = f"{ORIGIN}/v1"
WHOAMI_URL = f"{ORIGIN}/api/whoami"
CHAT_COMPLETIONS_URL = f"{CHAT_BASE_URL}/chat/completions"
MODEL_ID = "gpt-6-astra"
MISSING_KEY_MESSAGE = (
    "EXPLABS_API_KEY is not set. Create a key under Settings → API Keys at "
    "https://platform.experientiallabs.ai/ and export it, or store it as the "
    "GitHub Actions secret EXPLABS_API_KEY."
)


class ExplabsError(RuntimeError):
    """Gateway or configuration error (never includes the API key)."""


def require_api_key() -> str:
    key = os.environ.get(API_KEY_ENV, "").strip()
    if not key:
        raise ExplabsError(MISSING_KEY_MESSAGE)
    return key


def _headers(api_key: str) -> dict[str, str]:
    return {
        "Authorization": f"Bearer {api_key}",
        "Content-Type": "application/json",
        "Accept": "application/json",
    }


def _request_json(
    url: str,
    api_key: str,
    *,
    payload: dict[str, Any] | None = None,
    timeout: float = 60.0,
) -> dict[str, Any]:
    data = None if payload is None else json.dumps(payload).encode("utf-8")
    request = urllib.request.Request(url, data=data, headers=_headers(api_key), method="GET" if data is None else "POST")
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            body = response.read().decode("utf-8")
    except urllib.error.HTTPError as exc:
        detail = exc.read().decode("utf-8", errors="replace")
        raise ExplabsError(f"HTTP {exc.code} from {url}: {detail[:500]}") from exc
    except urllib.error.URLError as exc:
        raise ExplabsError(f"request to {url} failed: {exc.reason}") from exc
    if not body.strip():
        return {}
    try:
        parsed = json.loads(body)
    except json.JSONDecodeError as exc:
        raise ExplabsError(f"non-JSON reply from {url}") from exc
    if not isinstance(parsed, dict):
        raise ExplabsError(f"expected a JSON object from {url}")
    return parsed


def whoami(api_key: str | None = None) -> dict[str, Any]:
    """GET /api/whoami to confirm the Experiential key is valid."""
    return _request_json(WHOAMI_URL, api_key or require_api_key(), timeout=30.0)


def chat_completions(
    messages: list[dict[str, Any]],
    *,
    api_key: str | None = None,
    model: str = MODEL_ID,
    stream: bool = False,
    tools: list[dict[str, Any]] | None = None,
    extra: dict[str, Any] | None = None,
    timeout: float = 120.0,
) -> dict[str, Any]:
    """POST /v1/chat/completions. ``stream`` and ``tools`` are forwarded as-is."""
    payload: dict[str, Any] = {
        "model": model,
        "messages": messages,
    }
    if stream:
        payload["stream"] = True
    if tools is not None:
        payload["tools"] = tools
    if extra:
        payload.update(extra)
    return _request_json(
        CHAT_COMPLETIONS_URL,
        api_key or require_api_key(),
        payload=payload,
        timeout=timeout,
    )


def build_chat_openai() -> Any:
    """Build the langchain-openai client for `gpt-6-astra` (optional ``llm`` extra)."""
    api_key = require_api_key()
    try:
        from langchain_openai import ChatOpenAI
    except ImportError as exc:
        raise ExplabsError(
            "langchain-openai is not installed. "
            "pip install 'symbotree-orchestrator[llm]' or use chat_completions()."
        ) from exc
    return ChatOpenAI(
        model=MODEL_ID,
        api_key=api_key,
        base_url=CHAT_BASE_URL,
    )


def _message_text(completion: dict[str, Any]) -> str:
    choices = completion.get("choices") or []
    if not choices:
        return ""
    message = (choices[0] or {}).get("message") or {}
    content = message.get("content")
    if isinstance(content, str):
        return content
    return json.dumps(content)


def _usage_block(completion: dict[str, Any]) -> dict[str, Any]:
    usage = completion.get("usage") or {}
    if not isinstance(usage, dict):
        return {}
    return {
        "prompt_tokens": usage.get("prompt_tokens", usage.get("input_tokens")),
        "completion_tokens": usage.get("completion_tokens", usage.get("output_tokens")),
        "total_tokens": usage.get("total_tokens"),
        "raw": usage,
    }


def smoke_test(api_key: str | None = None) -> dict[str, Any]:
    """Verify the key, then make one `gpt-6-astra` Chat Completions call."""
    key = api_key or require_api_key()
    identity = whoami(key)
    # gpt-6-astra's catalog max output (128k) exceeds the free daily output
    # cap (100k), so an uncapped request is 429 free_limit_reached even at
    # zero usage. Cap the smoke call so it fits the free lane.
    completion = chat_completions(
        [{"role": "user", "content": "Reply with the single word pong."}],
        api_key=key,
        model=MODEL_ID,
        stream=False,
        tools=None,
        extra={"max_tokens": 32},
    )
    return {
        "ok": True,
        "model": MODEL_ID,
        "base_url": CHAT_BASE_URL,
        "whoami": identity,
        "reply": _message_text(completion),
        "usage": _usage_block(completion),
        "id": completion.get("id"),
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Experiential Labs gpt-6-astra client (OpenAI Chat Completions)."
    )
    sub = parser.add_subparsers(dest="cmd", required=True)
    sub.add_parser("whoami", help="GET /api/whoami")
    sub.add_parser("smoke", help="whoami + one gpt-6-astra chat completion")
    args = parser.parse_args(argv)
    try:
        if args.cmd == "whoami":
            print(json.dumps(whoami(), indent=2))
            return 0
        print(json.dumps(smoke_test(), indent=2))
        return 0
    except ExplabsError as exc:
        print(str(exc), file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
