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
import subprocess
import threading
from unittest.mock import patch

HERE = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(HERE))

from loan_id_resolver import (  # noqa: E402
    BLOB_COLUMN_TYPES,
    HERE,
    MASTER_DB,
    MatchResult,
    mapping_lookup_databases,
    run_search,
    find_carbn_loan_ids,
    app_dir,
    build_probe_sql,
    build_static_candidates,
    detect_single_table,
    bind_query_catalog,
    extract_linked_ids,
    group_candidates_by_table,
    invalidate_schema_cache,
    load_env_files,
    pooler_mode,
    resource_dir,
    select_columns_for_probe,
    build_crud_templates,
    lint_readonly_select,
    select_console_statement,
    apply_local_credentials,
    credentials_status,
    load_local_credentials,
    save_local_credentials,
    validate_readonly_select,
    delete_generic_row,
    db_engine,
    quote_sql_ident,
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


def test_select_columns_for_probe_drops_blobs_keeps_ids() -> None:
    available = [
        {"name": "loan_id", "data_type": "uuid"},
        {"name": "status", "data_type": "text"},
        {"name": "attributes", "data_type": "jsonb"},
        {"name": "payload", "data_type": "bytea"},
    ]
    cols = select_columns_for_probe(available, ["loan_id"])
    assert cols[0] == "loan_id"
    assert "status" in cols
    assert "attributes" not in cols
    assert "payload" not in cols
    assert select_columns_for_probe([], ["loan_id", "id"]) == ["loan_id", "id"]
    assert "jsonb" in BLOB_COLUMN_TYPES


def test_build_probe_sql_has_no_star() -> None:
    from psycopg2.sql import Composed, Identifier, SQL

    sql = build_probe_sql("cam", "transfer_loan", ["loan_id", "transfer_id"], ["loan_id"])
    chunks: list[str] = []

    def walk(obj: object) -> None:
        if isinstance(obj, Composed):
            for part in obj.seq:
                walk(part)
        elif isinstance(obj, SQL):
            chunks.append(obj.string)
        elif isinstance(obj, Identifier):
            chunks.append(".".join(obj.strings))

    walk(sql)
    rendered = " ".join(chunks)
    assert "*" not in rendered
    assert "SELECT" in rendered
    assert "LIMIT" in rendered


def test_pooler_mode_and_cache_invalidate(monkeypatch=None) -> None:
    import loan_id_resolver as lir

    old = os.environ.get("PGBOUNCER")
    old_mode = os.environ.get("PGPOOL_MODE")
    try:
        os.environ.pop("PGBOUNCER", None)
        os.environ.pop("PGPOOL_MODE", None)
        assert pooler_mode() == "session"
        os.environ["PGBOUNCER"] = "1"
        assert pooler_mode() == "transaction"
        os.environ.pop("PGBOUNCER", None)
        os.environ["PGPOOL_MODE"] = "transaction"
        assert pooler_mode() == "transaction"
        lir._discovery_cache["carbn_qa"] = (0.0, [{"schema": "cam", "table": "t", "column": "id"}])
        lir._column_cache[("carbn_qa", "cam", "t")] = (0.0, [{"name": "id", "data_type": "uuid"}])
        invalidate_schema_cache("carbn_qa")
        assert "carbn_qa" not in lir._discovery_cache
        assert ("carbn_qa", "cam", "t") not in lir._column_cache
    finally:
        if old is None:
            os.environ.pop("PGBOUNCER", None)
        else:
            os.environ["PGBOUNCER"] = old
        if old_mode is None:
            os.environ.pop("PGPOOL_MODE", None)
        else:
            os.environ["PGPOOL_MODE"] = old_mode


def test_connect_postgres_session_listener_does_not_deadlock() -> None:
    """First session-mode checkout used to hold _POOLS_LOCK while starting
    the schema LISTEN thread, which re-acquired the same lock and hung
    search / custom query / schema browse forever."""
    import loan_id_resolver as lir

    class FakeConn:
        closed = False

        def rollback(self) -> None:
            return None

        def set_session(self, **kwargs: object) -> None:
            return None

        def close(self) -> None:
            return None

    class FakePool:
        def __init__(self, *args: object, **kwargs: object) -> None:
            self._conn = FakeConn()

        def getconn(self) -> FakeConn:
            return self._conn

        def putconn(self, conn: object) -> None:
            return None

        def closeall(self) -> None:
            return None

    started: list[str] = []

    def fake_ensure(cfg: object) -> None:
        # Reproduces the old listener: it takes _POOLS_LOCK. Must not run
        # while connect_postgres still holds that lock.
        with lir._POOLS_LOCK:
            started.append(getattr(cfg, "dbname", ""))

    lir._POOLS.clear()
    old_bouncer = os.environ.get("PGBOUNCER")
    old_mode = os.environ.get("PGPOOL_MODE")
    os.environ.pop("PGBOUNCER", None)
    os.environ["PGPOOL_MODE"] = "session"
    try:
        with patch.object(lir.psycopg2.pool, "ThreadedConnectionPool", FakePool), patch.object(
            lir, "_ensure_schema_listener", fake_ensure
        ):
            cfg = lir.DBConfig(host="127.0.0.1", port=5432, user="u", password="p", dbname="carbn_qa")
            done = threading.Event()
            holder: list[object] = []
            error: list[BaseException] = []

            def worker() -> None:
                try:
                    holder.append(lir.connect_postgres(cfg))
                    done.set()
                except BaseException as exc:  # noqa: BLE001
                    error.append(exc)
                    done.set()

            thread = threading.Thread(target=worker)
            thread.start()
            assert done.wait(2.0), "connect_postgres deadlocked on schema listener lock"
            assert not error, error[0] if error else None
            assert started == ["carbn_qa"]
            holder[0].close()  # type: ignore[union-attr]
    finally:
        lir._POOLS.clear()
        if old_bouncer is None:
            os.environ.pop("PGBOUNCER", None)
        else:
            os.environ["PGBOUNCER"] = old_bouncer
        if old_mode is None:
            os.environ.pop("PGPOOL_MODE", None)
        else:
            os.environ["PGPOOL_MODE"] = old_mode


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


def test_lint_readonly_select_reports_errors_and_warnings() -> None:
    denied = lint_readonly_select("DELETE FROM x")
    assert denied["ok"] is False
    assert denied["issues"][0]["severity"] == "error"
    assert denied["issues"][0]["code"] == "readonly_select"
    clean = lint_readonly_select("SELECT carbn_loan_id FROM cam.loan_folder_mapping LIMIT 10")
    assert clean["ok"] is True
    assert clean["issues"] == []
    star = lint_readonly_select("SELECT * FROM cam.loan_folder_mapping LIMIT 100")
    assert star["ok"] is True
    assert any(i["code"] == "select_star" for i in star["issues"])
    unlimited = lint_readonly_select("SELECT carbn_loan_id FROM cam.loan_folder_mapping")
    assert any(i["code"] == "missing_limit" for i in unlimited["issues"])


def test_select_console_statement() -> None:
    buf = "SELECT 1;\nSELECT 2"
    assert select_console_statement(buf, 0) == "SELECT 1"
    assert select_console_statement(buf, buf.index("SELECT 2")) == "SELECT 2"
    assert select_console_statement(buf, buf.index(";") + 1) == "SELECT 1"
    assert select_console_statement("SELECT 1;") == "SELECT 1"
    assert select_console_statement("SELECT 1") == "SELECT 1"
    assert select_console_statement("  \n  ") == ""


def test_build_crud_templates_quotes_and_verbs() -> None:
    pack = build_crud_templates("cam", "loan_folder_mapping", ["id", "status"], extra_tables=["xfer"])
    assert pack["key_column"] == "id"
    read_sql = pack["templates"]["read"]["sql"]
    assert 'SELECT "id", "status" FROM "cam"."loan_folder_mapping" LIMIT 100' in read_sql
    assert "-- Or:" in read_sql
    assert pack["templates"]["read"]["runnable"] is True
    create_sql = pack["templates"]["create"]["sql"]
    assert create_sql.startswith('INSERT INTO "cam"."loan_folder_mapping"')
    assert pack["templates"]["create"]["runnable"] is False
    assert "UPDATE" in pack["templates"]["update"]["sql"]
    assert pack["templates"]["delete"]["row_only"] is True
    assert "DELETE FROM" not in pack["templates"]["delete"]["sql"]
    assert "Tables cannot be dropped" in pack["templates"]["delete"]["sql"]
    try:
        build_crud_templates("", "t")
    except ValueError:
        pass
    else:
        raise AssertionError("empty schema must fail")


def test_detect_single_table() -> None:
    expected = {"schema": "cam", "table": "loan_folder_mapping"}
    assert detect_single_table("SELECT * FROM cam.loan_folder_mapping LIMIT 100") == expected
    assert detect_single_table(
        "SELECT * FROM cam.loan_folder_mapping LIMIT 100\n-- Or:\n-- SELECT * FROM cam.transfer LIMIT 100"
    ) == expected
    quoted = build_crud_templates("cam", "loan_folder_mapping", ["id", "status"])["templates"]["read"]["sql"]
    assert detect_single_table(quoted) == expected
    assert detect_single_table(
        'SELECT "id", "status" FROM "cam"."loan_folder_mapping" LIMIT 100'
    ) == expected
    assert detect_single_table(
        "SELECT id, status FROM `cam`.`loan_folder_mapping` LIMIT 100"
    ) == expected
    assert detect_single_table(
        'SELECT * FROM "cam"."loan_folder_mapping" AS t LIMIT 10'
    ) == expected
    assert detect_single_table("SELECT * FROM cam.loan_folder_mapping t") == expected
    assert detect_single_table("SELECT * FROM cam.a JOIN cam.b ON true") is None
    assert detect_single_table("SELECT * FROM loan_folder_mapping") is None
    assert detect_single_table('SELECT * FROM "loan_folder_mapping"') is None
    assert detect_single_table("SELECT * FROM cam.a, cam.b") is None


def test_bind_query_catalog_strips_cluster_database() -> None:
    db, sql = bind_query_catalog(
        "select * from carbn_dev.cam.loan_folder_mapping order by created_at desc limit 5",
        "carbn_qa",
    )
    assert db == "carbn_dev"
    assert "carbn_dev." not in sql
    assert "cam.loan_folder_mapping" in sql
    db2, sql2 = bind_query_catalog("select * from cam.loan_folder_mapping", "carbn_qa")
    assert db2 == "carbn_qa"
    assert "cam.loan_folder_mapping" in sql2
    db3, sql3 = bind_query_catalog(
        'select * from "carbn_dev".cam.loan_folder_mapping',
        "carbn_qa",
    )
    assert db3 == "carbn_dev"
    assert sql3 == "select * from cam.loan_folder_mapping"
    db4, sql4 = bind_query_catalog(
        "select 'carbn_dev.cam.x' as label from cam.t",
        "carbn_qa",
    )
    assert db4 == "carbn_qa"
    assert "carbn_dev.cam.x" in sql4
    try:
        bind_query_catalog(
            "select * from carbn_dev.cam.a join carbn_qa.cam.b on true",
            "carbn_qa",
        )
    except ValueError as exc:
        assert "more than one database" in str(exc)
    else:
        raise AssertionError("mixed databases must fail")
    rewritten = bind_query_catalog(
        "select * from carbn_dev.cam.loan_folder_mapping order by created_at desc limit 5",
        "carbn_dev",
    )[1]
    assert detect_single_table(rewritten) == {
        "schema": "cam",
        "table": "loan_folder_mapping",
    }


def test_find_carbn_loan_ids_key_column_skips_lookup() -> None:
    ids, origins = find_carbn_loan_ids({}, "L-DEV-1", "carbn_loan_id")
    assert ids == ["L-DEV-1"]
    assert origins == {}


def test_run_search_fans_out_when_master_mapping_misses() -> None:
    import loan_id_resolver as lir

    hit = MatchResult(
        database="carbn_dev",
        schema="cam",
        table="loan_folder_mapping",
        matched_column="carbn_loan_id",
        matched_value="L-DEV-1",
        rows=[{"carbn_loan_id": "L-DEV-1"}],
        matched_values=["L-DEV-1"],
    )

    def fake_search(db_name, shared_creds, ids_to_match, dynamic=False):
        if db_name == "carbn_dev":
            return [hit], []
        return [], []

    with patch.object(lir, "find_carbn_loan_ids", return_value=([], {})), \
            patch.object(lir, "search_database", side_effect=fake_search):
        result = lir.run_search(
            {},
            "L-DEV-1",
            databases=["carbn_qa", "carbn_dev"],
            max_hops=0,
            search_mode="static",
        )
    assert result["match_count"] == 1
    assert "No carbn_loan_id found" not in (result.get("message") or "")
    assert "L-DEV-1" in result["resolved_carbn_loan_ids"]
    assert result["resolved_id_databases"].get("L-DEV-1") == "carbn_dev"
    assert result["databases_searched"] == ["carbn_qa", "carbn_dev"]


def test_mapping_lookup_databases_honors_selected_filters() -> None:
    assert mapping_lookup_databases(fallback_dbs=["carbn_dev"]) == ["carbn_dev"]
    assert mapping_lookup_databases(db_name="carbn_dev") == ["carbn_dev"]
    assert mapping_lookup_databases(
        db_name="carbn_dev", fallback_dbs=["carbn_qa", "carbn_dev"],
    ) == ["carbn_dev", "carbn_qa"]
    assert mapping_lookup_databases() == [MASTER_DB]


def test_fetch_loan_folder_mapping_row_skips_qa_when_dev_selected() -> None:
    import loan_id_resolver as lir

    seen: list[str] = []

    class FakeCursor:
        def __enter__(self):
            return self

        def __exit__(self, *exc: object) -> bool:
            return False

        def execute(self, *args: object, **kwargs: object) -> None:
            return None

        def fetchone(self):
            return {"carbn_loan_id": "L-DEV-1"} if seen[-1] == "carbn_dev" else None

    class FakeConn:
        def __enter__(self):
            return self

        def __exit__(self, *exc: object) -> bool:
            return False

        def set_session(self, **kwargs: object) -> None:
            return None

        def cursor(self, **kwargs: object) -> FakeCursor:
            return FakeCursor()

    def fake_connect(cfg):
        seen.append(cfg.dbname)
        return FakeConn()

    creds = {"host": "h", "port": 5432, "user": "u", "password": "p"}
    with patch.object(lir, "connect", side_effect=fake_connect):
        row = lir.fetch_loan_folder_mapping_row(
            creds, "L-DEV-1", db_name=None, fallback_dbs=["carbn_dev"],
        )
    assert seen == ["carbn_dev"]
    assert row is not None
    assert row["_database"] == "carbn_dev"

    seen.clear()
    with patch.object(lir, "connect", side_effect=fake_connect):
        lir.fetch_loan_folder_mapping_row(creds, "L-QA", db_name=None, fallback_dbs=None)
    assert seen == [MASTER_DB]


def test_get_loan_http_uses_comma_separated_selected_databases() -> None:
    import app as appmod
    from fastapi.testclient import TestClient

    captured: dict[str, object] = {}

    def fake_creds():
        return {"host": "h", "port": 5432, "user": "u", "password": "p"}

    def fake_fetch(creds, loan_id, db_name=None, fallback_dbs=None):
        captured["db_name"] = db_name
        captured["fallback"] = list(fallback_dbs or [])
        return {"carbn_loan_id": loan_id, "status": "open", "_database": db_name or "carbn_dev"}

    with patch.object(appmod, "_creds", fake_creds), \
            patch.object(appmod, "fetch_loan_folder_mapping_row", side_effect=fake_fetch):
        client = TestClient(appmod.app)
        resp = client.get(
            "/api/loan/L-DEV-1",
            params={"db": "carbn_dev", "databases": "carbn_dev"},
        )
        assert resp.status_code == 200
        assert captured["db_name"] == "carbn_dev"
        assert captured["fallback"] == ["carbn_dev"]
        assert MASTER_DB not in captured["fallback"]
        assert resp.json()["database"] == "carbn_dev"
        assert resp.json()["row"]["carbn_loan_id"] == "L-DEV-1"
        empty = client.get("/api/loan/L-QA")
        assert empty.status_code == 200
        assert captured["db_name"] is None
        assert captured["fallback"] == []
    assert appmod.SearchRequest(value="x").search_mode == "static"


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


def test_load_env_files_reads_app_dir_when_cwd_elsewhere() -> None:
    import loan_id_resolver as lir

    old_here = lir.HERE
    old_cwd = os.getcwd()
    marker = "LOAN_ID_RESOLVER_STANDALONE_TEST"
    old_marker = os.environ.get(marker)
    app_dir = Path(tempfile.mkdtemp(prefix="lir-app-"))
    cwd_dir = Path(tempfile.mkdtemp(prefix="lir-cwd-"))
    try:
        (app_dir / ".env").write_text(f"{marker}=from-app-dir\n", encoding="utf-8")
        lir.HERE = app_dir
        os.chdir(cwd_dir)
        os.environ.pop(marker, None)
        load_env_files()
        assert os.environ.get(marker) == "from-app-dir"
    finally:
        lir.HERE = old_here
        os.chdir(old_cwd)
        if old_marker is None:
            os.environ.pop(marker, None)
        else:
            os.environ[marker] = old_marker
        for path in (app_dir / ".env", app_dir, cwd_dir):
            try:
                if path.is_file():
                    path.unlink()
                elif path.is_dir():
                    path.rmdir()
            except OSError:
                pass


def test_standalone_app_dir_and_serve_entrypoint() -> None:
    from app import STATIC, serve, static_dir

    assert HERE.name == "loan-id-resolver"
    assert (HERE / "app.py").is_file()
    assert (HERE / "desktop.py").is_file()
    assert (HERE / "build_desktop.bat").is_file()
    bat = (HERE / "build_desktop.bat").read_text(encoding="utf-8")
    assert r".venv\Scripts\python.exe" in bat
    assert "python -m pip install" not in bat
    sh = (HERE / "build_desktop.sh").read_text(encoding="utf-8")
    assert ".venv/bin/python" in sh
    assert (HERE / "pyproject.toml").is_file()
    spec = (HERE / "loan_id_resolver.spec").read_text(encoding="utf-8")
    assert 'name="LoanIDResolver"' in spec
    assert "LoanIDResolver.exe" in spec
    assert '"psycopg2"' in spec
    assert '"tkinter"' in spec
    assert '"tkinter.ttk"' in spec
    assert static_dir().is_dir()
    assert (STATIC / "index.html").is_file()
    assert (HERE / "app.ico").is_file()
    ico = (HERE / "app.ico").read_bytes()
    assert ico[:4] == b"\x00\x00\x01\x00"
    assert int.from_bytes(ico[4:6], "little") >= 4
    assert (STATIC / "app-icon.png").is_file()
    assert (STATIC / "app-icon.png").read_bytes()[:8] == b"\x89PNG\r\n\x1a\n"
    assert 'icon="app.ico"' in spec
    assert '"static/app-icon.png"' in spec
    assert '"static/app-icon-32.png"' in spec
    html = (STATIC / "index.html").read_text(encoding="utf-8")
    assert 'rel="icon"' in html
    assert "/static/app-icon.png" in html
    desktop_src = (HERE / "desktop.py").read_text(encoding="utf-8")
    assert "apply_window_icon" in desktop_src
    assert "apply_status_theme" in desktop_src
    assert "_primary_button" in desktop_src
    assert "_rounded_rect" in desktop_src
    assert "clam" in desktop_src
    assert (STATIC / "app-icon-32.png").is_file()
    linux = (HERE / "loan-id-resolver.desktop").read_text(encoding="utf-8")
    assert "Icon=static/app-icon.png" in linux
    assert callable(serve)
    assert callable(load_env_files)
    assert app_dir() == HERE
    assert (resource_dir() / "static" / "index.html").is_file()
    import desktop

    assert desktop.STATUS_PALETTE["navy"] == "#0b1f33"
    assert desktop.STATUS_PALETTE["primary"] == "#1d4ed8"
    assert callable(desktop.build_status_chrome)
    ico_path, png_path = desktop.window_icon_paths()
    assert ico_path.is_file()
    assert png_path.is_file()


def test_build_status_chrome_when_display_available() -> None:
    import desktop

    try:
        import tkinter as tk

        root = tk.Tk()
    except Exception:
        return
    try:
        root.withdraw()
        desktop.build_status_chrome(root, "http://127.0.0.1:8501")
        assert root.title() == "Carbn Console"
        texts: list[str] = []

        def walk(widget: object) -> None:
            try:
                texts.append(str(widget.cget("text")))  # type: ignore[attr-defined]
            except Exception:
                pass
            try:
                if str(widget.winfo_class()) == "Canvas":  # type: ignore[attr-defined]
                    for item in widget.find_all():  # type: ignore[attr-defined]
                        try:
                            drawn = str(widget.itemcget(item, "text"))  # type: ignore[attr-defined]
                        except Exception:
                            continue
                        if drawn:
                            texts.append(drawn)
            except Exception:
                pass
            for child in widget.winfo_children():  # type: ignore[attr-defined]
                walk(child)

        walk(root)
        assert "Carbn Console" in texts
        assert "Open browser" in texts
        assert "RUNNING" in texts
        assert "ENTERPRISE DATA SERVICES" in texts
        assert "http://127.0.0.1:8501" in texts
    finally:
        root.destroy()


def test_desktop_main_starts_server_and_opens_browser() -> None:
    import desktop

    sock = __import__("socket").socket()
    sock.bind(("127.0.0.1", 0))
    port = sock.getsockname()[1]
    sock.close()
    opened: list[str] = []
    old = {k: os.environ.get(k) for k in ("HOST", "PORT", "LOAN_ID_RESOLVER_ONCE")}
    real_open = desktop.open_browser
    try:
        os.environ["HOST"] = "127.0.0.1"
        os.environ["PORT"] = str(port)
        os.environ["LOAN_ID_RESOLVER_ONCE"] = "1"
        desktop.open_browser = lambda url, opener=None: opened.append(url)  # type: ignore[method-assign]
        rc = desktop.main([])
        assert rc == 0
        assert opened == [f"http://127.0.0.1:{port}"]
        assert desktop.health_ok(f"http://127.0.0.1:{port}")
    finally:
        desktop.open_browser = real_open
        for key, value in old.items():
            if value is None:
                os.environ.pop(key, None)
            else:
                os.environ[key] = value


def test_desktop_safe_main_writes_startup_log() -> None:
    import desktop

    root = Path(tempfile.mkdtemp(prefix="lir-desk-"))
    old_home = desktop.app_home
    old_main = desktop.main
    old_fatal = desktop.show_fatal
    old_server = desktop.start_server
    shown: list[str] = []
    try:
        desktop.app_home = lambda: root  # type: ignore[method-assign]
        desktop.main = lambda argv=None: (_ for _ in ()).throw(RuntimeError("no window"))  # type: ignore[method-assign]
        desktop.show_fatal = lambda message, title="Carbn Console": shown.append(message)  # type: ignore[method-assign]
        assert desktop._safe_main() == 1
        log = (root / desktop.STARTUP_LOG_NAME).read_text(encoding="utf-8")
        assert "no window" in log
        assert shown and "no window" in shown[0]
        desktop.start_server = lambda host, port: (_ for _ in ()).throw(RuntimeError("server down"))  # type: ignore[method-assign]
        errors: list[str] = []
        desktop.start_server_logged("127.0.0.1", 1, errors)
        assert errors and "server down" in errors[0]
    finally:
        desktop.app_home = old_home
        desktop.main = old_main
        desktop.show_fatal = old_fatal
        desktop.start_server = old_server
        try:
            (root / desktop.STARTUP_LOG_NAME).unlink()
        except OSError:
            pass
        root.rmdir()


def test_ensure_stdio_and_windowed_uvicorn() -> None:
    import types

    import desktop

    old_out, old_err = sys.stdout, sys.stderr
    old_frozen = getattr(sys, "frozen", None)
    captured: dict = {}
    fake = types.SimpleNamespace(run=lambda app, **kw: captured.update(kw))
    old_uv = sys.modules.get("uvicorn")
    try:
        sys.stdout = None
        sys.stderr = None
        desktop._ensure_stdio()
        assert sys.stdout is not None
        assert sys.stderr is not None
        assert sys.stdout.isatty() is False
        sys.modules["uvicorn"] = fake
        sys.frozen = True  # type: ignore[attr-defined]
        desktop.start_server("127.0.0.1", 8501)
        assert captured.get("log_config") is None
        assert captured.get("use_colors") is False
        assert captured.get("access_log") is False
    finally:
        sys.stdout, sys.stderr = old_out, old_err
        if old_frozen is None:
            if hasattr(sys, "frozen"):
                delattr(sys, "frozen")
        else:
            sys.frozen = old_frozen  # type: ignore[attr-defined]
        if old_uv is None:
            sys.modules.pop("uvicorn", None)
        else:
            sys.modules["uvicorn"] = old_uv


def test_zip_share_skips_live_env() -> None:
    import zipfile

    from zip_share import exe_name, finish_share, platform_tag, zip_share

    assert platform_tag("Darwin") == "macos"
    assert platform_tag("Windows") == "windows"
    assert exe_name("Windows") == "LoanIDResolver.exe"
    assert exe_name("Linux") == "LoanIDResolver"
    root = Path(tempfile.mkdtemp(prefix="lir-zip-"))
    share = root / "LoanIDResolver"
    share.mkdir()
    (share / "LoanIDResolver").write_text("exe", encoding="utf-8")
    (share / ".env").write_text("PGPASSWORD=secret\n", encoding="utf-8")
    (share / ".env.example").write_text("PGPASSWORD=\n", encoding="utf-8")
    (share / "README.txt").write_text("unzip me\n", encoding="utf-8")
    try:
        (share / "LoanIDResolver.exe").write_text("pe", encoding="utf-8")
        example = root / "src.env.example"
        example.write_text("PGHOST=\n", encoding="utf-8")
        archive = finish_share(share, example_env=example, dest_dir=root)
        assert archive.name.startswith("LoanIDResolver-")
        assert archive.suffix == ".zip"
        names = zipfile.ZipFile(archive).namelist()
        assert "LoanIDResolver/LoanIDResolver" in names
        assert "LoanIDResolver/LoanIDResolver.exe" in names
        assert "LoanIDResolver/.env.example" in names
        assert "LoanIDResolver/README.txt" in names
        assert "LoanIDResolver/.env" not in names
        readme = zipfile.ZipFile(archive).read("LoanIDResolver/README.txt").decode("utf-8")
        assert "LoanIDResolver.exe" in readme
        assert "optional" in readme.lower()
        assert "Copy .env.example" not in readme
    finally:
        for path in sorted(root.rglob("*"), reverse=True):
            if path.is_file():
                path.unlink()
            elif path.is_dir():
                path.rmdir()
        root.rmdir()


def test_desktop_opens_browser_url() -> None:
    import desktop

    assert desktop.browse_url("0.0.0.0", 8501) == "http://127.0.0.1:8501"
    assert desktop.browse_url("127.0.0.1", 9000) == "http://127.0.0.1:9000"
    opened: list[str] = []
    desktop.open_browser("http://127.0.0.1:8501", opener=opened.append)
    assert opened == ["http://127.0.0.1:8501"]
    assert desktop.health_ok("http://127.0.0.1:1") is False
    assert desktop.wait_until_healthy("http://127.0.0.1:1", timeout_s=0.2) is False
    assert desktop._browser_is_heavy("/usr/bin/chromium-browser") is True
    assert desktop._browser_is_heavy("/usr/bin/firefox") is False
    old = os.environ.get("LOAN_ID_RESOLVER_BROWSER")
    try:
        os.environ["LOAN_ID_RESOLVER_BROWSER"] = "firefox"
        assert desktop.pick_light_browser() == "firefox"
        os.environ.pop("LOAN_ID_RESOLVER_BROWSER", None)
        with patch.object(desktop.shutil, "which", side_effect=lambda name: {
            "firefox": "/usr/bin/firefox",
            "midori": None,
            "epiphany": None,
            "firefox-esr": None,
            "gnome-www-browser": None,
        }.get(name)):
            assert desktop.pick_light_browser() == "/usr/bin/firefox"
        with patch.object(desktop.shutil, "which", return_value=None):
            assert desktop.pick_light_browser() == ""
    finally:
        if old is None:
            os.environ.pop("LOAN_ID_RESOLVER_BROWSER", None)
        else:
            os.environ["LOAN_ID_RESOLVER_BROWSER"] = old


def test_health_and_meta_without_database() -> None:
    import loan_id_resolver as lir

    handle, path = tempfile.mkstemp(suffix=".env")
    os.close(handle)
    os.unlink(path)
    old_file = lir.CREDENTIALS_FILE
    old_draft = lir.CONSOLE_DRAFT_FILE
    draft_handle, draft_path = tempfile.mkstemp(suffix=".json")
    os.close(draft_handle)
    os.unlink(draft_path)
    lir.CREDENTIALS_FILE = path
    lir.CONSOLE_DRAFT_FILE = draft_path
    old_pg = {k: os.environ.get(k) for k in ("PGHOST", "PGPORT", "PGUSER", "PGPASSWORD", "DB_ENGINE")}
    for key in old_pg:
        os.environ.pop(key, None)
    from fastapi.testclient import TestClient
    from app import app

    client = TestClient(app)
    try:
        health = client.get("/api/health")
        assert health.status_code == 200
        body = health.json()
        assert body["ok"] is True
        assert body["credentials"] is False
        meta = client.get("/api/meta")
        assert meta.status_code == 200
        assert "carbn_qa" in meta.json()["databases"]
        assert meta.json().get("engine") in (None, "postgres")
        page = client.get("/")
        assert page.status_code == 200
        assert b"Carbn Console" in page.content
        assert b"id=\"health-pill\"" in page.content
        assert b"id=\"master-pill\"" in page.content
        assert b"command-well" in page.content
        assert b"search-workspace" in page.content
        assert b"search-stage" in page.content
        assert b"id=\"search-results\"" in page.content
        assert b"overscroll-behavior: contain" in page.content
        assert b"Checking cluster" in page.content
        assert b"system-ui" in page.content
        assert b"fonts.googleapis.com" not in page.content
        assert b"scheduleConsoleChrome" in page.content
        assert b"--primary: #1d4ed8" in page.content
        assert b"fields-creds" in page.content
        assert b"minmax(8.5rem, 0.9fr) minmax(0, 2.2fr) 7.5rem minmax(0, 1.1fr) minmax(0, 1.3fr)" in page.content
        assert b"details[open]" in page.content
        assert b"class=\"compose\"" in page.content or b"class=\"field\"" in page.content
        assert b"input[type=password]" in page.content
        assert b"Enterprise data services" in page.content
        assert b"brand-copy" in page.content
        assert b"#health-pill::before" in page.content
        assert b"id=\"cred-host\"" in page.content
        assert b"id=\"cred-save\"" in page.content
        assert b"renderCredPanel" in page.content
        assert b"optional" in page.content
        assert b"without a .env" in page.content
        empty = client.post("/api/search", json={"value": "  ", "databases": ["carbn_qa"]})
        assert empty.status_code == 400
        denied = client.post("/api/query", json={"database": "carbn_qa", "sql": "DELETE FROM x"})
        assert denied.status_code == 400
        lint_denied = client.post("/api/query/lint", json={"sql": "DELETE FROM x"})
        assert lint_denied.status_code == 200
        assert lint_denied.json()["ok"] is False
        lint_ok = client.post("/api/query/lint", json={"sql": "SELECT 1 LIMIT 1"})
        assert lint_ok.status_code == 200
        assert lint_ok.json()["ok"] is True
        cols_need = client.get("/api/columns")
        assert cols_need.status_code == 422
        assert b"cq-lint" in page.content
        assert b"confirmCqDelete" in page.content
        assert b"cq-delete-row" in page.content
        assert b"data-crud=\"create\"" in page.content
        assert b"id=\"cq-tpl-create\"" in page.content
        assert b"id=\"cq-tpl-copy\"" in page.content
        assert b"function openSidebarInsert" in page.content
        assert b"function flashSidebarCopied" in page.content
        assert b"Run Read" in page.content
        assert b"id=\"cq-table-hist\"" in page.content
        assert b"id=\"cq-crud-confirm\"" in page.content
        assert b"loadTableHist" in page.content
        assert b"confirmCqTypedRestore" in page.content
        assert b"id=\"cq-play\"" in page.content
        assert b"id=\"cq-hl\"" in page.content
        assert b"id=\"cq-console\"" in page.content
        assert b"selectConsoleStatement" in page.content
        assert b"highlightSql" in page.content
        assert b"highlightConsole" in page.content
        assert b"refreshConsoleChrome" in page.content
        assert b"cq-stmt-active" in page.content
        assert b"sql-kw" in page.content
        assert b"id=\"cq-hl\"" in page.content or b'id="cq-hl"' in page.content
        assert b"id=\"cq-popup-run\"" in page.content or b'id="cq-popup-run"' in page.content
        assert b"id=\"cq-fs\"" in page.content or b'id="cq-fs"' in page.content
        assert b"id=\"cq-zoom-in\"" in page.content
        assert b"function clampConsoleZoom" in page.content
        assert b"function nextConsoleZoom" in page.content
        assert b"function bindConsoleZoom" in page.content
        assert b"CQ_COMPLETE_NAV_KEYS" in page.content
        assert b"function completeIndexForItems" in page.content
        assert b"--cq-font-size" in page.content
        assert b"id=\"cq-pop-layer\"" in page.content or b'id="cq-pop-layer"' in page.content
        assert b"result-wrap" in page.content
        assert b"overflow-x: auto" in page.content
        assert b"grid-template-columns: minmax(0, 1fr)" in page.content
        assert b'style="grid-template-columns:1fr"' not in page.content
        assert b"classifyValue" in page.content
        assert b"sqlInsertForRows" in page.content
        assert b"function sqlInsertBlank" in page.content
        assert b"function gridTemplateSql" in page.content
        assert b"function detectSingleTable" in page.content
        assert b"function queryTableLoc" in page.content
        assert b"function flashCopied" in page.content
        assert b"function flashCopyTick" in page.content
        assert b"COPY_TICK_MS = 1000" in page.content
        assert b"copy-tick" in page.content
        assert b"data-expand-table" in page.content
        assert b"function setTableExpanded" in page.content
        assert b"preferTableExpanded" in page.content
        assert b"opts.inPopup" in page.content
        assert b"inPopup: true" in page.content
        assert b'data-pop-expand' in page.content
        assert b"preferTableExpanded && !frame.closest(\".cq-pop\")" in page.content
        assert b"data-focus-console" in page.content
        assert b"function focusQueryConsole" in page.content
        assert b"function setResultFullscreen" in page.content
        assert b"cq-result-fs-on" in page.content
        assert b"flex: 1 1 0" in page.content
        assert b'store.inspectMode = opts.inspectMode || "cell"' in page.content
        assert b"#cq-recents-card" in page.content
        assert b"#cq-recents {" in page.content
        assert b"max-height: min(40vh, 22rem)" in page.content
        assert b"#cq-recents-card {\n      display: flex" not in page.content
        recents_css = page.content.split(b"#cq-recents {", 1)[1].split(b"}", 1)[0]
        assert b"max-height: min(40vh, 22rem)" in recents_css
        assert b"min-height: 0" not in recents_css
        assert b".cq-pop-body .result-wrap.expanded" in page.content
        assert b".cq-pop.expanded .result-wrap" in page.content
        assert b".cq-pop:not(.expanded) .result-wrap.expanded" in page.content
        assert b"max-height: min(52vh, 24rem) !important" in page.content
        assert b"data-tpl-menu" in page.content
        assert b"data-tpl=\"insert\"" in page.content
        assert b"data-insert-sql" not in page.content
        assert b"data-result-table" in page.content
        assert b"data-insert-row" in page.content
        assert b"function parseTypedValue" in page.content
        assert b"function startCellEdit" in page.content
        assert b"function confirmInlineSave" in page.content
        assert b"data-row-save" in page.content
        assert b"data-row-del" in page.content
        assert b"function openActionPop" in page.content
        assert b"popKeepUntil" in page.content
        assert b'querySelectorAll("[data-pop-close]")' in page.content
        assert b'querySelector("[data-pop-close]")?.addEventListener("click", hideCellPop)' not in page.content
        assert b"function focusConfirmBox" in page.content
        assert b'focusConfirmBox(box, "#cq-del-phrase")' in page.content
        assert b'id="cq-del-key"' not in page.content
        assert b"Type <code>DELETE</code> to confirm" in page.content
        assert b"Double-click a cell to edit in a popup" in page.content
        assert b"data-row-inspect" in page.content
        assert b"data-inspect-body" in page.content
        assert b"Double-click a cell to edit" in page.content
        assert b'addEventListener("dblclick"' in page.content
        assert b"function prettyJson" in page.content
        assert b"function structuredPopBody" in page.content
        assert b"function placeNearRect" in page.content
        assert b"if (info.kind === \"json\" || info.kind === \"xml\") openCellPop(td)" in page.content
        assert b"data-find-toggle" in page.content
        assert b"cycleColumnSort" in page.content
        assert b"compareValues" in page.content
        assert b"Click to sort" in page.content
        assert b"th:first-child { z-index: 3; background: var(--chip-bg); }" in page.content
        assert b'id="theme-toggle"' in page.content
        assert b'id="theme-menu"' in page.content
        assert b'html[data-theme="dark"]' in page.content
        assert b'html[data-theme="light"][data-palette="paper"]' in page.content
        assert b'html[data-theme="light"][data-palette="ice"]' in page.content
        assert b'html[data-theme="light"][data-palette="contrast"]' in page.content
        assert b'html[data-theme="dark"][data-palette="ember"]' in page.content
        assert b'html[data-theme="dark"][data-palette="moss"]' in page.content
        assert b'html[data-theme="dark"][data-palette="contrast"]' in page.content
        assert b'lir-theme' in page.content
        assert b"function applyTheme" in page.content
        assert b"function bindThemeToggle" in page.content
        assert b"const THEMES" in page.content
        assert b"input:hover, select:hover, textarea:hover { border-color: var(--line-hover); background-color: var(--card); }" in page.content
        assert b"input:focus, select:focus, textarea:focus" in page.content
        assert b"background-color: var(--card);" in page.content
        assert b"input:hover, select:hover, textarea:hover { border-color: var(--line-hover); background: var(--card); }" not in page.content
        dark_select = page.content.split(b'html[data-theme="dark"] select:not([multiple]) {', 1)[1].split(b"}", 1)[0]
        assert b"background-repeat: no-repeat" in dark_select
        assert b"background-position: right 12px center" in dark_select
        assert b"id=\"cq-demo-table\"" in page.content
        assert b"function demoSortRows" in page.content
        assert b"function loadDemoSortTable" in page.content
        assert b"editable: true, demo: true" in page.content or b"editable: true, demo: true, pop: true" in page.content
        assert b'database: "demo"' in page.content or b"database: \"demo\"" in page.content
        assert b"Zebra" in page.content
        assert b"1207" in page.content
        assert b"saveConsoleDraft" in page.content or b"persistConsoleDraft" in page.content
        assert b"openResultPopup" in page.content
        assert b"identPathAt" in page.content
        assert b"columnClauseAt" in page.content
        assert b"completePathAt" in page.content
        assert b"function currentSelectSql" in page.content
        assert b"const qualify = false;" in page.content
        assert b"function knownDatabase" in page.content
        assert b"if (rest.startsWith(\".\")) continue" in page.content
        assert b"resolveColumnComplete" in page.content
        assert b"resolved_id_databases" in page.content
        assert b'value="static" checked' in page.content
        assert b'value="auto" checked' not in page.content
        assert b'q.set("databases", dbs.join(","))' in page.content
        assert b"databaseForSql" in page.content
        assert b"openConsoleComplete" in page.content
        assert b"id=\"cq-complete\"" in page.content or b'id="cq-complete"' in page.content
        assert b"/api/columns" in page.content
        assert b"inset 3px 0 0" not in page.content
        assert b"ctrlKey" in page.content
        draft = client.put("/api/console-draft", json={"sql": "SELECT 2", "database": "carbn_qa", "row_limit": 50})
        assert draft.status_code == 200
        assert draft.json()["draft"]["sql"] == "SELECT 2"
        got = client.get("/api/console-draft")
        assert got.status_code == 200
        assert got.json()["draft"]["sql"] == "SELECT 2"
        templates = client.get("/api/query/templates", params={"schema": "cam", "table": "loan_folder_mapping"})
        assert templates.status_code == 200
        assert templates.json()["templates"]["read"]["runnable"] is True
        assert templates.json()["templates"]["delete"]["row_only"] is True
        assert "DELETE FROM" not in templates.json()["templates"]["delete"]["sql"]
        assert b"Delete row" in page.content
        assert b"renderRowDeleteForm" in page.content
        assert b"Tables cannot be dropped" in page.content
        assert b"id=\"cred-engine\"" in page.content
        assert b"fillDatabaseLists" in page.content
        assert b"AbortController" in page.content
        assert b"apiErrorMessage" in page.content
        assert b"id=\"cq-schema-status\"" in page.content or b"id='cq-schema-status'" in page.content
        assert b"timeoutMs" in page.content
        assert b"could not reach the Carbn Console service" in page.content
        assert b"Loading schemas" in page.content
        assert b"MySQL" in page.content
        assert b"id=\"tab-history\"" in page.content
        assert b"loadOverallHistory" in page.content
        assert b"/api/overall-history" in page.content
        detail = denied.json()["detail"].lower()
        assert "select" in detail or "disallowed" in detail or "keyword" in detail
    finally:
        lir.CREDENTIALS_FILE = old_file
        lir.CONSOLE_DRAFT_FILE = old_draft
        if os.path.exists(draft_path):
            os.unlink(draft_path)
        for key, value in old_pg.items():
            if value is None:
                os.environ.pop(key, None)
            else:
                os.environ[key] = value


def test_local_credentials_persist_and_http() -> None:
    import app as appmod
    import loan_id_resolver as lir
    from fastapi.testclient import TestClient

    handle, path = tempfile.mkstemp(suffix=".env")
    os.close(handle)
    os.unlink(path)
    old_file = lir.CREDENTIALS_FILE
    old_env = {k: os.environ.get(k) for k in ("PGHOST", "PGPORT", "PGUSER", "PGPASSWORD", "DB_ENGINE")}
    for key in old_env:
        os.environ.pop(key, None)
    lir.CREDENTIALS_FILE = path
    try:
        saved = save_local_credentials({
            "PGHOST": "db.example",
            "PGPORT": "5432",
            "PGUSER": "reader",
            "PGPASSWORD": "s3cret",
        })
        assert saved == path
        assert os.path.exists(path)
        loaded = load_local_credentials()
        assert loaded["PGHOST"] == "db.example"
        assert loaded["PGPASSWORD"] == "s3cret"
        apply_local_credentials(override=True)
        assert os.environ["PGHOST"] == "db.example"
        status = credentials_status()
        assert status["credentials"] is True
        assert status["saved_locally"] is True
        assert status["source"] == "local"
        assert status["engine"] == "postgres"
        assert "s3cret" not in json.dumps(status)

        client = TestClient(appmod.app)
        http = client.get("/api/credentials")
        assert http.status_code == 200
        assert http.json()["host"] == "db.example"
        assert "password" not in http.json() or http.json().get("password") in (None, "")
        assert "s3cret" not in http.text

        denied = client.post("/api/credentials", json={"host": "", "user": "x", "password": "p"})
        assert denied.status_code == 400
        ok = client.post(
            "/api/credentials",
            json={"host": "db2.example", "port": 6543, "user": "u2", "password": "p2"},
        )
        assert ok.status_code == 200, ok.text
        assert ok.json()["host"] == "db2.example"
        assert ok.json()["credentials"] is True
        assert os.environ["PGHOST"] == "db2.example"
        assert load_local_credentials()["PGPASSWORD"] == "p2"

        cleared = client.delete("/api/credentials")
        assert cleared.status_code == 200
        assert cleared.json()["saved_locally"] is False
        assert not os.path.exists(path)
    finally:
        lir.CREDENTIALS_FILE = old_file
        try:
            os.unlink(path)
        except OSError:
            pass
        for key, value in old_env.items():
            if value is None:
                os.environ.pop(key, None)
            else:
                os.environ[key] = value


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


def test_console_draft_roundtrip() -> None:
    import loan_id_resolver as lir
    from loan_id_resolver import load_console_draft, save_console_draft

    handle, path = tempfile.mkstemp(suffix=".json")
    os.close(handle)
    os.unlink(path)
    old = lir.CONSOLE_DRAFT_FILE
    try:
        lir.CONSOLE_DRAFT_FILE = path
        assert load_console_draft() == {}
        saved = save_console_draft("SELECT 9", "carbn_qa", 80)
        assert saved["sql"] == "SELECT 9"
        assert saved["row_limit"] == 80
        got = load_console_draft()
        assert got["database"] == "carbn_qa"
        assert got["sql"] == "SELECT 9"
    finally:
        lir.CONSOLE_DRAFT_FILE = old
        if os.path.exists(path):
            os.unlink(path)


class _FakeCur:
    def __init__(self, rowcount: int = 1) -> None:
        self.rowcount = rowcount
        self.executed: list[tuple[object, object]] = []

    def __enter__(self) -> "_FakeCur":
        return self

    def __exit__(self, *args: object) -> None:
        return None

    def execute(self, query: object, params: object = None) -> None:
        self.executed.append((query, params))


class _FakeConn:
    def __init__(self, cur: _FakeCur) -> None:
        self._cur = cur
        self.session: dict[str, object] = {}

    def __enter__(self) -> "_FakeConn":
        return self

    def __exit__(self, *args: object) -> None:
        return None

    def set_session(self, **kwargs: object) -> None:
        self.session.update(kwargs)
        self._cur.session = self.session

    def cursor(self) -> _FakeCur:
        return self._cur


def test_generic_delete_restore_integration() -> None:
    """HTTP delete → history → restore, with typed confirm and a fake DB."""
    from fastapi.testclient import TestClient
    import app as appmod
    import loan_id_resolver as lir

    handle, path = tempfile.mkstemp(suffix=".json")
    os.close(handle)
    old_hist = lir.GENERIC_EDIT_HISTORY_FILE
    cur = _FakeCur(rowcount=1)
    creds = {"host": "h", "port": 5432, "user": "u", "password": "p", "connect_timeout": 5}
    row = {"id": "L-99", "status": "open", "note": "keep"}
    body = {
        "database": "carbn_qa",
        "schema": "cam",
        "table": "loan_folder_mapping",
        "key_column": "id",
        "key_value": "L-99",
        "row": row,
    }
    try:
        lir.GENERIC_EDIT_HISTORY_FILE = path
        lir.save_generic_edit_history([])
        with patch.object(appmod, "_creds", return_value=creds), patch.object(
            lir, "connect", side_effect=lambda cfg: _FakeConn(cur)
        ):
            client = TestClient(appmod.app)
            denied = client.post("/api/generic-row/delete", json={**body, "confirm_phrase": "delete", "confirm_key": "L-99"})
            assert denied.status_code == 400
            assert "DELETE" in denied.json()["detail"]
            missing_row = client.post(
                "/api/generic-row/delete",
                json={**body, "row": {}, "confirm_phrase": "DELETE", "confirm_key": "L-99"},
            )
            assert missing_row.status_code == 400
            no_col = client.post(
                "/api/generic-row/delete",
                json={**body, "key_column": "", "confirm_phrase": "DELETE", "confirm_key": "L-99"},
            )
            assert no_col.status_code == 400
            assert "key column" in no_col.json()["detail"].lower()

            ok = client.post("/api/generic-row/delete", json={**body, "confirm_phrase": "DELETE", "confirm_key": "nope"})
            assert ok.status_code == 200, ok.text
            assert ok.json()["deleted"] == 1
            assert cur.executed, "delete must hit the fake cursor"
            assert cur.session.get("autocommit") is True

            hist = client.get(
                "/api/generic-history",
                params={"db": "carbn_qa", "schema": "cam", "table": "loan_folder_mapping", "key_column": "id", "key_value": "L-99"},
            )
            assert hist.status_code == 200
            entries = hist.json()["entries"]
            assert len(entries) == 1
            assert entries[0]["action"] == "delete"
            assert entries[0]["changes"]["status"]["old"] == "open"
            entry_id = entries[0]["id"]

            no_typed = client.post(
                "/api/generic-restore",
                json={**{k: body[k] for k in ("database", "schema", "table", "key_column", "key_value")}, "entry_id": entry_id},
            )
            assert no_typed.status_code == 400

            restored = client.post(
                "/api/generic-restore",
                json={
                    **{k: body[k] for k in ("database", "schema", "table", "key_column", "key_value")},
                    "entry_id": entry_id,
                    "confirm_phrase": "RESTORE",
                    "confirm_key": "L-99",
                },
            )
            assert restored.status_code == 200, restored.text
            assert restored.json()["action"] == "delete"
            assert len(cur.executed) >= 2

            hist2 = client.get(
                "/api/generic-history",
                params={"db": "carbn_qa", "schema": "cam", "table": "loan_folder_mapping", "key_column": "id", "key_value": "L-99"},
            )
            actions = [e["action"] for e in hist2.json()["entries"]]
            assert actions[0] == "restore"
            assert "delete" in actions

            bad_ins = client.post(
                "/api/generic-row/insert",
                json={"database": "carbn_qa", "schema": "cam", "table": "loan_folder_mapping", "confirm_phrase": "create", "confirm_table": "loan_folder_mapping", "values": {"id": "N-1"}},
            )
            assert bad_ins.status_code == 400
            ins = client.post(
                "/api/generic-row/insert",
                json={"database": "carbn_qa", "schema": "cam", "table": "loan_folder_mapping", "confirm_phrase": "CREATE", "confirm_table": "loan_folder_mapping", "values": {"id": "N-1", "status": "new"}},
            )
            assert ins.status_code == 200, ins.text
            assert ins.json()["inserted"] == 1
    finally:
        lir.GENERIC_EDIT_HISTORY_FILE = old_hist
        os.unlink(path)


def test_resolve_row_key() -> None:
    from loan_id_resolver import resolve_row_key

    assert resolve_row_key({"id": "1", "name": "a"}, "name") == ("name", "a")
    assert resolve_row_key({"id": "1", "name": "a"}) == ("id", "1")
    assert resolve_row_key({"name": "a", "note": ""}) == ("name", "a")
    try:
        resolve_row_key({"name": "", "note": None})
    except ValueError:
        pass
    else:
        raise AssertionError("empty values must fail")


def test_generic_create_update_restore_integration() -> None:
    """Create and update write table history; restore undoes each like delete."""
    from fastapi.testclient import TestClient
    import app as appmod
    import loan_id_resolver as lir

    handle, path = tempfile.mkstemp(suffix=".json")
    os.close(handle)
    old_hist = lir.GENERIC_EDIT_HISTORY_FILE
    cur = _FakeCur(rowcount=1)
    creds = {"host": "h", "port": 5432, "user": "u", "password": "p", "connect_timeout": 5}
    loc = {"database": "carbn_qa", "schema": "cam", "table": "loan_folder_mapping"}
    try:
        lir.GENERIC_EDIT_HISTORY_FILE = path
        lir.save_generic_edit_history([])
        with patch.object(appmod, "_creds", return_value=creds), patch.object(
            lir, "connect", side_effect=lambda cfg: _FakeConn(cur)
        ):
            client = TestClient(appmod.app)
            ins = client.post(
                "/api/generic-row/insert",
                json={
                    **loc,
                    "confirm_phrase": "CREATE",
                    "confirm_table": "loan_folder_mapping",
                    "values": {"id": "N-1", "status": "new"},
                },
            )
            assert ins.status_code == 200, ins.text
            assert ins.json()["inserted"] == 1
            assert ins.json()["key_column"] == "id"
            assert ins.json()["key_value"] == "N-1"

            table_hist = client.get(
                "/api/generic-history",
                params={"db": "carbn_qa", "schema": "cam", "table": "loan_folder_mapping"},
            )
            assert table_hist.status_code == 200
            created = table_hist.json()["entries"]
            assert len(created) == 1
            assert created[0]["action"] == "create"
            create_id = created[0]["id"]

            no_typed = client.post(
                "/api/generic-restore",
                json={**loc, "key_column": "id", "key_value": "N-1", "entry_id": create_id},
            )
            assert no_typed.status_code == 400
            assert "RESTORE" in no_typed.json()["detail"]

            undone = client.post(
                "/api/generic-restore",
                json={
                    **loc,
                    "key_column": "id",
                    "key_value": "N-1",
                    "entry_id": create_id,
                    "confirm_phrase": "RESTORE",
                    "confirm_key": "N-1",
                },
            )
            assert undone.status_code == 200, undone.text
            assert undone.json()["action"] == "create"
            assert undone.json()["key_column"] == "id"
            assert len(cur.executed) >= 2

            edited = client.put(
                "/api/generic-row",
                json={
                    **loc,
                    "key_column": "id",
                    "key_value": "N-1",
                    "changes": {"status": "closed"},
                    "diffs": {"status": {"old": "new", "new": "closed"}},
                },
            )
            assert edited.status_code == 200, edited.text
            hist = client.get(
                "/api/generic-history",
                params={"db": "carbn_qa", "schema": "cam", "table": "loan_folder_mapping"},
            )
            actions = [e["action"] for e in hist.json()["entries"]]
            assert actions[0] == "edit"
            assert "create" in actions
            assert "restore" in actions
            edit_id = hist.json()["entries"][0]["id"]

            restored_edit = client.post(
                "/api/generic-restore",
                json={**loc, "key_column": "id", "key_value": "N-1", "entry_id": edit_id},
            )
            assert restored_edit.status_code == 200, restored_edit.text
            assert restored_edit.json()["action"] == "edit"
            after = client.get(
                "/api/generic-history",
                params={"db": "carbn_qa", "schema": "cam", "table": "loan_folder_mapping"},
            )
            assert after.json()["entries"][0]["action"] == "restore"
    finally:
        lir.GENERIC_EDIT_HISTORY_FILE = old_hist
        os.unlink(path)


def test_mysql_engine_quote_and_search_blocked() -> None:
    import app as appmod
    from fastapi.testclient import TestClient

    old = os.environ.get("DB_ENGINE")
    handle, path = tempfile.mkstemp(suffix=".env")
    os.close(handle)
    os.unlink(path)
    old_file = None
    import loan_id_resolver as lir
    old_file = lir.CREDENTIALS_FILE
    old_pg = {k: os.environ.get(k) for k in ("PGHOST", "PGPORT", "PGUSER", "PGPASSWORD", "DB_ENGINE")}
    try:
        os.environ.pop("DB_ENGINE", None)
        assert db_engine() == "postgres"
        assert quote_sql_ident("cam") == '"cam"'
        os.environ["DB_ENGINE"] = "mysql"
        assert db_engine() == "mysql"
        assert quote_sql_ident("cam") == "`cam`"
        assert quote_sql_ident("a`b") == "`a``b`"
        lir.CREDENTIALS_FILE = path
        save_local_credentials({
            "PGHOST": "mysql.example",
            "PGPORT": "3306",
            "PGUSER": "reader",
            "PGPASSWORD": "s3cret",
            "DB_ENGINE": "mysql",
        })
        apply_local_credentials(override=True)
        status = credentials_status()
        assert status["engine"] == "mysql"
        assert status["port"] == "3306"
        client = TestClient(appmod.app)
        denied = client.post("/api/search", json={"value": "x", "databases": ["app"]})
        assert denied.status_code == 400
        assert "mysql" in denied.json()["detail"].lower()
        creds = client.post(
            "/api/credentials",
            json={"host": "mysql2.example", "port": 3306, "user": "u", "password": "p", "engine": "mysql"},
        )
        assert creds.status_code == 200, creds.text
        assert creds.json()["engine"] == "mysql"
        meta = client.get("/api/meta")
        assert meta.status_code == 200
        assert meta.json()["engine"] == "mysql"
    finally:
        lir.CREDENTIALS_FILE = old_file
        try:
            os.unlink(path)
        except OSError:
            pass
        for key, value in old_pg.items():
            if value is None:
                os.environ.pop(key, None)
            else:
                os.environ[key] = value
        if old is None:
            os.environ.pop("DB_ENGINE", None)
        else:
            os.environ["DB_ENGINE"] = old


def test_delete_generic_row_refuses_blank_key() -> None:
    try:
        delete_generic_row({}, "db", "s", "t", "", "1")
    except ValueError as exc:
        assert "key column" in str(exc).lower()
    else:
        raise AssertionError("blank key column must fail")
    try:
        delete_generic_row({}, "db", "s", "t", "id", "")
    except ValueError as exc:
        assert "key value" in str(exc).lower()
    else:
        raise AssertionError("blank key value must fail")


def test_overall_history_merges_sources() -> None:
    from fastapi.testclient import TestClient
    import app as appmod
    import loan_id_resolver as lir
    from loan_id_resolver import (
        add_edit_history_entry,
        add_generic_edit_history_entry,
        add_recent_query,
        build_overall_history,
    )

    files = {}
    old = {}
    for attr in ("EDIT_HISTORY_FILE", "GENERIC_EDIT_HISTORY_FILE", "RECENT_QUERIES_FILE"):
        handle, path = tempfile.mkstemp(suffix=".json")
        os.close(handle)
        os.unlink(path)
        files[attr] = path
        old[attr] = getattr(lir, attr)
        setattr(lir, attr, path)
    try:
        add_edit_history_entry("L-1", {"status": {"old": "open", "new": "closed"}})
        add_generic_edit_history_entry(
            "carbn_qa", "cam", "loan_folder_mapping", "id", "L-9",
            {"note": {"old": "a", "new": "b"}}, action="edit",
        )
        add_recent_query("carbn_qa", "SELECT 1")
        pack = build_overall_history()
        assert pack["counts"]["all"] == 3
        assert pack["counts"]["loan"] == 1
        assert pack["counts"]["row"] == 1
        assert pack["counts"]["query"] == 1
        kinds = {e["kind"] for e in pack["entries"]}
        assert kinds == {"loan", "row", "query"}
        loans = build_overall_history(kind="loan")
        assert all(e["kind"] == "loan" for e in loans["entries"])
        found = build_overall_history(query="SELECT")
        assert found["counts"]["query"] == 1
        assert found["counts"]["loan"] == 0
        client = TestClient(appmod.app)
        http = client.get("/api/overall-history", params={"kind": "all"})
        assert http.status_code == 200
        assert http.json()["counts"]["all"] == 3
        assert any(e.get("kind") == "query" for e in http.json()["entries"])
    finally:
        for attr, path in files.items():
            setattr(lir, attr, old[attr])
            try:
                os.unlink(path)
            except OSError:
                pass


def test_require_typed_confirmation_and_snapshot() -> None:
    from loan_id_resolver import (
        DELETE_CONFIRM_PHRASE,
        require_typed_confirmation,
        snapshot_row_diffs,
    )

    require_typed_confirmation("DELETE", DELETE_CONFIRM_PHRASE, "k1", "k1")
    require_typed_confirmation("DELETE", DELETE_CONFIRM_PHRASE, require_key=False)
    require_typed_confirmation("DELETE", DELETE_CONFIRM_PHRASE, "wrong", "k1", require_key=False)
    try:
        require_typed_confirmation("delete", DELETE_CONFIRM_PHRASE, "k1", "k1")
    except ValueError:
        pass
    else:
        raise AssertionError("lowercase phrase must fail")
    try:
        require_typed_confirmation("DELETE", DELETE_CONFIRM_PHRASE, "wrong", "k1")
    except ValueError:
        pass
    else:
        raise AssertionError("mismatched key must fail when require_key")
    diffs = snapshot_row_diffs({"id": 1, "name": "a"})
    assert diffs["id"]["old"] == 1
    assert diffs["name"]["new"] is None


def test_column_sort_cycle_js() -> None:
    html = (HERE / "static" / "index.html").read_text(encoding="utf-8")
    start = html.index("function compareValues")
    end = html.index("function bindOneTable")
    helpers = html[start:end]
    script = r"""
function valueText(v) {
  if (v == null) return "";
  if (typeof v === "object") {
    try { return JSON.stringify(v); } catch { return String(v); }
  }
  return String(v);
}
function displayRowValue(store, ri, col) {
  if (store.edits && store.edits[ri] && Object.prototype.hasOwnProperty.call(store.edits[ri], col)) {
    return store.edits[ri][col];
  }
  const row = store.rows[ri];
  return row ? row[col] : null;
}
""" + helpers + r"""
const rows = [
  {id: "L-1002", amount: 1202, record_name: "Folder 2"},
  {id: "L-1000", amount: 1200, record_name: "Folder 0"},
  {id: "L-1001", amount: 1201, record_name: "Folder 1"},
];
const cols = ["id", "amount", "record_name"];
const store = {rows, cols};
const ths = cols.map((name, i) => {
  const attrs = {};
  return {
    dataset: {c: String(i)},
    setAttribute(k, v) { attrs[k] = v; },
    removeAttribute(k) { delete attrs[k]; },
    getAttribute(k) { return attrs[k]; },
  };
});
const trs = rows.map((_, i) => ({dataset: {r: String(i)}}));
const tbody = {
  nodes: [...trs],
  querySelectorAll() { return this.nodes; },
  appendChild(tr) {
    this.nodes = this.nodes.filter((n) => n !== tr);
    this.nodes.push(tr);
    return tr;
  },
};
const frame = {
  dataset: {},
  querySelector(sel) { if (sel === "tbody") return tbody; return null; },
  querySelectorAll(sel) { if (sel === "th[data-c]") return ths; return []; },
};
function tableStoreOf() { return store; }
function ids() { return tbody.nodes.map((tr) => rows[Number(tr.dataset.r)].id); }

cycleColumnSort(frame, 1);
if (ids().join(",") !== "L-1000,L-1001,L-1002") throw new Error("asc amount: " + ids());
if (ths[1].getAttribute("aria-sort") !== "ascending") throw new Error("asc aria");
cycleColumnSort(frame, 1);
if (ids().join(",") !== "L-1002,L-1001,L-1000") throw new Error("desc amount: " + ids());
if (ths[1].getAttribute("aria-sort") !== "descending") throw new Error("desc aria");
cycleColumnSort(frame, 1);
if (ids().join(",") !== "L-1002,L-1000,L-1001") throw new Error("original: " + ids());
if (ths[1].getAttribute("aria-sort")) throw new Error("cleared aria");
cycleColumnSort(frame, 2);
if (ids().join(",") !== "L-1000,L-1001,L-1002") throw new Error("asc name: " + ids());
cycleColumnSort(frame, 0);
if (ids().join(",") !== "L-1000,L-1001,L-1002") throw new Error("switch col: " + ids());
console.log("ok");
"""
    proc = subprocess.run(
        ["node", "-e", script],
        cwd=str(HERE),
        capture_output=True,
        text=True,
        check=False,
    )
    if proc.returncode != 0:
        raise AssertionError(proc.stderr or proc.stdout)


def test_demo_sort_rows_are_unsorted() -> None:
    html = (HERE / "static" / "index.html").read_text(encoding="utf-8")
    start = html.index("function demoSortRows")
    end = html.index("function loadDemoSortTable")
    script = html[start:end] + "const rows = demoSortRows(); console.log(JSON.stringify(rows.map(r => [r.id, r.amount, r.record_name])));"
    proc = subprocess.run(["node", "-e", script], capture_output=True, text=True, check=False)
    if proc.returncode != 0:
        raise AssertionError(proc.stderr or proc.stdout)
    rows = json.loads(proc.stdout.strip().splitlines()[-1])
    ids = [r[0] for r in rows]
    amounts = [r[1] for r in rows]
    names = [r[2] for r in rows]
    assert ids != sorted(ids)
    assert amounts != sorted(amounts)
    assert names != sorted(names)
    assert "L-1000" in ids and "Zebra" in names and 1207 in amounts


def test_sql_column_complete_js() -> None:
    html = (HERE / "static" / "index.html").read_text(encoding="utf-8")
    start = html.index("function readIdentBack")
    end = html.index("function caretClientPoint")
    script = "const state = {meta: {databases: ['carbn_qa', 'carbn_dev']}};\n" + html[start:end] + r"""
function check(name, cond) { if (!cond) throw new Error(name); }
const where = "SELECT * FROM cam.loan_folder_mapping WHERE ";
const wp = completePathAt(where, where.length);
check("where kind", wp && wp.kind === "column" && wp.filter === "");
const whereCol = "SELECT * FROM cam.loan_folder_mapping WHERE amo";
const wc = completePathAt(whereCol, whereCol.length);
check("where filter", wc && wc.kind === "column" && wc.filter === "amo");
const order = "SELECT * FROM cam.t ORDER BY amount";
const op = completePathAt(order, order.length);
check("order by", op && op.kind === "column" && op.filter === "amount");
const order2 = "SELECT * FROM cam.t ORDER BY amount, ";
check("order comma", completePathAt(order2, order2.length)?.kind === "column");
const grp = "SELECT * FROM cam.t GROUP BY ";
check("group by", completePathAt(grp, grp.length)?.kind === "column");
const and = "SELECT * FROM cam.t WHERE id = 1 AND ";
check("and", completePathAt(and, and.length)?.kind === "column");
const fromDot = "SELECT * FROM cam.";
const fd = completePathAt(fromDot, fromDot.length);
check("from dotted", fd && fd.dotted && fd.kind !== "column");
const dbDot = "select * from carbn_qa.";
const dp = completePathAt(dbDot, dbDot.length);
check("db dotted path", dp && dp.dotted && dp.parts.length === 1 && dp.parts[0].name === "carbn_qa");
check("db dotted not column", dp.kind !== "column");
check("incomplete from db", tablesFromSql(dbDot).length === 0);
check("incomplete from schema", tablesFromSql(fromDot).length === 0);
check("known db", knownDatabase("CARBN_QA") === "carbn_qa");
const sel = "SELECT nam";
check("select list", completePathAt(sel, sel.length)?.filter === "nam");
const star = "SELECT * ";
check("select star", completePathAt(star, star.length) == null);
const locs = tablesFromSql("SELECT * FROM cam.loan_folder_mapping m JOIN other.foo f ON f.id = m.id");
check("tables", locs.length === 2 && locs[0].alias === "m" && locs[1].table === "foo" && locs[1].schema === "other");
const three = tablesFromSql("select * from carbn_dev.cam.loan_folder_mapping order by created_at desc limit 5");
check("three-part", three.length === 1 && three[0].db === "carbn_dev" && three[0].schema === "cam" && three[0].table === "loan_folder_mapping");
const multi = ["SELECT * FROM cam.foo", "SELECT * FROM cam.loan_folder_mapping", "ORDER BY "].join("\n");
const cur = currentSelectSql(multi, multi.length);
check("current select", /loan_folder_mapping/.test(cur) && cur.indexOf("cam.foo") < 0);
const onlyCur = tablesFromSql(cur);
check("current tables", onlyCur.length === 1 && onlyCur[0].table === "loan_folder_mapping");
check("quote plain", quoteCompleteIdent("amount") === "amount");
check("quote dotted", quoteCompleteIdent("loan_folder_mapping.amount") === "loan_folder_mapping.amount");
check("quote odd", quoteCompleteIdent("odd-name") === '"odd-name"');
console.log("ok");
"""
    proc = subprocess.run(["node", "-e", script], capture_output=True, text=True, check=False)
    if proc.returncode != 0:
        raise AssertionError(proc.stderr or proc.stdout)


def test_select_console_statement_js() -> None:
    html = (HERE / "static" / "index.html").read_text(encoding="utf-8")
    start = html.index("function splitConsoleStatements")
    end = html.index("function consoleSql")
    script = html[start:end] + r"""
function check(name, cond) { if (!cond) throw new Error(name); }
const buf = "SELECT 1;\nSELECT 2";
check("first", selectConsoleStatement(buf, 0).sql === "SELECT 1");
check("second", selectConsoleStatement(buf, buf.indexOf("SELECT 2")).sql === "SELECT 2");
check("after semi", selectConsoleStatement(buf, buf.indexOf(";") + 1).sql === "SELECT 1");
check("eof semi", selectConsoleStatement("SELECT 1;", 8).sql === "SELECT 1");
console.log("ok");
"""
    proc = subprocess.run(["node", "-e", script], capture_output=True, text=True, check=False)
    if proc.returncode != 0:
        raise AssertionError(proc.stderr or proc.stdout)


def test_result_table_has_no_key_dropdown() -> None:
    html = (HERE / "static" / "index.html").read_text(encoding="utf-8")
    assert "function guessKeyCol" in html
    assert "keyCol: guessKeyCol(cols)" in html
    assert '<select data-key-col>' not in html
    assert "Key <select data-key-col>" not in html
    toolbar = html[html.index("class=\"result-toolbar\"") : html.index("data-find-toggle")]
    assert "data-key-col" not in toolbar
    assert "${opts.demo}" not in html
    assert "${opts.demo" in html


def test_parse_typed_value_and_key_guess_js() -> None:
    html = (HERE / "static" / "index.html").read_text(encoding="utf-8")
    start = html.index("function guessKeyCol")
    end = html.index("function cellEditorHTML")
    script = html[start:end] + r"""
const cols = ["carbn_loan_id", "status", "amount"];
if (guessKeyCol(cols) !== "carbn_loan_id") throw new Error("key " + guessKeyCol(cols));
if (guessKeyCol(["name", "loan_id"]) !== "loan_id") throw new Error("idish");
if (parseTypedValue("bool", "true", false) !== true) throw new Error("bool true");
if (parseTypedValue("bool", "FALSE", false) !== false) throw new Error("bool false");
if (parseTypedValue("bool", "x", true) !== null) throw new Error("bool null");
if (parseTypedValue("number", "12.5", false) !== 12.5) throw new Error("number");
const obj = parseTypedValue("json", '{"a":1}', false);
if (obj.a !== 1) throw new Error("json");
if (parseTypedValue("text", "hi", false) !== "hi") throw new Error("text");
if (!valuesEqual(null, null)) throw new Error("null eq");
if (prettyJson('{"a":1}') !== '{\n  "a": 1\n}') throw new Error("pretty " + prettyJson('{"a":1}'));
if (prettyJson(null) !== "null") throw new Error("pretty null");
console.log("ok");
"""
    proc = subprocess.run(["node", "-e", script], capture_output=True, text=True, check=False)
    if proc.returncode != 0:
        raise AssertionError(proc.stderr or proc.stdout)


def test_structured_pop_body_js() -> None:
    html = (HERE / "static" / "index.html").read_text(encoding="utf-8")
    esc = html[html.index("function esc("):html.index("function cell(")]
    classify = html[html.index("function classifyValue"):html.index("function cellMarkup")]
    pretty = html[html.index("function prettyJson"):html.index("function parseTypedValue")]
    body = html[html.index("function structuredPopBody"):html.index("function openCellPop")]
    script = esc + classify + pretty + body + r"""
const json = classifyValue({senderLoanId: "S0", flags: {ok: true}, tags: ["qa"]});
const jsonHtml = structuredPopBody(json);
if (json.kind !== "json") throw new Error("kind " + json.kind);
if (!jsonHtml.includes("cell-kv")) throw new Error("missing kv");
if (!jsonHtml.includes("senderLoanId")) throw new Error("missing key");
if (!jsonHtml.includes("flags")) throw new Error("missing flags");
if (!jsonHtml.includes("[1]")) throw new Error("missing tags preview");
const xml = classifyValue('<loan id="1"><status>open</status></loan>');
const xmlHtml = structuredPopBody(xml);
if (xml.kind !== "xml") throw new Error("xml kind " + xml.kind);
if (!xmlHtml.includes("&lt;status&gt;")) throw new Error("xml body " + xmlHtml);
if (xmlHtml.includes("cell-kv")) throw new Error("xml should not use kv");
console.log("ok");
"""
    proc = subprocess.run(["node", "-e", script], capture_output=True, text=True, check=False)
    if proc.returncode != 0:
        raise AssertionError(proc.stderr or proc.stdout)


def test_grid_template_sql_js() -> None:
    html = (HERE / "static" / "index.html").read_text(encoding="utf-8")
    start = html.index("function sqlIdent")
    end = html.index("function columnKinds")
    script = "const state = {meta: {engine: 'postgres'}};\n" + html[start:end] + r"""
const loc = {schema: "cam", table: "loan_folder_mapping"};
const row = {id: "L-1", status: "open"};
const blank = sqlInsertBlank(["id", "status"], loc);
if (!blank.includes('INSERT INTO "cam"."loan_folder_mapping"')) throw new Error("blank insert " + blank);
if (!blank.includes("NULL, NULL")) throw new Error("blank vals " + blank);
const sel = sqlSelectForLoc(loc, ["id", "status"]);
if (!sel.startsWith('SELECT "id", "status" FROM "cam"."loan_folder_mapping"')) throw new Error("select " + sel);
const upd = sqlUpdateForRow(row, loc, "id");
if (!upd.includes('UPDATE "cam"."loan_folder_mapping" SET "status" = \'open\'')) throw new Error("update " + upd);
if (!upd.includes('WHERE "id" = \'L-1\'')) throw new Error("update where " + upd);
const del = sqlDeleteForRow(row, loc, "id");
if (del !== 'DELETE FROM "cam"."loan_folder_mapping" WHERE "id" = \'L-1\';') throw new Error("delete " + del);
const ins = sqlInsertForRows([row], loc);
if (!ins.includes("VALUES")) throw new Error("insert rows " + ins);
console.log("ok");
"""
    proc = subprocess.run(["node", "-e", script], capture_output=True, text=True, check=False)
    if proc.returncode != 0:
        raise AssertionError(proc.stderr or proc.stdout)


def test_detect_single_table_js() -> None:
    html = (HERE / "static" / "index.html").read_text(encoding="utf-8")
    start = html.index("function unquoteSqlIdent")
    end = html.index("function renderQuery")
    script = html[start:end] + r"""
const want = {schema: "cam", table: "loan_folder_mapping"};
const quoted = 'SELECT "id", "status" FROM "cam"."loan_folder_mapping" LIMIT 100';
const got = detectSingleTable(quoted);
if (!got || got.schema !== want.schema || got.table !== want.table) throw new Error("quoted " + JSON.stringify(got));
const loc = queryTableLoc({sql: quoted, database: "carbn_dev"});
if (!loc || loc.database !== "carbn_dev" || loc.schema !== "cam") throw new Error("loc " + JSON.stringify(loc));
if (detectSingleTable("SELECT * FROM cam.a JOIN cam.b ON true")) throw new Error("join");
if (detectSingleTable("SELECT * FROM loan_folder_mapping")) throw new Error("bare");
const ticks = detectSingleTable("SELECT * FROM `cam`.`loan_folder_mapping` AS t");
if (!ticks || ticks.table !== "loan_folder_mapping") throw new Error("ticks " + JSON.stringify(ticks));
console.log("ok");
"""
    proc = subprocess.run(["node", "-e", script], capture_output=True, text=True, check=False)
    if proc.returncode != 0:
        raise AssertionError(proc.stderr or proc.stdout)


def test_console_zoom_js() -> None:
    html = (HERE / "static" / "index.html").read_text(encoding="utf-8")
    start = html.index("const CQ_ZOOM_MIN")
    end = html.index("function applyConsoleZoom")
    script = html[start:end] + r"""
if (clampConsoleZoom(9) !== 10) throw new Error("min " + clampConsoleZoom(9));
if (clampConsoleZoom(40) !== 32) throw new Error("max " + clampConsoleZoom(40));
if (clampConsoleZoom("nope") !== 13) throw new Error("nan");
if (consoleZoomPercent(13) !== 100) throw new Error("pct default");
if (consoleZoomPercent(26) !== 200) throw new Error("pct 200 " + consoleZoomPercent(26));
const smaller = nextConsoleZoom(13, 100, 0);
if (!(smaller < 13)) throw new Error("wheel out " + smaller);
const bigger = nextConsoleZoom(13, -100, 0);
if (!(bigger > 13)) throw new Error("wheel in " + bigger);
if (nextConsoleZoom(13, 0, 0) !== 13) throw new Error("zero delta");
console.log("ok");
"""
    proc = subprocess.run(["node", "-e", script], capture_output=True, text=True, check=False)
    if proc.returncode != 0:
        raise AssertionError(proc.stderr or proc.stdout)


def test_copy_tick_js() -> None:
    html = (HERE / "static" / "index.html").read_text(encoding="utf-8")
    start = html.index("const COPY_TICK_MS")
    end = html.index("function guessKeyCol")
    script = html[start:end] + r"""
if (COPY_TICK_MS !== 1000) throw new Error("tick ms " + COPY_TICK_MS);
const classes = new Set();
const btn = {
  dataset: {},
  innerHTML: "Copy",
  classList: { add(c) { classes.add(c); }, remove(c) { classes.delete(c); } },
  setAttribute() {},
  removeAttribute() {},
};
flashCopyTick(btn);
if (!classes.has("copied")) throw new Error("missing copied class");
if (!String(btn.innerHTML).includes("copy-tick") || !String(btn.innerHTML).includes("✓")) throw new Error("tick html " + btn.innerHTML);
if (btn.dataset.copyLabel !== "Copy") throw new Error("label");
console.log("ok");
"""
    proc = subprocess.run(["node", "-e", script], capture_output=True, text=True, check=False)
    if proc.returncode != 0:
        raise AssertionError(proc.stderr or proc.stdout)


def test_theme_toggle_js() -> None:
    html = (HERE / "static" / "index.html").read_text(encoding="utf-8")
    start = html.index("const THEME_KEY")
    end = html.index("function flashCopied")
    script = html[start:end] + r"""
const store = {};
const localStorage = {
  getItem(k) { return Object.prototype.hasOwnProperty.call(store, k) ? store[k] : null; },
  setItem(k, v) { store[k] = String(v); },
};
const attrs = {};
const document = {
  documentElement: {
    style: {},
    setAttribute(k, v) { attrs[k] = String(v); },
    getAttribute(k) { return Object.prototype.hasOwnProperty.call(attrs, k) ? attrs[k] : null; },
  },
  getElementById() { return null; },
};
function matchMedia() { return { matches: false }; }
applyTheme("dark");
if (attrs["data-theme"] !== "dark") throw new Error("dark attr " + attrs["data-theme"]);
if (attrs["data-palette"] !== "night") throw new Error("default dark palette " + attrs["data-palette"]);
if (store[THEME_KEY] !== "dark") throw new Error("persist dark");
if (store[PALETTE_KEY] !== "night") throw new Error("persist palette");
if (document.documentElement.style.colorScheme !== "dark") throw new Error("scheme dark");
if (currentTheme() !== "dark") throw new Error("current dark");
applyTheme("light");
if (attrs["data-theme"] !== "light") throw new Error("light attr");
if (attrs["data-palette"] !== "day") throw new Error("default light palette " + attrs["data-palette"]);
if (store[THEME_KEY] !== "light") throw new Error("persist light");
if (themeFromStorage() !== "light") throw new Error("read stored");
applyTheme("nope");
if (attrs["data-theme"] !== "light") throw new Error("invalid falls back");
applyTheme("dark", "ember");
if (attrs["data-theme"] !== "dark" || attrs["data-palette"] !== "ember") throw new Error("ember");
if (store[PALETTE_MODE_KEY.dark] !== "ember") throw new Error("remember dark palette");
applyTheme("light", "paper");
if (attrs["data-theme"] !== "light" || attrs["data-palette"] !== "paper") throw new Error("paper");
applyTheme("dark");
if (attrs["data-palette"] !== "ember") throw new Error("restore last dark palette " + attrs["data-palette"]);
applyTheme("light", "bogus");
if (attrs["data-palette"] !== "paper") throw new Error("invalid palette keeps last light " + attrs["data-palette"]);
if (!validPalette("light", "ice") || validPalette("light", "ember")) throw new Error("validPalette");
if (themeLabel("dark", "moss") !== "Moss") throw new Error("label");
if (THEMES.light.length !== 4 || THEMES.dark.length !== 4) throw new Error("theme counts");
console.log("ok");
"""
    proc = subprocess.run(["node", "-e", script], capture_output=True, text=True, check=False)
    if proc.returncode != 0:
        raise AssertionError(proc.stderr or proc.stdout)


def test_complete_index_keeps_selection_js() -> None:
    html = (HERE / "static" / "index.html").read_text(encoding="utf-8")
    start = html.index("function completeIndexForItems")
    end = html.index("function readIdentBack")
    script = html[start:end] + r"""
const items = [{insert: "cam"}, {insert: "xfer"}, {insert: "loan"}];
if (completeIndexForItems(items, null) !== 0) throw new Error("empty prev");
if (completeIndexForItems(items, {insert: "xfer"}) !== 1) throw new Error("keep xfer");
if (completeIndexForItems(items, {insert: "gone"}) !== 0) throw new Error("missing");
if (completeIndexForItems([], {insert: "cam"}) !== 0) throw new Error("empty list");
console.log("ok");
"""
    proc = subprocess.run(["node", "-e", script], capture_output=True, text=True, check=False)
    if proc.returncode != 0:
        raise AssertionError(proc.stderr or proc.stdout)


def main() -> int:
    tests = [
        test_group_candidates_collapses_columns_per_table,
        test_select_columns_for_probe_drops_blobs_keeps_ids,
        test_build_probe_sql_has_no_star,
        test_pooler_mode_and_cache_invalidate,
        test_connect_postgres_session_listener_does_not_deadlock,
        test_validate_readonly_select_accepts_select_and_with,
        test_validate_readonly_select_rejects_writes_and_stacks,
        test_lint_readonly_select_reports_errors_and_warnings,
        test_select_console_statement,
        test_build_crud_templates_quotes_and_verbs,
        test_detect_single_table,
        test_bind_query_catalog_strips_cluster_database,
        test_find_carbn_loan_ids_key_column_skips_lookup,
        test_run_search_fans_out_when_master_mapping_misses,
        test_mapping_lookup_databases_honors_selected_filters,
        test_fetch_loan_folder_mapping_row_skips_qa_when_dev_selected,
        test_get_loan_http_uses_comma_separated_selected_databases,
        test_extract_linked_ids_skips_noisy_reference_columns,
        test_recent_queries_roundtrip,
        test_console_draft_roundtrip,
        test_load_env_files_reads_app_dir_when_cwd_elsewhere,
        test_standalone_app_dir_and_serve_entrypoint,
        test_build_status_chrome_when_display_available,
        test_desktop_opens_browser_url,
        test_desktop_safe_main_writes_startup_log,
        test_ensure_stdio_and_windowed_uvicorn,
        test_zip_share_skips_live_env,
        test_desktop_main_starts_server_and_opens_browser,
        test_health_and_meta_without_database,
        test_local_credentials_persist_and_http,
        test_generic_delete_restore_integration,
        test_resolve_row_key,
        test_generic_create_update_restore_integration,
        test_mysql_engine_quote_and_search_blocked,
        test_delete_generic_row_refuses_blank_key,
        test_overall_history_merges_sources,
        test_require_typed_confirmation_and_snapshot,
        test_column_sort_cycle_js,
        test_demo_sort_rows_are_unsorted,
        test_sql_column_complete_js,
        test_select_console_statement_js,
        test_result_table_has_no_key_dropdown,
        test_parse_typed_value_and_key_guess_js,
        test_structured_pop_body_js,
        test_grid_template_sql_js,
        test_detect_single_table_js,
        test_console_zoom_js,
        test_copy_tick_js,
        test_theme_toggle_js,
        test_complete_index_keeps_selection_js,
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
