"""WORLD-3607 unlock-gated multi-host soak honesty tests."""

from __future__ import annotations

import os

from symbotree_orchestrator.multi_host_soak import (
    E4_ABSENT,
    E4_TWO_HOST,
    UNLOCK_ENV,
    resolve_unlock,
    run_two_host_soak,
    unlock_absent_honesty,
)


def _snap(host: str, world: str, h_s: str, **kw):
    base = {
        "host_id": host,
        "world_id": world,
        "git_sha": "3d93ea91a1bb031fb24b5e9f03ad8e370e07d920",
        "H(S)": h_s,
        "plastic_content_hash": f"plastic-{h_s}",
        "plastic_updates_applied": 1,
        "present": True,
    }
    base.update(kw)
    return base


def test_unlock_absent_refuses_claim(tmp_path, monkeypatch):
    monkeypatch.delenv(UNLOCK_ENV, raising=False)
    u = resolve_unlock(tmp_path)
    assert u["status"] == "absent"
    h = unlock_absent_honesty(tmp_path)
    assert h["ok"] is True
    assert h["multi_host_claimed"] is False
    assert h["status"] == "unlock_absent"
    assert h["e4_fs_stitch"] == E4_ABSENT


def test_unlock_present_bit_identical(tmp_path, monkeypatch):
    monkeypatch.setenv(UNLOCK_ENV, "granted")
    local = _snap("a", "tenant:alpha:t", "aaa")
    peer = _snap("b", "tenant:alpha:t", "aaa")
    r = run_two_host_soak(tmp_path, local, peer, "shared_fs")
    assert r["ok"] is True
    assert r["sync_bit_identical"] is True
    assert r["multi_host_claimed"] is True
    assert r["e4_fs_stitch"] == E4_TWO_HOST


def test_peer_absent_and_cross_tenant(tmp_path, monkeypatch):
    monkeypatch.setenv(UNLOCK_ENV, "granted")
    local = _snap("a", "tenant:alpha:t", "aaa")
    r = run_two_host_soak(tmp_path, local, None, "session_fs_rpc")
    assert r["status"] == "peer_absent_refused"
    assert r["multi_host_claimed"] is False
    peer = _snap("b", "tenant:beta:t", "aaa")
    r2 = run_two_host_soak(tmp_path, local, peer, "plane_split_rpc")
    assert r2["status"] == "cross_tenant_refused"
    assert r2["cross_tenant_leakage"] == 0


def test_lww_documented(tmp_path, monkeypatch):
    monkeypatch.setenv(UNLOCK_ENV, "granted")
    local = _snap("a", "tenant:alpha:t", "aaa", plastic_updates_applied=1)
    peer = _snap("b", "tenant:alpha:t", "bbb", plastic_updates_applied=9)
    r = run_two_host_soak(tmp_path, local, peer, "shared_fs")
    assert r["status"] == "lww_documented"
    assert r["sync_bit_identical"] is False
    assert r["lww_winner"] == "peer"
