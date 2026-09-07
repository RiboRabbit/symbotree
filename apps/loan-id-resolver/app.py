#!/usr/bin/env python3
"""FastAPI UI for loan_id_resolver.py.

Streamlit reran the whole script on every click (O(widgets) Python per
interaction). This process serves JSON + a static SPA: click-to-paint is
DOM work; the only server round-trip is a real search/edit/query.

Run
---
    pip install -e .
    loan-id-resolver-serve    # .env is optional; enter creds in the UI

Or from this directory:

    python app.py
"""

from __future__ import annotations

import json
import os
from pathlib import Path
from typing import Any, Dict, List, Optional

from fastapi import FastAPI, HTTPException, Query
from fastapi.middleware.gzip import GZipMiddleware
from fastapi.responses import FileResponse
from fastapi.staticfiles import StaticFiles
from pydantic import BaseModel, Field

from loan_id_resolver import (
    MASTER_DB,
    MASTER_KEY_COLUMN,
    MASTER_NON_EDITABLE_COLUMNS,
    resource_dir,
    add_edit_history_entry,
    add_generic_edit_history_entry,
    add_recent_query,
    build_overall_history,
    CREATE_CONFIRM_PHRASE,
    DELETE_CONFIRM_PHRASE,
    RESTORE_CONFIRM_PHRASE,
    build_crud_templates,
    connect,
    db_engine,
    listed_databases,
    DBConfig,
    detect_single_table,
    list_table_columns,
    discover_master_table_columns,
    fetch_loan_folder_mapping_row,
    get_edit_history_for_loan,
    get_generic_edit_history,
    get_generic_edit_history_for_table,
    resolve_row_key,
    list_schemas,
    list_tables,
    list_columns,
    load_recent_queries,
    load_console_draft,
    save_console_draft,
    apply_local_credentials,
    clear_local_credentials,
    credentials_status,
    load_shared_credentials,
    reload_shared_credentials,
    save_local_credentials,
    remove_edit_history_entry,
    remove_generic_edit_history_entry,
    remove_recent_query,
    delete_generic_row,
    insert_generic_row,
    lint_readonly_select,
    require_typed_confirmation,
    snapshot_row_diffs,
    run_custom_query,
    bind_query_catalog,
    run_search,
    save_recent_queries,
    update_generic_row,
    update_loan_folder_mapping_row,
    validate_readonly_select,
)

HERE = Path(__file__).resolve().parent


def static_dir() -> Path:
    """UI files from the PyInstaller bundle, the `static` package, then disk."""
    bundled = resource_dir() / "static"
    if (bundled / "index.html").is_file():
        return bundled
    try:
        import static as static_pkg

        packaged = Path(static_pkg.__file__).resolve().parent
        if (packaged / "index.html").is_file():
            return packaged
    except ImportError:
        pass
    candidates = (HERE / "static", Path.cwd() / "static")
    for candidate in candidates:
        if (candidate / "index.html").is_file():
            return candidate
    return HERE / "static"


STATIC = static_dir()

app = FastAPI(title="Loan ID Resolver", version="2.0.0")
app.add_middleware(GZipMiddleware, minimum_size=800)


def serve() -> None:
    """Console entry: `loan-id-resolver-serve` or `python app.py`."""
    import uvicorn

    host = os.environ.get("HOST", "127.0.0.1")
    port = int(os.environ.get("PORT", "8501"))
    uvicorn.run(app, host=host, port=port)


def _creds() -> Dict[str, Any]:
    try:
        return load_shared_credentials()
    except EnvironmentError as exc:
        raise HTTPException(status_code=503, detail=str(exc)) from exc


class SearchRequest(BaseModel):
    value: str
    field_name: Optional[str] = None
    databases: List[str] = Field(default_factory=lambda: [MASTER_DB])
    max_hops: int = 2
    search_mode: str = "static"


class LoanUpdateRequest(BaseModel):
    changes: Dict[str, Any]
    database: Optional[str] = None


class QueryRequest(BaseModel):
    database: str
    sql: str
    row_limit: int = 200


class LintRequest(BaseModel):
    sql: str = ""


class RecentQueryRequest(BaseModel):
    database: str
    sql: str


class ConsoleDraftRequest(BaseModel):
    sql: str = ""
    database: str = ""
    row_limit: int = 200


class CredentialsRequest(BaseModel):
    host: str
    port: int = 5432
    user: str
    password: str = ""
    connect_timeout: int = 5
    engine: str = "postgres"


class GenericUpdateRequest(BaseModel):
    database: str
    schema_name: str = Field(alias="schema")
    table: str
    key_column: str
    key_value: str
    changes: Dict[str, Any]
    diffs: Optional[Dict[str, Dict[str, Any]]] = None

    model_config = {"populate_by_name": True}


class GenericRestoreRequest(BaseModel):
    database: str
    schema_name: str = Field(alias="schema")
    table: str
    key_column: str
    key_value: str
    entry_id: str
    confirm_phrase: str = ""
    confirm_key: str = ""

    model_config = {"populate_by_name": True}


class GenericDeleteRequest(BaseModel):
    database: str
    schema_name: str = Field(alias="schema")
    table: str
    key_column: str
    key_value: str
    confirm_phrase: str = ""
    confirm_key: str = ""
    row: Dict[str, Any] = Field(default_factory=dict)

    model_config = {"populate_by_name": True}


class GenericInsertRequest(BaseModel):
    database: str
    schema_name: str = Field(alias="schema")
    table: str
    confirm_phrase: str = ""
    confirm_table: str = ""
    key_column: str = ""
    values: Dict[str, Any] = Field(default_factory=dict)

    model_config = {"populate_by_name": True}


@app.get("/api/health")
def health() -> Dict[str, Any]:
    return credentials_status()


@app.get("/api/credentials")
def get_credentials() -> Dict[str, Any]:
    return credentials_status()


@app.post("/api/credentials")
def put_credentials(req: CredentialsRequest) -> Dict[str, Any]:
    host = (req.host or "").strip()
    user = (req.user or "").strip()
    password = req.password or ""
    if not host or not user:
        raise HTTPException(status_code=400, detail="Host and user are required.")
    if req.port < 1 or req.port > 65535:
        raise HTTPException(status_code=400, detail="Port must be between 1 and 65535.")
    engine = (req.engine or "postgres").strip().lower()
    if engine in {"mysql", "mariadb"}:
        engine = "mysql"
    elif engine in {"postgres", "postgresql", "pg"}:
        engine = "postgres"
    else:
        raise HTTPException(status_code=400, detail="Engine must be postgres or mysql.")
    values = {
        "PGHOST": host,
        "PGPORT": str(req.port),
        "PGUSER": user,
        "PGCONNECT_TIMEOUT": str(req.connect_timeout or 5),
        "DB_ENGINE": engine,
    }
    if password:
        values["PGPASSWORD"] = password
    try:
        save_local_credentials(values)
        apply_local_credentials(override=True)
        load_shared_credentials()
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    except EnvironmentError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    return credentials_status()


@app.delete("/api/credentials")
def delete_credentials() -> Dict[str, Any]:
    clear_local_credentials()
    reload_shared_credentials()
    return credentials_status()


@app.get("/api/meta")
def meta() -> Dict[str, Any]:
    return {
        "databases": listed_databases(),
        "engine": db_engine(),
        "master_db": MASTER_DB,
        "master_key_column": MASTER_KEY_COLUMN,
        "non_editable": sorted(MASTER_NON_EDITABLE_COLUMNS),
    }


@app.get("/api/master-columns")
def master_columns() -> Dict[str, Any]:
    cols = discover_master_table_columns(_creds())
    return {"columns": [c["name"] for c in cols], "detail": cols}


@app.post("/api/search")
def search(req: SearchRequest) -> Dict[str, Any]:
    value = req.value.strip()
    if not value:
        raise HTTPException(status_code=400, detail="Enter a value to search for.")
    if db_engine() == "mysql":
        raise HTTPException(
            status_code=400,
            detail="Loan search uses Postgres cam.loan_folder_mapping. Use Custom query for MySQL.",
        )
    if not req.databases:
        raise HTTPException(status_code=400, detail="Select at least one database.")
    if req.search_mode not in ("auto", "static", "dynamic"):
        raise HTTPException(status_code=400, detail="search_mode must be auto, static, or dynamic.")
    hops = max(0, min(int(req.max_hops), 3))
    field = req.field_name.strip() if req.field_name else None
    try:
        return run_search(
            _creds(),
            value,
            field_name=field,
            databases=req.databases,
            max_hops=hops,
            search_mode=req.search_mode,
        )
    except HTTPException:
        raise
    except Exception as exc:
        raise HTTPException(status_code=500, detail=f"Search failed: {exc}") from exc


def _split_db_names(*groups: Any) -> List[str]:
    """Accept comma-separated `databases=carbn_dev,carbn_qa` or repeated params."""
    names: List[str] = []
    for group in groups:
        if not group:
            continue
        if isinstance(group, str):
            parts = group.replace(";", ",").split(",")
        else:
            parts = []
            for item in group:
                parts.extend(str(item).replace(";", ",").split(","))
        for part in parts:
            name = part.strip()
            if name and name not in names:
                names.append(name)
    return names


@app.get("/api/loan/{loan_id}")
def get_loan(
    loan_id: str,
    db: str = Query(""),
    databases: str = Query(""),
) -> Dict[str, Any]:
    fallback = _split_db_names(databases)
    row = fetch_loan_folder_mapping_row(
        _creds(),
        loan_id,
        db_name=db.strip() or None,
        fallback_dbs=fallback,
    )
    if row is None:
        raise HTTPException(status_code=404, detail="No loan_folder_mapping row found.")
    used = row.pop("_database", db.strip() or (fallback[0] if fallback else MASTER_DB))
    return {"row": row, "database": used}


def _loan_diffs(row: Dict[str, Any], changes: Dict[str, Any]) -> Dict[str, Dict[str, Any]]:
    diffs: Dict[str, Dict[str, Any]] = {}
    for key, new_val in changes.items():
        if key in MASTER_NON_EDITABLE_COLUMNS:
            continue
        old_val = row.get(key)
        old_s = "" if old_val is None else (old_val if isinstance(old_val, str) else json.dumps(old_val, default=str))
        if isinstance(new_val, (dict, list)):
            new_s = json.dumps(new_val, default=str)
        else:
            new_s = "" if new_val is None else str(new_val)
        if str(old_s) != new_s:
            diffs[key] = {"old": old_s, "new": new_s}
    return diffs


@app.put("/api/loan/{loan_id}")
def put_loan(loan_id: str, req: LoanUpdateRequest) -> Dict[str, Any]:
    target_db = (req.database or "").strip() or None
    row = fetch_loan_folder_mapping_row(_creds(), loan_id, db_name=target_db)
    if row is None:
        raise HTTPException(status_code=404, detail="No loan_folder_mapping row found.")
    diffs = _loan_diffs(row, req.changes)
    if not diffs:
        return {"updated": 0, "diffs": {}}
    changes_to_write = {k: d["new"] for k, d in diffs.items()}
    used_db = row.pop("_database", target_db)
    try:
        n = update_loan_folder_mapping_row(_creds(), loan_id, changes_to_write, db_name=used_db)
        add_edit_history_entry(loan_id, diffs, action="edit")
    except HTTPException:
        raise
    except Exception as exc:
        raise HTTPException(status_code=500, detail=f"Save failed: {exc}") from exc
    return {"updated": n, "diffs": diffs}


@app.get("/api/loan/{loan_id}/history")
def loan_history(loan_id: str) -> Dict[str, Any]:
    return {"entries": get_edit_history_for_loan(loan_id)}


@app.post("/api/loan/{loan_id}/history/{entry_id}/restore")
def restore_loan(loan_id: str, entry_id: str) -> Dict[str, Any]:
    entries = get_edit_history_for_loan(loan_id)
    entry = next((e for e in entries if e.get("id") == entry_id), None)
    if entry is None:
        raise HTTPException(status_code=404, detail="History entry not found.")
    restore_changes = {fname: d["old"] for fname, d in entry["changes"].items()}
    restore_diffs = {
        fname: {"old": d["new"], "new": d["old"]}
        for fname, d in entry["changes"].items()
    }
    try:
        n = update_loan_folder_mapping_row(_creds(), loan_id, restore_changes)
        add_edit_history_entry(loan_id, restore_diffs, action="restore")
    except HTTPException:
        raise
    except Exception as exc:
        raise HTTPException(status_code=500, detail=f"Restore failed: {exc}") from exc
    return {"updated": n, "diffs": restore_diffs}


@app.delete("/api/loan/{loan_id}/history/{entry_id}")
def delete_loan_history(loan_id: str, entry_id: str) -> Dict[str, Any]:
    remove_edit_history_entry(entry_id)
    return {"ok": True, "entries": get_edit_history_for_loan(loan_id)}


@app.get("/api/schemas")
def schemas(db: str = Query(..., min_length=1)) -> Dict[str, Any]:
    try:
        return {"schemas": list_schemas(_creds(), db)}
    except HTTPException:
        raise
    except Exception as exc:
        raise HTTPException(status_code=500, detail=f"Could not list schemas: {exc}") from exc


@app.get("/api/tables")
def tables(db: str = Query(..., min_length=1), schema: str = Query(..., min_length=1)) -> Dict[str, Any]:
    try:
        return {"tables": list_tables(_creds(), db, schema)}
    except HTTPException:
        raise
    except Exception as exc:
        raise HTTPException(status_code=500, detail=f"Could not list tables: {exc}") from exc


@app.get("/api/columns")
def columns(
    db: str = Query(..., min_length=1),
    schema: str = Query(..., min_length=1),
    table: str = Query(..., min_length=1),
) -> Dict[str, Any]:
    try:
        return {"columns": list_columns(_creds(), db, schema, table)}
    except HTTPException:
        raise
    except Exception as exc:
        raise HTTPException(status_code=500, detail=f"Could not list columns: {exc}") from exc


@app.get("/api/query/templates")
def query_templates(
    schema: str = Query(..., min_length=1),
    table: str = Query(..., min_length=1),
    db: str = Query(""),
    extra: str = Query(""),
) -> Dict[str, Any]:
    cols: List[str] = []
    if db:
        try:
            creds = load_shared_credentials()
            cfg = DBConfig(dbname=db, **creds)
            with connect(cfg) as conn:
                cols = [c["name"] for c in list_table_columns(conn, db, schema, table)]
        except Exception:
            cols = []
    extras = [part for part in extra.split(",") if part.strip()]
    try:
        return build_crud_templates(schema, table, cols, extra_tables=extras)
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc


@app.post("/api/query")
def custom_query(req: QueryRequest) -> Dict[str, Any]:
    try:
        validate_readonly_select(req.sql)
        result = run_custom_query(_creds(), req.database, req.sql, row_limit=int(req.row_limit))
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=f"Query rejected: {exc}") from exc
    except HTTPException:
        raise
    except Exception as exc:
        raise HTTPException(status_code=500, detail=f"Query failed: {exc}") from exc
    used_db = result.get("database") or req.database
    add_recent_query(used_db, req.sql)
    _, exec_sql = bind_query_catalog(req.sql, req.database)
    table_info = detect_single_table(exec_sql)
    result["editable"] = bool(table_info)
    result["table"] = table_info
    result["database"] = used_db
    result["sql"] = req.sql
    return result


@app.post("/api/query/lint")
def lint_query(req: LintRequest) -> Dict[str, Any]:
    """Live lint for the query console. No database round-trip."""
    return lint_readonly_select(req.sql)


@app.get("/api/recents")
def recents() -> Dict[str, Any]:
    return {"queries": load_recent_queries()}


@app.post("/api/recents")
def save_recent(req: RecentQueryRequest) -> Dict[str, Any]:
    if not req.sql.strip():
        raise HTTPException(status_code=400, detail="Nothing to save — query is empty.")
    return {"queries": add_recent_query(req.database, req.sql)}


@app.delete("/api/recents")
def clear_recents() -> Dict[str, Any]:
    save_recent_queries([])
    return {"queries": []}


@app.delete("/api/recents/{query_id}")
def delete_recent(query_id: str) -> Dict[str, Any]:
    return {"queries": remove_recent_query(query_id)}


@app.get("/api/console-draft")
def get_console_draft() -> Dict[str, Any]:
    return {"draft": load_console_draft()}


@app.put("/api/console-draft")
def put_console_draft(req: ConsoleDraftRequest) -> Dict[str, Any]:
    return {"draft": save_console_draft(req.sql, req.database, req.row_limit)}


@app.put("/api/generic-row")
def put_generic_row(req: GenericUpdateRequest) -> Dict[str, Any]:
    try:
        n = update_generic_row(
            _creds(), req.database, req.schema_name, req.table,
            req.key_column, req.key_value, req.changes,
        )
        diffs = req.diffs or {k: {"old": None, "new": v} for k, v in req.changes.items()}
        add_generic_edit_history_entry(
            req.database, req.schema_name, req.table,
            req.key_column, req.key_value, diffs, action="edit",
        )
    except HTTPException:
        raise
    except Exception as exc:
        raise HTTPException(status_code=500, detail=f"Save failed: {exc}") from exc
    return {"updated": n}


@app.post("/api/generic-row/delete")
def delete_generic_row_endpoint(req: GenericDeleteRequest) -> Dict[str, Any]:
    try:
        require_typed_confirmation(
            req.confirm_phrase, DELETE_CONFIRM_PHRASE, req.confirm_key, req.key_value
        )
        if not req.row:
            raise ValueError("Delete requires the current row snapshot for history.")
        n = delete_generic_row(
            _creds(), req.database, req.schema_name, req.table,
            req.key_column, req.key_value,
        )
        diffs = snapshot_row_diffs(req.row)
        add_generic_edit_history_entry(
            req.database, req.schema_name, req.table,
            req.key_column, req.key_value, diffs, action="delete",
        )
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    except HTTPException:
        raise
    except Exception as exc:
        raise HTTPException(status_code=500, detail=f"Delete failed: {exc}") from exc
    return {"deleted": n}


@app.post("/api/generic-row/insert")
def insert_generic_row_endpoint(req: GenericInsertRequest) -> Dict[str, Any]:
    try:
        require_typed_confirmation(
            req.confirm_phrase, CREATE_CONFIRM_PHRASE, req.confirm_table, req.table
        )
        values = {k: v for k, v in req.values.items() if k}
        if not values:
            raise ValueError("Insert requires at least one column value.")
        n = insert_generic_row(_creds(), req.database, req.schema_name, req.table, values)
        diffs = {k: {"old": None, "new": v} for k, v in values.items()}
        key_col, key_val = resolve_row_key(values, req.key_column or None)
        add_generic_edit_history_entry(
            req.database, req.schema_name, req.table,
            key_col, key_val, diffs, action="create",
        )
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    except HTTPException:
        raise
    except Exception as exc:
        raise HTTPException(status_code=500, detail=f"Insert failed: {exc}") from exc
    return {"inserted": n, "key_column": key_col, "key_value": str(key_val)}


@app.get("/api/overall-history")
def overall_history(
    kind: str = "",
    q: str = "",
    limit: int = 200,
) -> Dict[str, Any]:
    return build_overall_history(kind=kind, query=q, limit=limit)


@app.get("/api/generic-history")
def generic_history(
    db: str,
    schema: str,
    table: str,
    key_column: str = "",
    key_value: str = "",
) -> Dict[str, Any]:
    if key_column and key_value != "":
        entries = get_generic_edit_history(db, schema, table, key_column, key_value)
    else:
        entries = get_generic_edit_history_for_table(db, schema, table)
    return {"entries": entries}


@app.post("/api/generic-restore")
def generic_restore(req: GenericRestoreRequest) -> Dict[str, Any]:
    entries = get_generic_edit_history(
        req.database, req.schema_name, req.table, req.key_column, req.key_value
    )
    entry = next((e for e in entries if e.get("id") == req.entry_id), None)
    if entry is None:
        entry = next(
            (
                e
                for e in get_generic_edit_history_for_table(
                    req.database, req.schema_name, req.table
                )
                if e.get("id") == req.entry_id
            ),
            None,
        )
    if entry is None:
        raise HTTPException(status_code=404, detail="History entry not found.")
    key_col = str(entry.get("key_column") or req.key_column)
    key_val = str(entry.get("key_value") if entry.get("key_value") is not None else req.key_value)
    restore_changes = {fname: d["old"] for fname, d in (entry.get("changes") or {}).items()}
    restore_diffs = {
        fname: {"old": d.get("new"), "new": d.get("old")}
        for fname, d in (entry.get("changes") or {}).items()
    }
    try:
        action = entry.get("action")
        if action == "delete":
            require_typed_confirmation(
                req.confirm_phrase, RESTORE_CONFIRM_PHRASE, req.confirm_key, key_val
            )
            values = dict(restore_changes)
            values.setdefault(key_col, key_val)
            n = insert_generic_row(
                _creds(), req.database, req.schema_name, req.table, values,
            )
        elif action == "create":
            require_typed_confirmation(
                req.confirm_phrase, RESTORE_CONFIRM_PHRASE, req.confirm_key, key_val
            )
            n = delete_generic_row(
                _creds(), req.database, req.schema_name, req.table, key_col, key_val,
            )
        else:
            n = update_generic_row(
                _creds(), req.database, req.schema_name, req.table,
                key_col, key_val, restore_changes,
            )
        add_generic_edit_history_entry(
            req.database, req.schema_name, req.table,
            key_col, key_val, restore_diffs, action="restore",
        )
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    except HTTPException:
        raise
    except Exception as exc:
        raise HTTPException(status_code=500, detail=f"Restore failed: {exc}") from exc
    return {"updated": n, "action": entry.get("action"), "key_column": key_col, "key_value": key_val}


@app.delete("/api/generic-history/{entry_id}")
def delete_generic_history(entry_id: str) -> Dict[str, Any]:
    remove_generic_edit_history_entry(entry_id)
    return {"ok": True}


@app.get("/")
def index() -> FileResponse:
    return FileResponse(STATIC / "index.html")


if STATIC.is_dir():
    app.mount("/static", StaticFiles(directory=STATIC), name="static")


if __name__ == "__main__":
    from desktop import main as desktop_main

    raise SystemExit(desktop_main())
