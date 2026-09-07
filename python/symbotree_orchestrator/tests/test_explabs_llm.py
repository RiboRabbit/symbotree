"""Unit tests for the Experiential gpt-6-astra gateway client."""

from __future__ import annotations

import io
import json
from urllib.error import HTTPError

import pytest

from symbotree_orchestrator import explabs_llm


class _FakeResponse:
    def __init__(self, payload: dict, status: int = 200) -> None:
        self._body = json.dumps(payload).encode("utf-8")
        self.status = status

    def read(self) -> bytes:
        return self._body

    def __enter__(self) -> _FakeResponse:
        return self

    def __exit__(self, *_exc: object) -> None:
        return None


def test_require_api_key_missing(monkeypatch):
    monkeypatch.delenv("EXPLABS_API_KEY", raising=False)
    with pytest.raises(explabs_llm.ExplabsError, match="Settings → API Keys"):
        explabs_llm.require_api_key()


def test_require_api_key_reads_env(monkeypatch):
    monkeypatch.setenv("EXPLABS_API_KEY", "  test-key  ")
    assert explabs_llm.require_api_key() == "test-key"


def test_whoami_bearer_and_url(monkeypatch):
    captured: dict[str, object] = {}

    def fake_urlopen(request, timeout=None):
        captured["url"] = request.full_url
        captured["method"] = request.get_method()
        captured["auth"] = request.get_header("Authorization")
        captured["timeout"] = timeout
        return _FakeResponse({"ok": True, "user": "agent"})

    monkeypatch.setenv("EXPLABS_API_KEY", "secret-key")
    monkeypatch.setattr(explabs_llm.urllib.request, "urlopen", fake_urlopen)
    result = explabs_llm.whoami()
    assert result == {"ok": True, "user": "agent"}
    assert captured["url"] == "https://api.experientiallabs.ai/api/whoami"
    assert captured["method"] == "GET"
    assert captured["auth"] == "Bearer secret-key"


def test_chat_completions_posts_model_and_passthrough(monkeypatch):
    captured: dict[str, object] = {}

    def fake_urlopen(request, timeout=None):
        captured["url"] = request.full_url
        captured["method"] = request.get_method()
        captured["body"] = json.loads(request.data.decode("utf-8"))
        captured["auth"] = request.get_header("Authorization")
        return _FakeResponse(
            {
                "id": "chatcmpl-test",
                "model": "gpt-6-astra",
                "choices": [{"message": {"role": "assistant", "content": "pong"}}],
                "usage": {
                    "prompt_tokens": 8,
                    "completion_tokens": 1,
                    "total_tokens": 9,
                },
            }
        )

    monkeypatch.setattr(explabs_llm.urllib.request, "urlopen", fake_urlopen)
    result = explabs_llm.chat_completions(
        [{"role": "user", "content": "ping"}],
        api_key="k",
        stream=False,
        tools=[{"type": "function", "function": {"name": "lookup"}}],
    )
    assert result["choices"][0]["message"]["content"] == "pong"
    assert captured["url"] == "https://api.experientiallabs.ai/v1/chat/completions"
    assert captured["method"] == "POST"
    assert captured["auth"] == "Bearer k"
    body = captured["body"]
    assert body["model"] == "gpt-6-astra"
    assert "stream" not in body
    assert body["tools"][0]["function"]["name"] == "lookup"


def test_chat_completions_forwards_stream_flag(monkeypatch):
    captured: dict[str, object] = {}

    def fake_urlopen(request, timeout=None):
        captured["body"] = json.loads(request.data.decode("utf-8"))
        return _FakeResponse({"choices": [{"message": {"content": "ok"}}]})

    monkeypatch.setattr(explabs_llm.urllib.request, "urlopen", fake_urlopen)
    explabs_llm.chat_completions(
        [{"role": "user", "content": "ping"}],
        api_key="k",
        stream=True,
    )
    assert captured["body"]["stream"] is True
    assert captured["body"]["model"] == "gpt-6-astra"


def test_chat_completions_http_error(monkeypatch):
    def fake_urlopen(request, timeout=None):
        raise HTTPError(
            request.full_url,
            401,
            "Unauthorized",
            hdrs=None,
            fp=io.BytesIO(b'{"error":"bad key"}'),
        )

    monkeypatch.setattr(explabs_llm.urllib.request, "urlopen", fake_urlopen)
    with pytest.raises(explabs_llm.ExplabsError, match="HTTP 401"):
        explabs_llm.chat_completions([{"role": "user", "content": "hi"}], api_key="bad")


def test_smoke_test_returns_reply_and_usage(monkeypatch):
    calls: list[str] = []
    bodies: list[dict] = []

    def fake_urlopen(request, timeout=None):
        calls.append(request.full_url)
        if request.data:
            bodies.append(json.loads(request.data.decode("utf-8")))
        if request.full_url.endswith("/api/whoami"):
            return _FakeResponse({"subject": "key-ok"})
        return _FakeResponse(
            {
                "id": "chatcmpl-live",
                "choices": [{"message": {"content": "pong"}}],
                "usage": {"prompt_tokens": 12, "completion_tokens": 1, "total_tokens": 13},
            }
        )

    monkeypatch.setenv("EXPLABS_API_KEY", "live-key")
    monkeypatch.setattr(explabs_llm.urllib.request, "urlopen", fake_urlopen)
    result = explabs_llm.smoke_test()
    assert result["ok"] is True
    assert result["model"] == "gpt-6-astra"
    assert result["base_url"] == "https://api.experientiallabs.ai/v1"
    assert result["reply"] == "pong"
    assert result["usage"]["total_tokens"] == 13
    assert result["whoami"] == {"subject": "key-ok"}
    assert any(url.endswith("/api/whoami") for url in calls)
    assert any(url.endswith("/v1/chat/completions") for url in calls)
    assert bodies[-1]["max_tokens"] == 32
    assert bodies[-1]["model"] == "gpt-6-astra"


def test_main_whoami_missing_key(monkeypatch, capsys):
    monkeypatch.delenv("EXPLABS_API_KEY", raising=False)
    code = explabs_llm.main(["whoami"])
    err = capsys.readouterr().err
    assert code == 2
    assert "Settings → API Keys" in err


def test_build_chat_openai_uses_explabs_base(monkeypatch):
    import sys
    import types

    class FakeChatOpenAI:
        def __init__(self, **kwargs):
            self.kwargs = kwargs

    fake_mod = types.ModuleType("langchain_openai")
    fake_mod.ChatOpenAI = FakeChatOpenAI
    monkeypatch.setenv("EXPLABS_API_KEY", "k")
    monkeypatch.setitem(sys.modules, "langchain_openai", fake_mod)
    client = explabs_llm.build_chat_openai()
    assert client.kwargs["model"] == "gpt-6-astra"
    assert client.kwargs["base_url"] == "https://api.experientiallabs.ai/v1"
    assert client.kwargs["api_key"] == "k"
