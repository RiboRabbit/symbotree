import asyncio
from pathlib import Path

from symbotree_orchestrator import leak_audit
from symbotree_orchestrator.catalog import repo_root_from
from symbotree_orchestrator.graph import run_orchestrator
from symbotree_orchestrator.leak_audit import (
    SECRET_FIXTURE_FILES,
    audit_files_concurrently,
    candidate_plaintexts,
    dispatch_leak_audit,
    find_leaks,
)

AWS_KEY = "AKIAIOSFODNN7EXAMPLE"


def test_secret_fixtures_exist():
    root = repo_root_from(Path(__file__))
    for relative in SECRET_FIXTURE_FILES:
        assert (root / relative).exists(), relative


def test_empty_file_list_is_a_no_op():
    result = asyncio.run(dispatch_leak_audit(Path("."), []))
    assert result["ok"] is True
    assert result["skipped"] is True
    assert result["leaked"] is False


def test_missing_toolchain_is_reported_without_raising(monkeypatch):
    monkeypatch.setattr(leak_audit, "locate_symbotree_binary", lambda _root: None)
    monkeypatch.setattr(leak_audit.shutil, "which", lambda _name: None)
    result = asyncio.run(dispatch_leak_audit(Path("."), SECRET_FIXTURE_FILES[:1]))
    assert result["ok"] is False
    assert result["skipped"] is True


def test_candidate_plaintexts_reads_secrets_but_skips_placeholders():
    root = repo_root_from(Path(__file__))
    candidates = candidate_plaintexts(root, SECRET_FIXTURE_FILES)

    assert AWS_KEY in candidates
    assert any(value.startswith("postgresql://") for value in candidates)
    # clean_settings.py is placeholders only; none of it counts as a secret.
    assert not any(value.startswith("${") for value in candidates)
    assert "changeme" not in candidates
    assert "xxxxxxxxxxxx" not in candidates


def test_find_leaks_spots_plaintext_in_an_outbound_payload():
    payload = f'{{"masked_source": "KEY = \\"{AWS_KEY}\\""}}'
    assert find_leaks(payload, {AWS_KEY}) == [AWS_KEY]
    assert find_leaks('{"masked_source": "KEY = \\"#CRED_b64f99\\""}', {AWS_KEY}) == []


def test_audit_never_records_into_a_vault():
    """A read-only audit must not create key or vault files."""
    cmd = leak_audit._mask_command(
        "/tmp/symbotree", ["a.py"], audit=True, emit_source=True, record=False
    )
    assert "--no-vault" in cmd
    assert "--audit" in cmd
    assert cmd.index("--no-vault") < cmd.index("mask")


def test_audit_fans_out_across_concurrent_chunks(monkeypatch):
    seen: list[list[str]] = []

    async def fake_dispatch(_root, files, **_kwargs):
        seen.append(files)
        await asyncio.sleep(0)
        return {
            "ok": True,
            "skipped": False,
            "leaked": False,
            "masked_secrets": 2,
            "masks": ["#CRED_b64f99"],
            "findings": [],
        }

    monkeypatch.setattr(leak_audit, "dispatch_leak_audit", fake_dispatch)
    result = asyncio.run(
        audit_files_concurrently(Path("."), ["a.py", "b.py", "c.py"], chunk_size=2)
    )

    assert seen == [["a.py", "b.py"], ["c.py"]]
    assert result["ok"] is True
    assert result["leaked"] is False
    assert result["chunk_count"] == 2
    assert result["masked_secrets"] == 4
    # The same secret masks to one token regardless of which chunk saw it.
    assert result["distinct_masks"] == ["#CRED_b64f99"]


def test_a_leaking_chunk_fails_the_whole_audit(monkeypatch):
    async def fake_dispatch(_root, files, **_kwargs):
        leaked = files == ["b.py"]
        return {
            "ok": not leaked,
            "skipped": False,
            "leaked": leaked,
            "findings": [{"path": files[0], "audit_findings": [{"kind": "aws_access_key_id"}]}]
            if leaked
            else [],
        }

    monkeypatch.setattr(leak_audit, "dispatch_leak_audit", fake_dispatch)
    result = asyncio.run(audit_files_concurrently(Path("."), ["a.py", "b.py"], chunk_size=1))

    assert result["ok"] is False
    assert result["leaked"] is True
    assert result["findings"][0]["path"] == "b.py"


def test_cache_203_dry_run_skips_the_audit_node():
    root = repo_root_from(Path(__file__))
    state = run_orchestrator(root=root, ticket_id="CACHE-203", dry_run=True)
    assert state["selected"]["id"] == "CACHE-203"
    assert any("Skipped leak audit" in message for message in state["messages"])


def test_non_masking_ticket_does_not_trigger_the_audit_node():
    root = repo_root_from(Path(__file__))
    state = run_orchestrator(root=root, ticket_id="CACHE-202", dry_run=True)
    assert not any("leak audit" in message for message in state["messages"])
