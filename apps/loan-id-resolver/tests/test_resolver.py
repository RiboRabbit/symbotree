#!/usr/bin/env python3
"""Runnable checks for the loan-id-resolver engine + HTTP surface.

    python3 tests/test_resolver.py
    python3 -m pytest tests/test_resolver.py
"""

from __future__ import annotations

import json
import os
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(HERE))

from loan_id_resolver import (  # noqa: E402
    MatchResult,
    build_static_candidates,
    detect_single_table,
    extract_linked_ids,
    group_candidates_by_table,
    validate_readonly_select,
)


def test_group_candidates_collapses_columns_per_table() -> None:
    cands = build_static_candidates()
    grouped = group_candidates_by_table(cands)
    assert grouped, "static map must produce at least one table"
    assert len(grouped) < len(cands)
    cam_transfer = next(
        (cols for schema, table, cols in grouped if schema == "cam" and table == "transfer_loan"),
        None,
    )
    assert cam_transfer is not None
    assert "loan_id" in cam_transfer
    assert "transfer_id" in cam_transfer
    # no duplicate columns
    assert len(cam_transfer) == len(set(cam_transfer))


def test_validate_readonly_select_accepts_select_and_with() -> None:
    assert validate_readonly_select("SELECT 1") == "SELECT 1"
    assert "SELECT" in validate_readonly_select("WITH x AS (SELECT 1) SELECT * FROM x")


def test_validate_readonly_select_rejects_writes_and_stacks() -> None:
    for bad in (
        "DELETE FROM cam.loan_folder_mapping",
        "SELECT 1; DROP TABLE x",
        "UPDATE cam.loan_folder_mapping SET status = 'x'",
        "",
        "INSERT INTO t VALUES (1)",
    ):
        try:
            validate_readonly_select(bad)
        except ValueError:
            continue
        raise AssertionError(f"expected reject: {bad!r}")


def test_detect_single_table() -> None:
    assert detect_single_table("SELECT * FROM cam.loan_folder_mapping LIMIT 100") == {
        "schema": "cam",
        "table": "loan_folder_mapping",
    }
    assert detect_single_table(
        "SELECT * FROM cam.loan_folder_mapping LIMIT 100\n-- Or:\n-- SELECT * FROM cam.transfer LIMIT 100"
    ) == {"schema": "cam", "table": "loan_folder_mapping"}
    assert detect_single_table("SELECT * FROM cam.a JOIN cam.b ON true") is None
    assert detect_single_table("SELECT * FROM loan_folder_mapping") is None
    assert detect_single_table("SELECT * FROM cam.a, cam.b") is None


def test_extract_linked_ids_skips_noisy_reference_columns() -> None:
    matches = [
        MatchResult(
            database="carbn_qa",
            schema="cam",
            table="transfer_loan",
            matched_column="loan_id",
            matched_value="abc",
            rows=[{
                "loan_id": "abc",
                "transfer_id": "t-1",
                "company_id": "should-not-follow",
                "notification_id": "n-9",
            }],
        )
    ]
    found = extract_linked_ids(matches)
    assert "t-1" in found
    assert "n-9" in found
    assert "should-not-follow" not in found
    assert "cam.transfer_loan.transfer_id" in found["t-1"]


def test_health_and_meta_without_database() -> None:
    os.environ.pop("PGHOST", None)
    os.environ.pop("PGPASSWORD", None)
    from fastapi.testclient import TestClient
    from app import app

    client = TestClient(app)
    health = client.get("/api/health")
    assert health.status_code == 200
    body = health.json()
    assert body["ok"] is True
    assert body["credentials"] is False
    meta = client.get("/api/meta")
    assert meta.status_code == 200
    assert "carbn_qa" in meta.json()["databases"]
    page = client.get("/")
    assert page.status_code == 200
    assert b"Loan ID Resolver" in page.content
    empty = client.post("/api/search", json={"value": "  ", "databases": ["carbn_qa"]})
    assert empty.status_code == 400
    denied = client.post("/api/query", json={"database": "carbn_qa", "sql": "DELETE FROM x"})
    assert denied.status_code == 400
    detail = denied.json()["detail"].lower()
    assert "select" in detail or "disallowed" in detail or "keyword" in detail


def test_recent_queries_roundtrip(tmp_path: Path | None = None) -> None:
    from loan_id_resolver import (
        RECENT_QUERIES_FILE,
        add_recent_query,
        load_recent_queries,
        remove_recent_query,
        save_recent_queries,
    )
    import loan_id_resolver as lir

    handle, path = tempfile.mkstemp(suffix=".json")
    os.close(handle)
    try:
        lir.RECENT_QUERIES_FILE = path
        save_recent_queries([])
        add_recent_query("carbn_qa", "SELECT 1")
        add_recent_query("carbn_qa", "SELECT 1")  # move-to-front, no dup
        qs = load_recent_queries()
        assert len(qs) == 1
        assert qs[0]["sql"] == "SELECT 1"
        remove_recent_query(qs[0]["id"])
        assert load_recent_queries() == []
    finally:
        lir.RECENT_QUERIES_FILE = RECENT_QUERIES_FILE
        os.unlink(path)


def main() -> int:
    tests = [
        test_group_candidates_collapses_columns_per_table,
        test_validate_readonly_select_accepts_select_and_with,
        test_validate_readonly_select_rejects_writes_and_stacks,
        test_detect_single_table,
        test_extract_linked_ids_skips_noisy_reference_columns,
        test_recent_queries_roundtrip,
        test_health_and_meta_without_database,
    ]
    failed = 0
    for fn in tests:
        try:
            fn()
            print(f"ok  {fn.__name__}")
        except Exception as exc:
            failed += 1
            print(f"FAIL {fn.__name__}: {exc}")
    print(json.dumps({"passed": len(tests) - failed, "failed": failed}))
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
