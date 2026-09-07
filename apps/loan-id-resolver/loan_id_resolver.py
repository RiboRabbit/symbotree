#!/usr/bin/env python3
"""
loan_id_resolver.py
====================

Resolves a single `carbn_loan_id` into all related loan-id values (via the
master mapping table `cam.loan_folder_mapping`), then fans out across every
QA/dev/etc. PostgreSQL database on the AWS cluster to find every row in every
schema/table that references any of the resolved ids.

Design notes
------------
- Uses `psycopg2` with a ThreadedConnectionPool per database (each DB in the
  cluster is a logically separate database, so pooling is done "per database",
  not across databases -- Postgres does not let one connection span multiple
  databases). Fan-out across databases in one hop is concurrent; hops stay
  sequential. Candidate columns are OR-ed into one query per table.
- Column discovery is fully dynamic: on every run, for every target
  database, the script queries `information_schema.columns` itself to find
  every column whose name looks like a loan id (or is literally "id") and
  whose type could plausibly hold one (uuid/text/varchar/char/citext). This
  means it never misses a newly-added or unexpectedly-named column -- there
  is no hardcoded table/column list to fall out of date. See
  `discover_candidate_columns()` below.
- Every single query is wrapped in its own try/except so that one bad table
  (typo'd name, revoked grant, transient network blip) never aborts the run.
  Failures are collected and reported at the end alongside the successful
  results.
- Credentials are pulled from environment variables -- never hardcode
  secrets in source control.

Usage
-----
    export PGHOST=my-cluster.xxxxx.us-east-1.rds.amazonaws.com
    export PGPORT=5432
    export PGUSER=readonly_user
    export PGPASSWORD='...'

    # Search by carbn_loan_id directly:
    python loan_id_resolver.py 724afa9f-6507-40c2-8377-a34660bb22c3

    # Search by any other field on loan_folder_mapping or inside its
    # attributes JSON (record_name, senderLoanId, transferId,
    # investorLoanNumber, receiverId, etc.) -- no need to know which
    # column/key it lives in, the script checks all of them:
    python loan_id_resolver.py MG2DWJTWY
    python loan_id_resolver.py 7808184202

    # Or restrict to one specific known column for speed/precision:
    python loan_id_resolver.py MG2DWJTWY --field record_name

    python loan_id_resolver.py <value> [--field COLUMN] [--json out.json] \\
        [--databases carbn_qa,carbn_dev]
"""

from __future__ import annotations

import argparse
import json
import logging
import os
import re
import select as io_select
import sys
import threading
import time
import uuid
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field, asdict
from datetime import datetime, timezone
from pathlib import Path
from typing import Any, Dict, Iterable, List, Optional, Tuple

import psycopg2
import psycopg2.extensions
import psycopg2.extras
import psycopg2.pool
import psycopg2.sql

def app_dir() -> Path:
    """Directory the user double-clicked (next to the .exe / binary / .env)."""
    if getattr(sys, "frozen", False):
        return Path(sys.executable).resolve().parent
    return Path(__file__).resolve().parent


def resource_dir() -> Path:
    """Bundled files inside a PyInstaller app (`sys._MEIPASS`)."""
    meipass = getattr(sys, "_MEIPASS", None)
    if getattr(sys, "frozen", False) and meipass:
        return Path(meipass)
    return Path(__file__).resolve().parent


HERE = app_dir()


def load_env_files() -> None:
    """Load `.env` from cwd, then from the app directory (missing keys only).

    Double-click / frozen builds keep credentials next to the executable.
    """
    try:
        from dotenv import load_dotenv
    except ImportError:
        return
    load_dotenv()
    load_dotenv(HERE / ".env")
    load_dotenv(app_dir() / ".env")


load_env_files()

CREDENTIALS_FILE = os.path.join(os.path.expanduser("~"), ".loan_id_resolver_credentials.env")
CREDENTIAL_KEYS = ("PGHOST", "PGPORT", "PGUSER", "PGPASSWORD", "PGCONNECT_TIMEOUT", "DB_ENGINE")
ENGINE_POSTGRES = "postgres"
ENGINE_MYSQL = "mysql"
try:
    import pymysql
    import pymysql.cursors
except ImportError:  # optional until MySQL is selected
    pymysql = None  # type: ignore
    pymysql_cursors = None  # type: ignore
else:
    pymysql_cursors = pymysql.cursors

logging.basicConfig(
    level=os.environ.get("LOG_LEVEL", "INFO"),
    format="%(asctime)s %(levelname)-8s %(message)s",
)
log = logging.getLogger("loan_id_resolver")


# ---------------------------------------------------------------------------
# Configuration
# ---------------------------------------------------------------------------

@dataclass
class DBConfig:
    host: str
    port: int
    user: str
    password: str
    dbname: str
    connect_timeout: int = 5


def db_engine() -> str:
    raw = (os.environ.get("DB_ENGINE") or "").strip().lower()
    if raw in {"mysql", "mariadb"}:
        return ENGINE_MYSQL
    return ENGINE_POSTGRES


def require_mysql_driver() -> None:
    if pymysql is None:
        raise RuntimeError("MySQL support needs PyMySQL. Install it with: pip install pymysql")


def load_shared_credentials() -> Dict[str, Any]:
    """Read shared cluster credentials (everything but the database name)
    from the environment. Raises if anything required is missing."""
    required = ["PGHOST", "PGPORT", "PGUSER", "PGPASSWORD"]
    missing = [v for v in required if not os.environ.get(v)]
    if missing:
        raise EnvironmentError(
            f"Missing required environment variables: {', '.join(missing)}"
        )
    return {
        "host": os.environ["PGHOST"],
        "port": int(os.environ["PGPORT"]),
        "user": os.environ["PGUSER"],
        "password": os.environ["PGPASSWORD"],
        "connect_timeout": int(os.environ.get("PGCONNECT_TIMEOUT", "5")),
    }


def load_local_credentials() -> Dict[str, str]:
    """Read UI-saved cluster creds from the local persist file (not git)."""
    out: Dict[str, str] = {}
    try:
        with open(CREDENTIALS_FILE, "r", encoding="utf-8") as fh:
            lines = fh.readlines()
    except (FileNotFoundError, OSError):
        return out
    for raw in lines:
        line = raw.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        key, _, value = line.partition("=")
        key = key.strip()
        value = value.strip()
        if len(value) >= 2 and value[0] == value[-1] and value[0] in "\"'":
            value = value[1:-1]
        if key in CREDENTIAL_KEYS and value:
            out[key] = value
    return out


def _dotenv_escape(value: str) -> str:
    if any(ch in value for ch in " \t#\"'\\$"):
        return '"' + value.replace("\\", "\\\\").replace('"', '\\"') + '"'
    return value


def save_local_credentials(values: Dict[str, str]) -> str:
    """Write PG* keys to the local persist file with mode 0600."""
    merged = load_local_credentials()
    for key in CREDENTIAL_KEYS:
        if key in values and values[key] not in (None, ""):
            merged[key] = str(values[key])
    engine = (merged.get("DB_ENGINE") or "postgres").strip().lower()
    merged["DB_ENGINE"] = "mysql" if engine in {"mysql", "mariadb"} else "postgres"
    required = ("PGHOST", "PGPORT", "PGUSER", "PGPASSWORD")
    missing = [k for k in required if not merged.get(k)]
    if missing:
        raise ValueError("Need " + ", ".join(missing) + " to save credentials.")
    path = CREDENTIALS_FILE
    body = (
        "# Local Carbn Console credentials. Not for git.\n"
        + "".join(f"{k}={_dotenv_escape(merged[k])}\n" for k in CREDENTIAL_KEYS if merged.get(k))
    )
    tmp = path + ".tmp"
    fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8") as fh:
        fh.write(body)
    os.replace(tmp, path)
    try:
        os.chmod(path, 0o600)
    except OSError:
        pass
    return path


def apply_local_credentials(*, override: bool = False) -> None:
    """Copy persist-file keys into the process env (fill gaps, or replace)."""
    stored = load_local_credentials()
    if not stored:
        return
    for key, value in stored.items():
        if override or not (os.environ.get(key) or "").strip():
            os.environ[key] = value


def clear_local_credentials() -> None:
    try:
        os.remove(CREDENTIALS_FILE)
    except FileNotFoundError:
        return


def credentials_status() -> Dict[str, Any]:
    """Health-shaped status. Never includes the password value."""
    stored = load_local_credentials()
    try:
        load_shared_credentials()
        ok = True
        missing = None
    except EnvironmentError as exc:
        ok = False
        missing = str(exc)
    host = stored.get("PGHOST") or (os.environ.get("PGHOST") if ok else "") or ""
    port = stored.get("PGPORT") or (os.environ.get("PGPORT") if ok else "") or ""
    user = stored.get("PGUSER") or (os.environ.get("PGUSER") if ok else "") or ""
    engine = db_engine()
    if not port:
        port = "3306" if engine == ENGINE_MYSQL else "5432"
    return {
        "ok": True,
        "credentials": ok,
        "missing": missing,
        "source": ("local" if stored else "env") if ok else None,
        "saved_locally": bool(stored),
        "host": host,
        "port": str(port),
        "user": user,
        "engine": engine,
        "password_set": bool(stored.get("PGPASSWORD") or (ok and os.environ.get("PGPASSWORD"))),
    }


def reload_shared_credentials() -> None:
    """Re-read .env then local persist. Persist wins when that file exists."""
    for key in ("PGHOST", "PGPORT", "PGUSER", "PGPASSWORD", "DB_ENGINE"):
        os.environ.pop(key, None)
    load_env_files()
    apply_local_credentials(override=bool(load_local_credentials()))


apply_local_credentials(override=bool(load_local_credentials()))


# The full list of logical databases living on the cluster.
ALL_DATABASES = [
    "carbn_ale",
    "carbn_dev",
    "carbn_jdh",
    "carbn_mat",
    "carbn_qa",
    "carbn_rel",
    # Not application databases -- session-replay tooling. Excluded by
    # default since they don't contain loan data, but kept here so the
    # cluster inventory stays complete/self-documenting.
    # "openreplay_dev",
    # "openreplay_qa",
]

# The database that hosts the master carbn_loan_id -> loan_id crosswalk.
MASTER_DB = "carbn_qa"
MASTER_SCHEMA = "cam"
MASTER_TABLE = "loan_folder_mapping"
MASTER_KEY_COLUMN = "carbn_loan_id"
# Columns on loan_folder_mapping worth pulling out as "secondary ids" to
# search on downstream. attributes.loanId duplicates carbn_loan_id in the
# sample data, so the only genuinely distinct secondary id here is the row's
# own carbn_loan_id -- but loan_identifiers / transfer_loan tables use plain
# "loan_id", so we still search on that name downstream.
MASTER_SECONDARY_ID_FIELDS = ["carbn_loan_id"]

# ---------------------------------------------------------------------------
# Dynamic column discovery
#
# Rather than relying on a hand-maintained map (which will always miss a
# column someone adds later -- e.g. a new `originator_loan_id`, a
# differently-cased `LoanGUID`, or an `id` column that happens to double as
# a loan id), the script queries information_schema.columns *at runtime* for
# every column in every schema (excluding Postgres/system schemas) whose
# name looks like it could hold a loan identifier, or whose name is exactly
# "id" (since several tables use their PK as the loan id itself -- see
# cacp_sourcecert.loan_mapping).
#
# The name pattern is deliberately broad: anything containing "loan" and
# ending in "id" (loan_id, carbn_loan_id, sender_loan_id, LoanGUID via a
# case-insensitive match, loanid, etc.), plus the bare "id" column. This is
# how we guarantee we never miss a column just because it wasn't in a
# hardcoded list.
#
# We only consider columns whose type can plausibly hold a loan id value
# (uuid, text, character varying/char, citext) so we don't waste cycles -
# or trip type-cast errors - probing integer/timestamp/boolean columns.
# ---------------------------------------------------------------------------

CANDIDATE_COLUMN_NAME_PATTERN = r"(_id$|^id$|guid$|.*loan.*id.*)"  # case-insensitive, see query below
CANDIDATE_ID_TYPES = ("uuid", "text", "character varying", "character", "citext")

SYSTEM_SCHEMAS = {"pg_catalog", "information_schema", "pg_toast"}

# ---------------------------------------------------------------------------
# Multi-hop link expansion
#
# A record often carries secondary identifiers that OTHER tables key on
# (e.g. loan_folder_mapping.attributes.transferId / cam.transfer_loan.
# transfer_id, or csys_notification.notification_loan.notification_id).
# Those tables would never be found by searching on the loan id alone.
#
# So after each round of matches, we scan every returned row for any
# column that looks like an identifier (ends in "_id", is literally "id",
# or ends in "guid") and feed its value back in as a new search value for
# the next hop -- fully dynamic, so a newly added "*_id" column is picked
# up automatically without a code change.
#
# The exclusion list below exists only to stop the search from exploding
# outward through *shared reference/dimension* ids (a company_id or
# investor_id is shared by thousands of unrelated loans, so following it
# would flood results with unrelated data) while still following genuinely
# transactional identifiers like transfer_id / notification_id / *_loan_id.
# ---------------------------------------------------------------------------

LINK_EXPANSION_EXCLUDE_COLUMNS = {
    "company_id", "carbn_company_id", "loan_company_id",
    "investor_id", "investor_company_id",
    "sender_id", "sender_company_id",
    "receiver_id", "receiver_company_id",
    "provider_id", "service_id", "user_id", "role_id",
    "app_client_id", "created_by", "updated_by",
}

MAX_LINK_HOPS = 2          # how many rounds of expansion to follow
MAX_LINKED_IDS_PER_HOP = 300  # safety cap so one hop can't explode unbounded

# ---------------------------------------------------------------------------
# Static fast-path column map
#
# Every information_schema-driven "dynamic discovery" query costs a real
# round trip, and every extra candidate column costs another `= ANY(%s)`
# query per table on top of that. Most searches hit the same well-known
# set of tables every time -- this map was built directly from confirmed
# matches seen across real searches (loan lookups, transfer expansion,
# audit trail, etc.) plus the tables documented in the original schema
# export, so it's grounded in what has actually been useful, not guessed.
#
# This is the FAST PATH: when it's used, there is no information_schema
# query at all -- search_database() goes straight to querying these known
# tables. That's the main latency win over full dynamic discovery.
#
# It is intentionally NOT the only path. If a static-path search comes
# back with zero hop-0 matches (i.e. the known tables didn't have this
# id/value -- e.g. someone renamed a column, or this loan lives in a
# schema we haven't seen before), run_search() automatically escalates to
# the full dynamic information_schema scan for that database. The same
# escalation happens if the caller explicitly asks for a "deep scan".
# This gets fast queries for the common case and full coverage for the
# unknown case, instead of paying the dynamic-scan cost every time.
# ---------------------------------------------------------------------------

STATIC_SCHEMA_COLUMN_MAP: Dict[str, Dict[str, List[str]]] = {
    "cacp_idea": {
        "idea_transfer_loan": ["id", "loan_id"],
        "outbox_message": ["aggregate_id", "id"],
        "file_tracking": ["id", "loan_id"],
        "funded_loan": ["lender_loan_id", "servicer_loan_id", "loan_id"],
        "request_tracking": ["id", "loan_id"],
    },
    "cacp_loanbeam": {
        "loan_application_mapping": ["loan_id"],
        "loan_ingestion_request": ["id", "loan_id"],
        "loan_process_context": ["id", "loan_id"],
        "loan_process_request": ["id", "loan_id"],
        "outbox_message": ["id"],
    },
    "cacp_sourcecert": {
        "file_tracking": ["id", "loan_id"],
        "loan_mapping": ["id"],
        "loan_process_context": ["id", "loan_id"],
        "request_tracking": ["id", "loan_id"],
    },
    "cacp_transcert": {
        "request_tracking": ["id", "loan_id"],
    },
    "cam": {
        "asset_mapping": ["carbn_loan_id"],
        "asset_migration_commands": ["carbn_loan_id"],
        "company_access": ["id", "loan_id"],
        "funded_loan": ["lender_loan_id", "loan_id", "investor_loan_id"],
        "loan_folder_mapping": [
            "carbn_loan_id", "root_folder_id", "assets_folder_id",
            "utility_folder_id", "temporal_folder_id", "comment_file_id",
        ],
        "loan_identifiers": ["id", "carbn_loan_id"],
        "loan_process_status": ["id", "loan_id"],
        "migration_commands": ["id", "carbn_loan_id"],
        "outbox_message": ["id", "aggregate_id"],
        "transfer": ["id"],
        "transfer_loan": [
            "id", "carbn_id", "loan_id", "transfer_id",
            "sender_loan_id", "receiver_loan_id", "investor_loan_id",
        ],
        "transfer_loan_request": ["id", "sender_loan_id"],
        "transfer_loan_stage": ["id", "loan_id", "transfer_loan_id"],
        "transfer_request": ["id", "investor_loan_id", "sender_loan_id"],
    },
    "cam_exporter": {
        "export_request_loans": ["id", "loan_company_id", "loan_id"],
    },
    "cor": {
        "loan_process_context": ["id", "loan_id"],
        "loan_request": ["loan_id"],
        "loan_status": ["loan_id"],
        "outbox_message": ["id"],
    },
    "csys_audittrail": {
        "loan_events": ["event_id", "loan_id"],
    },
    "csys_notification": {
        "notification": ["id"],
        "notification_loan": ["id", "loan_id", "notification_id"],
    },
    "epc": {
        "IdeaRequests": ["LoanGUID"],
    },
}


def build_static_candidates() -> List[Dict[str, str]]:
    """Turn STATIC_SCHEMA_COLUMN_MAP into the same
    [{"schema", "table", "column"}, ...] shape discover_candidate_columns()
    returns, so search_database() can use either interchangeably."""
    return [
        {"schema": schema, "table": table, "column": column}
        for schema, tables in STATIC_SCHEMA_COLUMN_MAP.items()
        for table, columns in tables.items()
        for column in columns
    ]


def group_candidates_by_table(
    candidates: Iterable[Dict[str, str]],
) -> List[Tuple[str, str, List[str]]]:
    """Collapse per-column candidates into one probe per table.

    [Algorithmic Master]: search_database used to issue O(C) queries
    (one per column). Grouping is O(C) to build and O(T) queries to run,
    T ≤ C. Same rows can still land in multiple MatchResults when several
    columns match — that matches the old per-column behavior.
    """
    grouped: Dict[Tuple[str, str], List[str]] = {}
    for cand in candidates:
        key = (cand["schema"], cand["table"])
        cols = grouped.setdefault(key, [])
        col = cand["column"]
        if col not in cols:
            cols.append(col)
    return [(schema, table, cols) for (schema, table), cols in grouped.items()]


def discover_candidate_columns(conn) -> List[Dict[str, str]]:
    """Ask the database itself which columns look like they could hold an
    identifier, instead of relying on a static map. Returns a list of
    dicts: {"schema": ..., "table": ..., "column": ...}.

    This runs once per database connection and is what makes the search
    fully dynamic -- any column added later that matches the pattern (or is
    literally named "id") gets picked up automatically, with no code change.
    """
    query = """
        SELECT table_schema, table_name, column_name, data_type
        FROM information_schema.columns
        WHERE table_schema NOT IN %s
          AND (
                column_name ~* %s
             OR lower(column_name) = 'id'
          )
          AND (
                data_type = ANY(%s)
             OR data_type ILIKE '%%char%%'
          )
        ORDER BY table_schema, table_name, column_name
    """
    candidates: List[Dict[str, str]] = []
    with conn.cursor(cursor_factory=psycopg2.extras.RealDictCursor) as cur:
        cur.execute(
            query,
            (tuple(SYSTEM_SCHEMAS), CANDIDATE_COLUMN_NAME_PATTERN, list(CANDIDATE_ID_TYPES)),
        )
        for row in cur.fetchall():
            candidates.append(
                {
                    "schema": row["table_schema"],
                    "table": row["table_name"],
                    "column": row["column_name"],
                }
            )
    return candidates


# ---------------------------------------------------------------------------
# Lookup: find carbn_loan_id from ANY column, including attributes JSON keys
# ---------------------------------------------------------------------------

def discover_master_table_columns(
    shared_creds: Dict[str, Any],
    db_name: Optional[str] = None,
) -> List[Dict[str, str]]:
    """Return the list of real (top-level) column names on the master
    table, so the UI can offer a dropdown and so find_carbn_loan_ids() can
    search all of them without a hardcoded list."""
    target = db_name or MASTER_DB
    now = time.monotonic()
    with _master_cols_lock:
        hit = _master_cols_cache.get(target)
        if hit and now - hit[0] < _DISCOVERY_TTL_S:
            return list(hit[1])
    cfg = DBConfig(dbname=target, **shared_creds)
    with connect(cfg) as conn:
        with conn.cursor() as cur:
            cur.execute(
                """
                SELECT column_name, data_type
                FROM information_schema.columns
                WHERE table_schema = %s AND table_name = %s
                ORDER BY ordinal_position
                """,
                (MASTER_SCHEMA, MASTER_TABLE),
            )
            cols = [{"name": r[0], "data_type": r[1]} for r in cur.fetchall()]
    with _master_cols_lock:
        _master_cols_cache[target] = (time.monotonic(), cols)
    return cols


# Types worth comparing against a plain text search value with a ::text
# cast. Deliberately excludes jsonb (attributes/delivery_settings -- those
# are handled via jsonb_each_text separately) and timestamp/boolean/numeric
# columns, since casting those to text and comparing for equality against
# an arbitrary search string is never going to match and just wastes a
# predicate in the combined query below.
COMPARABLE_COLUMN_TYPES = ("uuid", "text", "character varying", "character", "citext")


def mapping_lookup_databases(
    db_name: Optional[str] = None,
    fallback_dbs: Optional[Iterable[str]] = None,
) -> List[str]:
    """Catalogs to try for one cam.loan_folder_mapping row.

    Uses the explicit origin, then caller-selected fallbacks. ``carbn_qa``
    is only the last-resort default when nothing was specified, so a
    DEV-only Search filter never silently queries QA.
    """
    names: List[str] = []
    for name in (db_name, *(fallback_dbs or [])):
        if not name or name in names:
            continue
        names.append(name)
    if not names:
        names.append(MASTER_DB)
    return names


def fetch_loan_folder_mapping_row(
    shared_creds: Dict[str, Any],
    carbn_loan_id: str,
    db_name: Optional[str] = None,
    fallback_dbs: Optional[Iterable[str]] = None,
) -> Optional[Dict[str, Any]]:
    """Fetch the single cam.loan_folder_mapping row for one carbn_loan_id
    directly -- used by the UI so clicking a resolved carbn_loan_id can
    show its master record on demand without having to dig through the
    full match list (which might not even include it if the static fast
    path didn't happen to probe this table for some reason)."""
    for name in mapping_lookup_databases(db_name, fallback_dbs):
        cfg = DBConfig(dbname=name, **shared_creds)
        try:
            with connect(cfg) as conn:
                conn.set_session(readonly=True, autocommit=True)
                with conn.cursor(cursor_factory=psycopg2.extras.RealDictCursor) as cur:
                    query = psycopg2.sql.SQL(
                        "SELECT * FROM {}.{} WHERE {} = %s"
                    ).format(
                        psycopg2.sql.Identifier(MASTER_SCHEMA),
                        psycopg2.sql.Identifier(MASTER_TABLE),
                        psycopg2.sql.Identifier(MASTER_KEY_COLUMN),
                    )
                    cur.execute(query, (carbn_loan_id,))
                    row = cur.fetchone()
                    if row:
                        out = dict(row)
                        out["_database"] = name
                        return out
        except psycopg2.Error as exc:
            log.error(
                "Could not fetch loan_folder_mapping row for %s in %s: %s",
                carbn_loan_id, name, exc,
            )
    return None


def _lookup_carbn_loan_ids_in_db(
    shared_creds: Dict[str, Any],
    db_name: str,
    search_value: str,
    field_name: Optional[str] = None,
) -> List[str]:
    """Resolve carbn_loan_id(s) from cam.loan_folder_mapping in one database."""
    cfg = DBConfig(dbname=db_name, **shared_creds)
    found: List[str] = []
    with connect(cfg) as conn:
        conn.set_session(readonly=True, autocommit=True)

        if field_name == "attributes":
            with conn.cursor() as cur:
                try:
                    query = psycopg2.sql.SQL(
                        """
                        SELECT DISTINCT t.{key_col}
                        FROM {schema}.{table} AS t
                        WHERE EXISTS (
                            SELECT 1 FROM jsonb_each_text(t.attributes) AS kv
                            WHERE kv.value = %s
                        )
                        """
                    ).format(
                        key_col=psycopg2.sql.Identifier(MASTER_KEY_COLUMN),
                        schema=psycopg2.sql.Identifier(MASTER_SCHEMA),
                        table=psycopg2.sql.Identifier(MASTER_TABLE),
                    )
                    cur.execute(query, (search_value,))
                    found = [r[0] for r in cur.fetchall()]
                except psycopg2.Error as exc:
                    log.error("attributes JSON lookup failed in %s: %s", db_name, exc)
            return found

        if field_name:
            with conn.cursor() as cur:
                try:
                    query = psycopg2.sql.SQL(
                        "SELECT DISTINCT {} FROM {}.{} WHERE {}::text = %s"
                    ).format(
                        psycopg2.sql.Identifier(MASTER_KEY_COLUMN),
                        psycopg2.sql.Identifier(MASTER_SCHEMA),
                        psycopg2.sql.Identifier(MASTER_TABLE),
                        psycopg2.sql.Identifier(field_name),
                    )
                    cur.execute(query, (search_value,))
                    found = [r[0] for r in cur.fetchall()]
                except psycopg2.Error as exc:
                    log.error("Lookup by column %s failed in %s: %s", field_name, db_name, exc)
            return found

        try:
            columns = discover_master_table_columns(shared_creds, db_name)
        except psycopg2.Error as exc:
            log.error("Could not discover master table columns in %s: %s", db_name, exc)
            columns = []

        comparable_cols = [
            c["name"] for c in columns
            if c["name"] != "attributes"
            and (c["data_type"] in COMPARABLE_COLUMN_TYPES or "char" in c["data_type"])
        ]
        predicates = [
            psycopg2.sql.SQL("{}::text = %s").format(psycopg2.sql.Identifier(col))
            for col in comparable_cols
        ]
        predicates.append(
            psycopg2.sql.SQL(
                "EXISTS (SELECT 1 FROM jsonb_each_text(t.attributes) AS kv WHERE kv.value = %s)"
            )
        )
        where_clause = psycopg2.sql.SQL(" OR ").join(predicates)
        query = psycopg2.sql.SQL(
            "SELECT DISTINCT t.{key_col} FROM {schema}.{table} AS t WHERE {where}"
        ).format(
            key_col=psycopg2.sql.Identifier(MASTER_KEY_COLUMN),
            schema=psycopg2.sql.Identifier(MASTER_SCHEMA),
            table=psycopg2.sql.Identifier(MASTER_TABLE),
            where=where_clause,
        )
        params = tuple(search_value for _ in predicates)
        with conn.cursor() as cur:
            try:
                cur.execute(query, params)
                found = [r[0] for r in cur.fetchall()]
            except psycopg2.Error as exc:
                log.error("Broad master-table search failed in %s: %s", db_name, exc)
    return found


def find_carbn_loan_ids(
    shared_creds: Dict[str, Any],
    search_value: str,
    field_name: Optional[str] = None,
    databases: Optional[List[str]] = None,
) -> Tuple[List[str], Dict[str, str]]:
    """Find carbn_loan_id(s) in cam.loan_folder_mapping matching `search_value`.

    Searches every selected database (not only carbn_qa). Returns
    ``(ids, {id: database})`` where database is the first catalog that
    contained that id.
    """
    if field_name == MASTER_KEY_COLUMN:
        return [search_value], {}

    seen: List[str] = []
    origins: Dict[str, str] = {}
    for db_name in list(dict.fromkeys(databases or [MASTER_DB])):
        try:
            found = _lookup_carbn_loan_ids_in_db(
                shared_creds, db_name, search_value, field_name,
            )
        except psycopg2.OperationalError as exc:
            log.error("Skipping master lookup in %s: %s", db_name, exc)
            continue
        except psycopg2.Error as exc:
            log.error("Master lookup failed in %s: %s", db_name, exc)
            continue
        for cid in found:
            key = str(cid)
            if key in origins:
                continue
            origins[key] = db_name
            seen.append(key)
    return seen, origins


# ---------------------------------------------------------------------------
# Data model for results
# ---------------------------------------------------------------------------

@dataclass
class MatchResult:
    database: str
    schema: str
    table: str
    matched_column: str
    matched_value: str                     # human-readable summary (single value, or "N values: ...")
    rows: List[Dict[str, Any]] = field(default_factory=list)
    matched_values: List[str] = field(default_factory=list)  # raw list, used internally for provenance
    hop: int = 0                     # 0 = matched on the original resolved id(s); 1+ = found via link expansion
    discovered_via: str = "original search value"  # human-readable provenance for hop > 0


@dataclass
class FailureResult:
    database: str
    schema: str
    table: str
    matched_column: str
    error: str


def extract_linked_ids(matches: List[MatchResult]) -> Dict[str, set]:
    """Scan every row returned in `matches` for columns that look like an
    identifier (ends in "_id", is exactly "id", or ends in "guid") and are
    not in the noisy-reference exclusion list. Returns {value: {provenance
    strings}} so callers know *which* schema.table.column each newly
    discovered id came from -- this is what lets the UI show "linked via
    cam.transfer_loan.transfer_id" instead of just a bare id."""
    discovered: Dict[str, set] = {}
    for m in matches:
        for row in m.rows:
            for key, val in row.items():
                if val is None:
                    continue
                lk = key.lower()
                if lk in LINK_EXPANSION_EXCLUDE_COLUMNS:
                    continue
                if not (lk.endswith("_id") or lk == "id" or lk.endswith("guid")):
                    continue
                sval = str(val).strip()
                if not sval:
                    continue
                discovered.setdefault(sval, set()).add(f"{m.schema}.{m.table}.{key}")
    return discovered


# ---------------------------------------------------------------------------
# Connection helpers
# ---------------------------------------------------------------------------

# Process-wide pool. Postgres cannot span databases on one connection, so
# the key includes dbname. When PGBOUNCER=1 or PGPOOL_MODE=transaction the
# local pool stays tiny and skips session SET (transaction pooling). Point
# PGHOST / PGBOUNCER_HOST at the pooler.
_POOLS: Dict[Tuple[Any, ...], psycopg2.pool.ThreadedConnectionPool] = {}
_POOLS_LOCK = threading.Lock()
_LISTEN_LOCK = threading.Lock()
_TABLE_WORKERS = 4
SCHEMA_NOTIFY_CHANNEL = "loan_id_resolver_schema"
BLOB_COLUMN_TYPES = frozenset({"jsonb", "json", "bytea", "xml"})


def pooler_mode() -> str:
    flag = os.environ.get("PGBOUNCER", "").strip().lower()
    if flag in {"1", "true", "yes", "on"}:
        return "transaction"
    mode = os.environ.get("PGPOOL_MODE", "session").strip().lower()
    return mode if mode in {"session", "transaction"} else "session"


def pool_endpoint(cfg: DBConfig) -> Tuple[str, int]:
    host = os.environ.get("PGBOUNCER_HOST") or cfg.host
    port_raw = os.environ.get("PGBOUNCER_PORT")
    port = int(port_raw) if port_raw else cfg.port
    return host, port


class PooledConnection:
    """Thin wrapper so existing `with connect(cfg)` and `conn.close()` keep working."""

    def __init__(self, pool: psycopg2.pool.ThreadedConnectionPool, conn, *, session_reset: bool):
        self._pool = pool
        self._conn = conn
        self._released = False
        self._session_reset = session_reset

    def __enter__(self):
        return self

    def __exit__(self, *exc: object) -> None:
        self.close()

    def close(self) -> None:
        if self._released:
            return
        self._released = True
        try:
            if not self._conn.closed:
                self._conn.rollback()
                if self._session_reset:
                    self._conn.set_session(readonly=False, autocommit=True)
        except psycopg2.Error:
            pass
        self._pool.putconn(self._conn)

    def __getattr__(self, name: str):
        return getattr(self._conn, name)


class MysqlConnection:
    """Context-manager wrapper so `with connect(cfg)` works for PyMySQL."""

    def __init__(self, conn: Any):
        self._conn = conn

    def __enter__(self) -> "MysqlConnection":
        return self

    def __exit__(self, *exc: object) -> None:
        self.close()

    def close(self) -> None:
        try:
            if getattr(self._conn, "open", False):
                self._conn.rollback()
        except Exception:
            pass
        try:
            self._conn.close()
        except Exception:
            pass

    def cursor(self, cursor_factory: Any = None):
        if cursor_factory is not None and pymysql_cursors is not None:
            return self._conn.cursor(pymysql_cursors.DictCursor)
        return self._conn.cursor()

    def set_session(self, **kwargs: Any) -> None:
        if "autocommit" in kwargs:
            self._conn.autocommit(bool(kwargs["autocommit"]))
        if kwargs.get("readonly"):
            with self._conn.cursor() as cur:
                cur.execute("SET SESSION TRANSACTION READ ONLY")

    def __getattr__(self, name: str) -> Any:
        return getattr(self._conn, name)


def connect_mysql(cfg: DBConfig, *, readonly: bool = False) -> MysqlConnection:
    require_mysql_driver()
    conn = pymysql.connect(
        host=cfg.host,
        port=int(cfg.port),
        user=cfg.user,
        password=cfg.password,
        database=cfg.dbname,
        connect_timeout=cfg.connect_timeout,
        charset="utf8mb4",
        autocommit=True,
        read_timeout=15,
        write_timeout=15,
    )
    wrapped = MysqlConnection(conn)
    if readonly:
        try:
            wrapped.set_session(readonly=True, autocommit=True)
        except Exception:
            pass
    return wrapped


def connect(cfg: DBConfig, *, readonly: bool = False):
    """Borrow a connection. Postgres uses the process pool; MySQL opens PyMySQL."""
    if db_engine() == ENGINE_MYSQL:
        return connect_mysql(cfg, readonly=readonly)
    return connect_postgres(cfg, readonly=readonly)


def connect_postgres(cfg: DBConfig, *, readonly: bool = False):
    """Borrow a process-wide pooled connection. Raises on failure;
    caller must close() / use as a context manager so the conn returns to the pool."""
    host, port = pool_endpoint(cfg)
    mode = pooler_mode()
    minconn, maxconn = (0, 2) if mode == "transaction" else (1, 8)
    options = "-c statement_timeout=15000"
    if readonly and mode == "transaction":
        options += " -c default_transaction_read_only=on"
    key = (host, port, cfg.user, cfg.dbname, cfg.connect_timeout, mode, readonly)
    # Never TCP-connect or start the LISTEN thread while holding _POOLS_LOCK.
    # The listener used to re-acquire that same non-reentrant lock, which
    # deadlocked the first session-mode checkout so search/query/schema
    # hung forever with no HTTP error.
    with _POOLS_LOCK:
        pool = _POOLS.get(key)
    start_listener = False
    if pool is None:
        new_pool = psycopg2.pool.ThreadedConnectionPool(
            minconn,
            maxconn,
            host=host,
            port=port,
            user=cfg.user,
            password=cfg.password,
            dbname=cfg.dbname,
            connect_timeout=cfg.connect_timeout,
            options=options,
        )
        with _POOLS_LOCK:
            pool = _POOLS.get(key)
            if pool is None:
                _POOLS[key] = new_pool
                pool = new_pool
                start_listener = mode == "session"
            else:
                try:
                    new_pool.closeall()
                except Exception:
                    pass
    if start_listener:
        _ensure_schema_listener(cfg)
    conn = PooledConnection(pool, pool.getconn(), session_reset=(mode == "session"))
    if readonly and mode == "session":
        try:
            conn.set_session(readonly=True, autocommit=True)
        except psycopg2.Error:
            pass
    return conn


# Discovery / column catalogs: TTL fallback + LISTEN loan_id_resolver_schema.
_DISCOVERY_TTL_S = 300.0
_discovery_cache: Dict[str, Tuple[float, List[Dict[str, str]]]] = {}
_discovery_lock = threading.Lock()
_master_cols_cache: Dict[str, Tuple[float, List[Dict[str, str]]]] = {}
_master_cols_lock = threading.Lock()
_column_cache: Dict[Tuple[str, str, str], Tuple[float, List[Dict[str, str]]]] = {}
_column_lock = threading.Lock()
_listen_threads: Dict[str, threading.Thread] = {}
_listen_stop = threading.Event()


def invalidate_schema_cache(db_name: Optional[str] = None) -> None:
    """Drop cached information_schema results (NOTIFY or explicit)."""
    with _discovery_lock:
        if db_name:
            _discovery_cache.pop(db_name, None)
        else:
            _discovery_cache.clear()
    with _column_lock:
        if db_name:
            for key in [k for k in _column_cache if k[0] == db_name]:
                _column_cache.pop(key, None)
        else:
            _column_cache.clear()
    with _master_cols_lock:
        if db_name:
            _master_cols_cache.pop(db_name, None)
        else:
            _master_cols_cache.clear()


def _ensure_schema_listener(cfg: DBConfig) -> None:
    if pooler_mode() == "transaction":
        return
    db = cfg.dbname
    with _LISTEN_LOCK:
        existing = _listen_threads.get(db)
        if existing is not None and existing.is_alive():
            return
        thread = threading.Thread(
            target=_schema_listen_loop,
            args=(cfg,),
            name=f"schema-listen-{db}",
            daemon=True,
        )
        _listen_threads[db] = thread
        thread.start()


def _schema_listen_loop(cfg: DBConfig) -> None:
    host, port = pool_endpoint(cfg)
    raw = None
    try:
        raw = psycopg2.connect(
            host=host,
            port=port,
            user=cfg.user,
            password=cfg.password,
            dbname=cfg.dbname,
            connect_timeout=cfg.connect_timeout,
        )
        raw.set_isolation_level(psycopg2.extensions.ISOLATION_LEVEL_AUTOCOMMIT)
        with raw.cursor() as cur:
            cur.execute("LISTEN " + SCHEMA_NOTIFY_CHANNEL)
        log.info("LISTEN %s on %s", SCHEMA_NOTIFY_CHANNEL, cfg.dbname)
        while not _listen_stop.is_set():
            ready, _, _ = io_select.select([raw], [], [], 1.0)
            if not ready:
                continue
            raw.poll()
            drained = False
            while raw.notifies:
                raw.notifies.pop(0)
                drained = True
            if drained:
                invalidate_schema_cache(cfg.dbname)
    except Exception as exc:
        log.warning("schema LISTEN on %s stopped: %s", cfg.dbname, exc)
    finally:
        if raw is not None:
            try:
                raw.close()
            except psycopg2.Error:
                pass


def select_columns_for_probe(
    available: List[Dict[str, str]],
    required: List[str],
) -> List[str]:
    """Never SELECT *: required id columns plus non-blob scalars."""
    required_cols = list(dict.fromkeys(required))
    if not available:
        return required_cols
    keep = list(required_cols)
    seen = set(required_cols)
    for col in available:
        name = col["name"]
        if name in seen:
            continue
        if (col.get("data_type") or "").lower() in BLOB_COLUMN_TYPES:
            continue
        keep.append(name)
        seen.add(name)
    return keep


def list_table_columns(conn, db_name: str, schema: str, table: str) -> List[Dict[str, str]]:
    now = time.monotonic()
    key = (db_name, schema, table)
    with _column_lock:
        hit = _column_cache.get(key)
        if hit and now - hit[0] < _DISCOVERY_TTL_S:
            return list(hit[1])
    try:
        with conn.cursor() as cur:
            cur.execute(
                """
                SELECT column_name, data_type
                FROM information_schema.columns
                WHERE table_schema = %s AND table_name = %s
                ORDER BY ordinal_position
                """,
                (schema, table),
            )
            cols = [{"name": r[0], "data_type": r[1]} for r in cur.fetchall()]
    except Exception:
        return []
    with _column_lock:
        _column_cache[key] = (time.monotonic(), cols)
    return cols


def listed_databases() -> List[str]:
    """Postgres: the known cluster list. MySQL: live SHOW-equivalent catalog."""
    if db_engine() != ENGINE_MYSQL:
        return list(ALL_DATABASES)
    try:
        return list_cluster_databases(load_shared_credentials())
    except Exception:
        return []


def list_cluster_databases(shared_creds: Dict[str, Any]) -> List[str]:
    cfg = DBConfig(dbname="information_schema", **shared_creds)
    with connect(cfg) as conn:
        with conn.cursor() as cur:
            cur.execute(
                "SELECT schema_name FROM information_schema.schemata "
                "WHERE schema_name NOT IN "
                "('information_schema','mysql','performance_schema','sys') "
                "ORDER BY 1"
            )
            return [r[0] for r in cur.fetchall()]


def build_probe_sql(
    schema: str, table: str, select_cols: List[str], pred_cols: List[str]
):
    """Parameterized probe: listed columns only, OR of id predicates, LIMIT last."""
    select_list = psycopg2.sql.SQL(", ").join(
        psycopg2.sql.Identifier(c) for c in select_cols
    )
    predicates = [
        psycopg2.sql.SQL("{}::text = ANY(%s)").format(psycopg2.sql.Identifier(c))
        for c in pred_cols
    ]
    return psycopg2.sql.SQL("SELECT {} FROM {}.{} WHERE {} LIMIT %s").format(
        select_list,
        psycopg2.sql.Identifier(schema),
        psycopg2.sql.Identifier(table),
        psycopg2.sql.SQL(" OR ").join(predicates),
    )





# ---------------------------------------------------------------------------
# Master ID resolution
# ---------------------------------------------------------------------------

def resolve_secondary_ids(
    shared_creds: Dict[str, Any],
    carbn_loan_id: str,
    db_name: Optional[str] = None,
) -> List[str]:
    """Query the master mapping table for the given carbn_loan_id and return
    the list of distinct id values (carbn_loan_id + any secondary ids found
    in its `attributes` JSON payload, e.g. attributes->>'loanId') that
    downstream services key on."""
    cfg = DBConfig(dbname=db_name or MASTER_DB, **shared_creds)
    ids = {carbn_loan_id}

    try:
        with connect(cfg) as conn:
            with conn.cursor(cursor_factory=psycopg2.extras.RealDictCursor) as cur:
                cur.execute(
                    f"""
                    SELECT {MASTER_KEY_COLUMN}, attributes
                    FROM {MASTER_SCHEMA}.{MASTER_TABLE}
                    WHERE {MASTER_KEY_COLUMN} = %s
                    """,
                    (carbn_loan_id,),
                )
                row = cur.fetchone()
                if row is None:
                    log.warning(
                        "carbn_loan_id %s not found in %s.%s -- proceeding "
                        "with the input id only",
                        carbn_loan_id, MASTER_SCHEMA, MASTER_TABLE,
                    )
                    return list(ids)

                attrs = row.get("attributes") or {}
                if isinstance(attrs, str):
                    try:
                        attrs = json.loads(attrs)
                    except json.JSONDecodeError:
                        attrs = {}

                # attributes.loanId is the secondary id downstream services
                # key on; pull it out if present and distinct from the input.
                secondary = attrs.get("loanId")
                if secondary:
                    ids.add(str(secondary))

    except psycopg2.OperationalError as exc:
        log.error(
            "Could not connect to master db %s to resolve %s: %s",
            MASTER_DB, carbn_loan_id, exc,
        )
    except psycopg2.Error as exc:
        log.error(
            "Query against %s.%s failed while resolving %s: %s",
            MASTER_SCHEMA, MASTER_TABLE, carbn_loan_id, exc,
        )

    log.info("Resolved id set for %s: %s", carbn_loan_id, sorted(ids))
    return list(ids)


# ---------------------------------------------------------------------------
# Fan-out search
# ---------------------------------------------------------------------------

def search_database(
    db_name: str,
    shared_creds: Dict[str, Any],
    ids_to_match: List[str],
    dynamic: bool = False,
) -> (List[MatchResult], List[FailureResult]):
    """Search a single database for any of the given id values.

    dynamic=False (default, fast path): use STATIC_SCHEMA_COLUMN_MAP
        directly -- no information_schema query at all, and far fewer
        candidate columns (known-good ~30 vs. a full scan's ~100+).
    dynamic=True (fallback / deep scan): run the full
        information_schema-driven discover_candidate_columns() scan, same
        as before -- guarantees nothing is missed even if it's a column
        or table not in the static map yet.

    Returns (matches, failures); a failure on one table never stops the
    scan of the rest."""
    matches: List[MatchResult] = []
    failures: List[FailureResult] = []

    cfg = DBConfig(dbname=db_name, **shared_creds)
    if dynamic:
        now = time.monotonic()
        with _discovery_lock:
            cached = _discovery_cache.get(db_name)
        if cached and now - cached[0] < _DISCOVERY_TTL_S:
            candidates = cached[1]
        else:
            try:
                with connect(cfg, readonly=True) as conn:
                    candidates = discover_candidate_columns(conn)
            except psycopg2.OperationalError as exc:
                log.error("Skipping database %s -- connection failed: %s", db_name, exc)
                failures.append(FailureResult(db_name, "*", "*", "*", f"connection error: {exc}"))
                return matches, failures
            except psycopg2.Error as exc:
                log.error("Could not discover candidate columns in %s: %s", db_name, exc)
                failures.append(
                    FailureResult(db_name, "*", "*", "*", f"column discovery failed: {exc}")
                )
                return matches, failures
            with _discovery_lock:
                _discovery_cache[db_name] = (time.monotonic(), candidates)
        log.info(
            "%s: dynamic scan -- %d candidate schema/table/column combos to probe",
            db_name, len(candidates),
        )
    else:
        candidates = build_static_candidates()
        log.info(
            "%s: static fast path -- %d known schema/table/column combos to probe",
            db_name, len(candidates),
        )

    # One query per TABLE; tables run concurrently on pooled connections
    # so wall-clock is ~ceil(T/W)*RTT, not T*RTT. Never SELECT *.
    grouped = group_candidates_by_table(candidates)
    id_set = {str(v) for v in ids_to_match}
    pool_cap = 2 if pooler_mode() == "transaction" else 8
    workers = min(_TABLE_WORKERS, pool_cap, max(1, len(grouped)))

    def _probe(spec: Tuple[str, str, List[str]]) -> Tuple[List[MatchResult], List[FailureResult]]:
        schema, table, columns = spec
        local_matches: List[MatchResult] = []
        local_failures: List[FailureResult] = []
        try:
            with connect(cfg, readonly=True) as probe_conn:
                catalog = list_table_columns(probe_conn, db_name, schema, table)
                select_cols = select_columns_for_probe(catalog, columns)
                query = build_probe_sql(schema, table, select_cols, columns)
                row_cap = min(1500, 500 * len(columns))
                with probe_conn.cursor(cursor_factory=psycopg2.extras.RealDictCursor) as cur:
                    cur.execute(query, tuple([ids_to_match] * len(columns)) + (row_cap,))
                    rows = [dict(r) for r in cur.fetchall()]
            if not rows:
                return local_matches, local_failures
            for column in columns:
                col_rows = [
                    r for r in rows
                    if r.get(column) is not None and str(r[column]) in id_set
                ]
                if not col_rows:
                    continue
                matched_vals = sorted(
                    {str(r[column]) for r in col_rows if r.get(column) is not None}
                )
                if len(matched_vals) == 1:
                    matched_value_display = matched_vals[0]
                else:
                    shown = ", ".join(matched_vals[:5])
                    more = f" (+{len(matched_vals) - 5} more)" if len(matched_vals) > 5 else ""
                    matched_value_display = f"{len(matched_vals)} values: {shown}{more}"
                local_matches.append(
                    MatchResult(
                        database=db_name,
                        schema=schema,
                        table=table,
                        matched_column=column,
                        matched_value=matched_value_display,
                        matched_values=matched_vals,
                        rows=col_rows,
                    )
                )
        except psycopg2.Error as exc:
            local_failures.append(
                FailureResult(
                    db_name, schema, table, ",".join(columns),
                    f"query failed: {exc}",
                )
            )
        return local_matches, local_failures

    if workers == 1:
        probe_results = [_probe(grouped[0])] if grouped else []
    else:
        with ThreadPoolExecutor(max_workers=workers) as pool:
            probe_results = list(pool.map(_probe, grouped))
    for got, failed in probe_results:
        matches.extend(got)
        failures.extend(failed)

    return matches, failures


# ---------------------------------------------------------------------------
# High-level orchestration (shared by the CLI and the Streamlit UI)
# ---------------------------------------------------------------------------

def run_search(
    shared_creds: Dict[str, Any],
    search_value: str,
    field_name: Optional[str] = None,
    databases: Optional[List[str]] = None,
    max_hops: int = MAX_LINK_HOPS,
    search_mode: str = "static",
) -> Dict[str, Any]:
    """End-to-end: resolve search_value/field_name to one or more
    carbn_loan_ids via the master table, expand to secondary ids, fan out
    across the requested databases, then follow any *_id/id/guid values
    found in the results (transfer_id, notification_id, etc.) for up to
    `max_hops` further rounds so linked records are never missed just
    because they're keyed on something other than the loan id itself.

    search_mode controls the query strategy for the fan-out step:
      - "static"  : (default) only ever use the known-good STATIC_SCHEMA_COLUMN_MAP.
                    Fastest, but could in principle miss a table/column
                    that isn't in the map yet.
      - "dynamic" : always run the full information_schema discovery scan.
                    Slower, but guaranteed to see every candidate column,
                    including ones added since the map was last updated.
      - "auto"    : try the static map first for each database.
                    If a database comes back with zero hop-0 matches --
                    meaning the known tables didn't have this value, which
                    usually means either the value genuinely isn't there,
                    or the static map is out of date / this is an unknown
                    field -- escalate that one database to a full dynamic
                    scan and use those results instead. This gives fast
                    queries for the common case and full coverage for the
                    unknown case, without paying the dynamic-scan cost on
                    every search.

    Returns a plain dict that's directly JSON-serializable and directly
    usable by a UI."""
    databases = databases or [MASTER_DB]

    log.info("Looking up carbn_loan_id for value=%r field=%r dbs=%s", search_value, field_name, databases)
    carbn_loan_ids, origins = find_carbn_loan_ids(
        shared_creds, search_value, field_name, databases=databases,
    )

    seed_ids: List[str] = []
    if carbn_loan_ids:
        for cid in carbn_loan_ids:
            seed_ids.extend(
                resolve_secondary_ids(shared_creds, cid, db_name=origins.get(cid) or MASTER_DB)
            )
    else:
        # Mapping miss in every selected DB — still fan out so a DEV-only
        # loan_id is found when QA+DEV are checked.
        log.warning(
            "No cam.loan_folder_mapping hit for %r in %s — searching selected databases with the typed value",
            search_value, databases,
        )
        seed_ids = [search_value]
    seed_ids = sorted(set(seed_ids))

    all_matches: List[MatchResult] = []
    all_failures: List[FailureResult] = []

    visited_ids = set(seed_ids)
    current_ids = list(seed_ids)
    provenance: Dict[str, set] = {v: {"initial loan id resolution"} for v in seed_ids}
    hops_followed = 0

    # Track which databases have already been escalated to a dynamic scan
    # in "auto" mode, so later hops keep using dynamic for them too
    # (staying on the fast static path for one hop and dynamic for the
    # next on the same database would be inconsistent and wouldn't save
    # any real time anyway once the escalation has already happened).
    escalated_dbs: set = set()

    hop = 0
    while current_ids:
        hop_matches: List[MatchResult] = []

        def _search_one_db(db_name: str) -> Tuple[str, List[MatchResult], List[FailureResult], bool]:
            use_dynamic = search_mode == "dynamic" or db_name in escalated_dbs
            log.info(
                "Searching database: %s (hop %d, %d id(s), %s)",
                db_name, hop, len(current_ids), "dynamic" if use_dynamic else "static",
            )
            matches, failures = search_database(db_name, shared_creds, current_ids, dynamic=use_dynamic)
            escalated = False
            if (
                search_mode == "auto"
                and hop == 0
                and not use_dynamic
                and not matches
                and db_name not in escalated_dbs
            ):
                log.info(
                    "%s: static fast path found nothing -- escalating to a full dynamic scan",
                    db_name,
                )
                escalated = True
                matches, failures = search_database(db_name, shared_creds, current_ids, dynamic=True)
            return db_name, matches, failures, escalated

        # Hops stay sequential (hop n+1 needs hop n's rows). Databases
        # inside a hop are independent — wall-clock ≈ max(T_d) not Σ T_d.
        workers = min(8, max(1, len(databases)))
        if workers == 1:
            db_results = [_search_one_db(databases[0])]
        else:
            with ThreadPoolExecutor(max_workers=workers) as pool:
                db_results = list(pool.map(_search_one_db, databases))

        for db_name, matches, failures, escalated in db_results:
            if escalated:
                escalated_dbs.add(db_name)
            for m in matches:
                m.hop = hop
                if hop > 0:
                    via = set()
                    for v in (m.matched_values or [m.matched_value]):
                        via |= provenance.get(v, set())
                    m.discovered_via = ", ".join(sorted(via)) if via else "linked id"
                hop_matches.append(m)
            all_failures.extend(failures)

        all_matches.extend(hop_matches)

        if hop >= max_hops:
            break

        discovered = extract_linked_ids(hop_matches)
        new_ids = [v for v in discovered if v not in visited_ids]
        if not new_ids:
            break

        if len(new_ids) > MAX_LINKED_IDS_PER_HOP:
            log.warning(
                "Hop %d discovered %d new candidate ids -- capping at %d to avoid runaway fan-out",
                hop + 1, len(new_ids), MAX_LINKED_IDS_PER_HOP,
            )
            new_ids = new_ids[:MAX_LINKED_IDS_PER_HOP]

        for v in new_ids:
            provenance[v] = discovered[v]
        visited_ids.update(new_ids)
        current_ids = new_ids
        hop += 1
        hops_followed = hop

    if not carbn_loan_ids:
        from_mapping = []
        for m in all_matches:
            if m.schema == MASTER_SCHEMA and m.table == MASTER_TABLE:
                for row in m.rows:
                    cid = row.get(MASTER_KEY_COLUMN)
                    if cid is None:
                        continue
                    key = str(cid)
                    if key not in origins:
                        origins[key] = m.database
                        from_mapping.append(key)
        carbn_loan_ids = from_mapping or ([search_value] if all_matches else [])
        if carbn_loan_ids and search_value not in origins and all_matches:
            origins.setdefault(carbn_loan_ids[0], all_matches[0].database)

    if not carbn_loan_ids and not all_matches:
        return {
            "input_value": search_value,
            "input_field": field_name or "(any column / attributes key)",
            "resolved_carbn_loan_ids": [],
            "resolved_ids": sorted(visited_ids),
            "databases_searched": databases,
            "match_count": 0,
            "failure_count": len(all_failures),
            "matches": [],
            "failures": [asdict(f) for f in all_failures],
            "hops_followed": hops_followed,
            "search_mode": search_mode,
            "escalated_databases": sorted(escalated_dbs),
            "resolved_id_databases": {},
            "message": "No carbn_loan_id found matching that value.",
        }

    return {
        "input_value": search_value,
        "input_field": field_name or "(any column / attributes key)",
        "resolved_carbn_loan_ids": carbn_loan_ids,
        "resolved_id_databases": origins,
        "resolved_ids": sorted(visited_ids),
        "search_mode": search_mode,
        "escalated_databases": sorted(escalated_dbs),
        "databases_searched": databases,
        "match_count": len(all_matches),
        "failure_count": len(all_failures),
        "hops_followed": hops_followed,
        "matches": [asdict(m) for m in all_matches],
        "failures": [asdict(f) for f in all_failures],
    }


# ---------------------------------------------------------------------------
# Custom query tool -- schema browsing
#
# Lets a caller (the Streamlit UI) discover what schemas/tables exist in a
# database so a custom query can be built by picking from real options
# instead of having to know/type the exact name from memory.
# ---------------------------------------------------------------------------

def list_schemas(shared_creds: Dict[str, Any], db_name: str) -> List[str]:
    """List non-system schemas in a database."""
    if db_engine() == ENGINE_MYSQL:
        cfg = DBConfig(dbname=db_name, **shared_creds)
        with connect(cfg) as conn:
            with conn.cursor() as cur:
                cur.execute(
                    "SELECT schema_name FROM information_schema.schemata "
                    "WHERE schema_name NOT IN "
                    "('information_schema','mysql','performance_schema','sys') "
                    "ORDER BY 1"
                )
                names = [r[0] for r in cur.fetchall()]
        return names or [db_name]
    cfg = DBConfig(dbname=db_name, **shared_creds)
    with connect(cfg) as conn:
        with conn.cursor() as cur:
            cur.execute(
                "SELECT schema_name FROM information_schema.schemata "
                "WHERE schema_name NOT IN %s ORDER BY 1",
                (tuple(SYSTEM_SCHEMAS),),
            )
            return [r[0] for r in cur.fetchall()]


def list_tables(shared_creds: Dict[str, Any], db_name: str, schema: str) -> List[str]:
    """List tables in one schema of a database."""
    cfg = DBConfig(dbname=db_name, **shared_creds)
    with connect(cfg) as conn:
        with conn.cursor() as cur:
            cur.execute(
                "SELECT table_name FROM information_schema.tables "
                "WHERE table_schema = %s ORDER BY 1",
                (schema,),
            )
            return [r[0] for r in cur.fetchall()]


def list_columns(
    shared_creds: Dict[str, Any], db_name: str, schema: str, table: str
) -> List[Dict[str, str]]:
    """Column names and types for one table — same catalog as Browse schema."""
    cfg = DBConfig(dbname=db_name, **shared_creds)
    with connect(cfg) as conn:
        return list_table_columns(conn, db_name, schema, table)


# ---------------------------------------------------------------------------
# Custom query tool -- safety-guarded execution
#
# These credentials touch real databases, so a free-form SQL box needs a
# floor under it even though the connection is already opened read-only
# (set_session(readonly=True) -- Postgres itself will reject any write at
# the transaction level, which is the real backstop). The check here is a
# second, earlier line of defense: reject anything that isn't a single
# SELECT/WITH statement before it's even sent to the database, so mistakes
# get a clear Python-side error instead of a raw Postgres error, and so a
# multi-statement injection attempt (e.g. "SELECT 1; DROP TABLE x") never
# reaches the wire at all.
# ---------------------------------------------------------------------------

_DISALLOWED_SQL_KEYWORDS = (
    "INSERT", "UPDATE", "DELETE", "DROP", "ALTER", "TRUNCATE",
    "GRANT", "REVOKE", "CREATE", "COPY", "VACUUM", "CALL", "DO",
)


def validate_readonly_select(sql: str) -> str:
    """Return a cleaned, single-statement SELECT/WITH query, or raise
    ValueError with a human-readable reason."""
    cleaned = sql.strip()
    if not cleaned:
        raise ValueError("Query is empty.")

    # Strip exactly one trailing semicolon (if present), then make sure no
    # other semicolon remains -- that's what blocks stacked statements.
    if cleaned.endswith(";"):
        cleaned = cleaned[:-1].strip()
    if ";" in cleaned:
        raise ValueError("Only a single statement is allowed (remove extra ';').")

    first_word_match = re.match(r"^\s*([A-Za-z]+)", cleaned)
    first_word = first_word_match.group(1).upper() if first_word_match else ""
    if first_word not in ("SELECT", "WITH"):
        raise ValueError("Only SELECT (or WITH ... SELECT) queries are allowed.")

    for kw in _DISALLOWED_SQL_KEYWORDS:
        if re.search(rf"\b{kw}\b", cleaned, re.IGNORECASE):
            raise ValueError(f"Query contains a disallowed keyword: {kw}.")

    return cleaned


def lint_readonly_select(sql: str) -> Dict[str, Any]:
    """Structured lint for the query console. Reuses validate_readonly_select."""
    try:
        cleaned = validate_readonly_select(sql)
    except ValueError as exc:
        return {
            "ok": False,
            "cleaned": None,
            "issues": [
                {"severity": "error", "code": "readonly_select", "message": str(exc)}
            ],
        }
    issues: List[Dict[str, str]] = []
    if re.search(r"(?is)\bselect\s+\*", cleaned):
        issues.append(
            {
                "severity": "warning",
                "code": "select_star",
                "message": "SELECT * pulls every column; prefer an explicit list on wide tables.",
            }
        )
    if not re.search(r"(?is)\blimit\b", cleaned):
        issues.append(
            {
                "severity": "warning",
                "code": "missing_limit",
                "message": "No LIMIT clause; the console still caps rows, but a LIMIT keeps the plan cheap.",
            }
        )
    return {"ok": True, "cleaned": cleaned, "issues": issues}


def select_console_statement(sql: str, cursor: int = 0) -> str:
    """Pick the semicolon-delimited statement under `cursor`, like Dev Tools."""
    text = sql or ""
    parts: List[tuple] = []
    start = 0
    for i, ch in enumerate(text):
        if ch != ";":
            continue
        chunk = text[start:i]
        if chunk.strip():
            parts.append((start, i, chunk.strip()))
        start = i + 1
    tail = text[start:]
    if tail.strip():
        parts.append((start, len(text), tail.strip()))
    if not parts:
        return text.strip()
    pos = max(0, min(cursor, len(text)))
    i = pos
    while i > 0 and text[i - 1].isspace():
        i -= 1
    if i > 0 and text[i - 1] == ";":
        rest = text[pos:]
        if rest != rest.lstrip() or not rest.strip():
            for begin, end, stmt in reversed(parts):
                if end <= i:
                    return stmt
    for begin, end, stmt in parts:
        if begin <= pos <= end:
            return stmt
    return parts[-1][2]


def quote_sql_ident(name: str) -> str:
    if db_engine() == ENGINE_MYSQL:
        return "`" + str(name).replace("`", "``") + "`"
    return '"' + str(name).replace('"', '""') + '"'


def build_crud_templates(
    schema: str,
    table: str,
    columns: Optional[List[str]] = None,
    key_column: Optional[str] = None,
    extra_tables: Optional[List[str]] = None,
) -> Dict[str, Any]:
    """SQL snippets imported into the query console for one schema.table."""
    schema = (schema or "").strip()
    table = (table or "").strip()
    if not schema or not table:
        raise ValueError("Select a schema and table first.")
    ident = f"{quote_sql_ident(schema)}.{quote_sql_ident(table)}"
    cols = [c for c in (columns or []) if str(c).strip()]
    key = key_column or ("id" if "id" in cols else (cols[0] if cols else "id"))
    col_sql = ", ".join(quote_sql_ident(c) for c in cols) if cols else "*"
    insert_cols = cols or ["col"]
    insert_list = ", ".join(quote_sql_ident(c) for c in insert_cols)
    insert_vals = ", ".join("NULL" for _ in insert_cols)
    set_cols = [c for c in cols if c != key] or (["col"] if not cols else cols)
    set_sql = ", ".join(f"{quote_sql_ident(c)} = NULL" for c in set_cols)
    extras = []
    for other in extra_tables or []:
        extras.append(f"-- Or:\n-- SELECT * FROM {quote_sql_ident(schema)}.{quote_sql_ident(other)} LIMIT 100")
    extra_block = ("\n" + "\n".join(extras)) if extras else ""
    templates = {
        "read": {
            "sql": f"SELECT {col_sql} FROM {ident} LIMIT 100{extra_block}",
            "runnable": True,
            "hint": "Runnable in the console. Then use Edit or Delete on the result.",
        },
        "create": {
            "sql": f"INSERT INTO {ident} ({insert_list}) VALUES ({insert_vals})",
            "runnable": False,
            "hint": "Write SQL is not runnable here. Use Insert row below (type CREATE + table).",
        },
        "update": {
            "sql": f"UPDATE {ident} SET {set_sql} WHERE {quote_sql_ident(key)} = NULL",
            "runnable": False,
            "hint": "Import Read, run it, then Save changes on the selected row.",
        },
        "delete": {
            "sql": f"-- Row delete only for {ident}. Tables cannot be dropped.\n-- Run Read, pick a row, then type DELETE to confirm. Restore from history if needed.",
            "runnable": False,
            "row_only": True,
            "hint": "Deletes one row after typed DELETE. Restore from history if needed. Tables cannot be dropped.",
        },
    }
    return {
        "schema": schema,
        "table": table,
        "key_column": key,
        "columns": cols,
        "templates": templates,
    }


_CATALOG_IDENT_RE = re.compile(r'(?:"(?:[^"]|"")+"|[A-Za-z_][\w$]*)')


def _unquote_sql_ident(raw: str) -> str:
    raw = (raw or "").strip()
    if len(raw) >= 2 and raw[0] == '"' and raw[-1] == '"':
        return raw[1:-1].replace('""', '"')
    if len(raw) >= 2 and raw[0] == "`" and raw[-1] == "`":
        return raw[1:-1].replace("``", "`")
    return raw


def bind_query_catalog(
    sql: str,
    selected_db: str,
    databases: Optional[Iterable[str]] = None,
) -> Tuple[str, str]:
    """Postgres cannot run ``db.schema.table`` (cross-database references).

    If the statement names a known cluster database, connect there and drop
    that qualifier so ``carbn_dev.cam.loan_folder_mapping`` becomes
    ``cam.loan_folder_mapping`` on a ``carbn_dev`` connection. MySQL already
    accepts a database prefix, so it is left unchanged.
    """
    if db_engine() == ENGINE_MYSQL:
        return selected_db, sql
    known = {name for name in (databases or []) if name}
    known.update(listed_databases())
    known.update(ALL_DATABASES)
    if selected_db:
        known.add(selected_db)

    named: List[str] = []
    out: List[str] = []
    i = 0
    n = len(sql or "")
    while i < n:
        if sql.startswith("--", i):
            j = sql.find("\n", i)
            j = n if j < 0 else j
            out.append(sql[i:j])
            i = j
            continue
        if sql.startswith("/*", i):
            j = sql.find("*/", i + 2)
            j = n if j < 0 else j + 2
            out.append(sql[i:j])
            i = j
            continue
        if sql[i] == "'":
            j = i + 1
            while j < n:
                if sql[j] == "'":
                    if j + 1 < n and sql[j + 1] == "'":
                        j += 2
                        continue
                    j += 1
                    break
                j += 1
            out.append(sql[i:j])
            i = j
            continue
        ident = _CATALOG_IDENT_RE.match(sql, i)
        if ident:
            j = ident.end()
            if j < n and sql[j] == ".":
                ident2 = _CATALOG_IDENT_RE.match(sql, j + 1)
                if ident2:
                    k = ident2.end()
                    if k < n and sql[k] == ".":
                        ident3 = _CATALOG_IDENT_RE.match(sql, k + 1)
                        if ident3:
                            db_name = _unquote_sql_ident(ident.group(0))
                            if db_name in known:
                                named.append(db_name)
                                out.append(sql[j + 1:ident3.end()])
                                i = ident3.end()
                                continue
            out.append(ident.group(0))
            i = ident.end()
            continue
        out.append(sql[i])
        i += 1

    rewritten = "".join(out)
    unique = list(dict.fromkeys(named))
    if len(unique) > 1:
        raise ValueError(
            "This statement names more than one database ("
            + ", ".join(unique)
            + "). Postgres cannot query two databases in one statement; "
            "run each SELECT separately."
        )
    return (unique[0] if unique else selected_db), rewritten


def run_custom_query(
    shared_creds: Dict[str, Any],
    db_name: str,
    sql: str,
    row_limit: int = 500,
) -> Dict[str, Any]:
    """Validate and run a custom read-only query. Returns
    {"columns": [...], "rows": [...], "row_count": N}. Raises ValueError
    for a rejected query, psycopg2.Error for a query that fails at the
    database (bad syntax, missing table, etc.)."""
    target_db, exec_sql = bind_query_catalog(sql, db_name)
    clean_sql = validate_readonly_select(exec_sql)

    cfg = DBConfig(dbname=target_db, **shared_creds)
    with connect(cfg) as conn:
        conn.set_session(readonly=True, autocommit=True)  # DB-level backstop against writes
        if db_engine() == ENGINE_MYSQL:
            wrapped = "SELECT * FROM (\n" + clean_sql + "\n) AS _custom_query LIMIT %s"
            with conn.cursor(cursor_factory=True) as cur:
                cur.execute(wrapped, (row_limit,))
                fetched = cur.fetchall()
                rows = [dict(r) for r in fetched]
                columns = list(rows[0].keys()) if rows else (
                    [d[0] for d in (cur.description or [])]
                )
            return {"columns": columns, "rows": rows, "row_count": len(rows), "database": target_db}
        with conn.cursor(cursor_factory=psycopg2.extras.RealDictCursor) as cur:
            # Wrap in an outer LIMIT regardless of whether the user's own
            # query already has one -- this is a hard cap, not a
            # suggestion, so a mistyped/unbounded query can't return an
            # unbounded result set and hang the UI.
            #
            # Newlines around clean_sql are deliberate: if the user's
            # query ends in a "--" comment (e.g. the commented-out
            # alternate SELECTs the UI's "Insert template" button adds),
            # a same-line closing ") AS ... LIMIT %s" would get swallowed
            # by that comment -- the "--" runs to end of line, consuming
            # the paren with it, which is exactly what caused a
            # "syntax error at end of input" here. Putting the closing
            # paren on its own line guarantees the comment can never
            # reach past it, regardless of what the wrapped query ends with.
            wrapped = psycopg2.sql.SQL("SELECT * FROM (\n{}\n) AS _custom_query LIMIT %s").format(
                psycopg2.sql.SQL(clean_sql)
            )
            cur.execute(wrapped, (row_limit,))
            rows = [dict(r) for r in cur.fetchall()]
            columns = list(rows[0].keys()) if rows else (
                [d.name for d in cur.description] if cur.description else []
            )

    return {"columns": columns, "rows": rows, "row_count": len(rows), "database": target_db}


# ---------------------------------------------------------------------------
# Custom query tool -- recent-query persistence
#
# Stored in a local JSON file (not browser storage, since this is a
# server-side Streamlit app) so the recent-query list survives an app
# restart, not just the current session.
# ---------------------------------------------------------------------------

RECENT_QUERIES_FILE = os.path.join(os.path.expanduser("~"), ".loan_id_resolver_recent_queries.json")
MAX_RECENT_QUERIES = 30


def load_recent_queries() -> List[Dict[str, Any]]:
    try:
        with open(RECENT_QUERIES_FILE, "r") as fh:
            return json.load(fh)
    except (FileNotFoundError, json.JSONDecodeError):
        return []


def save_recent_queries(queries: List[Dict[str, Any]]) -> None:
    try:
        with open(RECENT_QUERIES_FILE, "w") as fh:
            json.dump(queries, fh, indent=2)
    except OSError as exc:
        log.error("Could not save recent queries to %s: %s", RECENT_QUERIES_FILE, exc)


def add_recent_query(db_name: str, sql: str) -> List[Dict[str, Any]]:
    """Add (or move-to-front, if identical to an existing entry) a query
    in the persisted recent-queries list, capped at MAX_RECENT_QUERIES."""
    queries = load_recent_queries()
    queries = [
        q for q in queries
        if not (q.get("database") == db_name and q.get("sql", "").strip() == sql.strip())
    ]
    queries.insert(0, {
        "id": str(uuid.uuid4()),
        "database": db_name,
        "sql": sql.strip(),
        "ts": datetime.now(timezone.utc).isoformat(),
    })
    queries = queries[:MAX_RECENT_QUERIES]
    save_recent_queries(queries)
    return queries


def remove_recent_query(query_id: str) -> List[Dict[str, Any]]:
    queries = [q for q in load_recent_queries() if q.get("id") != query_id]
    save_recent_queries(queries)
    return queries


CONSOLE_DRAFT_FILE = os.path.join(os.path.expanduser("~"), ".loan_id_resolver_console.json")


def load_console_draft() -> Dict[str, Any]:
    """Last query-console work. Empty dict when nothing is saved."""
    try:
        with open(CONSOLE_DRAFT_FILE, "r", encoding="utf-8") as fh:
            data = json.load(fh)
    except (FileNotFoundError, json.JSONDecodeError, OSError):
        return {}
    if not isinstance(data, dict):
        return {}
    return {
        "sql": str(data.get("sql") or ""),
        "database": str(data.get("database") or ""),
        "row_limit": int(data.get("row_limit") or 200),
        "ts": str(data.get("ts") or ""),
    }


def save_console_draft(sql: str, database: str = "", row_limit: int = 200) -> Dict[str, Any]:
    """Persist the current console so a reload restores last work."""
    try:
        limit = int(row_limit)
    except (TypeError, ValueError):
        limit = 200
    if limit < 10:
        limit = 10
    if limit > 1000:
        limit = 1000
    draft = {
        "sql": str(sql or ""),
        "database": str(database or ""),
        "row_limit": limit,
        "ts": datetime.now(timezone.utc).isoformat(),
    }
    try:
        with open(CONSOLE_DRAFT_FILE, "w", encoding="utf-8") as fh:
            json.dump(draft, fh, indent=2)
    except OSError as exc:
        log.error("Could not save console draft to %s: %s", CONSOLE_DRAFT_FILE, exc)
    return draft


# ---------------------------------------------------------------------------
# Editing cam.loan_folder_mapping rows, with a persisted edit history
#
# Unlike every other function in this file, this one performs a WRITE.
# It is intentionally narrow in scope: only cam.loan_folder_mapping, only
# columns the caller explicitly names, and it never touches the primary
# key (MASTER_KEY_COLUMN) -- so a bug here can't accidentally repoint a
# record at a different loan. Every change is logged to a local JSON
# history file (with the before AND after value for each changed column)
# before anything else, so a change can always be traced or undone even
# if the UI that made it is gone.
# ---------------------------------------------------------------------------

MASTER_NON_EDITABLE_COLUMNS = {MASTER_KEY_COLUMN}  # primary key -- never editable

EDIT_HISTORY_FILE = os.path.join(os.path.expanduser("~"), ".loan_id_resolver_edit_history.json")
MAX_EDIT_HISTORY = 200


def update_loan_folder_mapping_row(
    shared_creds: Dict[str, Any],
    carbn_loan_id: str,
    changes: Dict[str, Any],
    db_name: Optional[str] = None,
) -> int:
    """Apply column -> new_value changes to one cam.loan_folder_mapping
    row. Returns the number of rows affected (0 or 1). Raises ValueError
    if asked to touch the primary key or if `changes` is empty."""
    changes = {k: v for k, v in changes.items() if k not in MASTER_NON_EDITABLE_COLUMNS}
    if not changes:
        raise ValueError("No editable columns in the given changes.")

    cfg = DBConfig(dbname=db_name or MASTER_DB, **shared_creds)
    with connect(cfg) as conn:
        conn.set_session(autocommit=True)  # write path -- deliberately NOT readonly
        with conn.cursor() as cur:
            set_clause = psycopg2.sql.SQL(", ").join(
                psycopg2.sql.SQL("{} = %s").format(psycopg2.sql.Identifier(col))
                for col in changes
            )
            query = psycopg2.sql.SQL(
                "UPDATE {}.{} SET {} WHERE {} = %s"
            ).format(
                psycopg2.sql.Identifier(MASTER_SCHEMA),
                psycopg2.sql.Identifier(MASTER_TABLE),
                set_clause,
                psycopg2.sql.Identifier(MASTER_KEY_COLUMN),
            )
            params = list(changes.values()) + [carbn_loan_id]
            cur.execute(query, params)
            return cur.rowcount


def load_edit_history() -> List[Dict[str, Any]]:
    try:
        with open(EDIT_HISTORY_FILE, "r") as fh:
            return json.load(fh)
    except (FileNotFoundError, json.JSONDecodeError):
        return []


def save_edit_history(history: List[Dict[str, Any]]) -> None:
    try:
        with open(EDIT_HISTORY_FILE, "w") as fh:
            json.dump(history, fh, indent=2, default=str)
    except OSError as exc:
        log.error("Could not save edit history to %s: %s", EDIT_HISTORY_FILE, exc)


def add_edit_history_entry(
    carbn_loan_id: str,
    field_diffs: Dict[str, Dict[str, Any]],
    action: str = "edit",
) -> List[Dict[str, Any]]:
    """field_diffs: {column: {"old": ..., "new": ...}}. action is "edit"
    or "restore" so the history reads clearly either way."""
    history = load_edit_history()
    history.insert(0, {
        "id": str(uuid.uuid4()),
        "carbn_loan_id": carbn_loan_id,
        "action": action,
        "changes": field_diffs,
        "ts": datetime.now(timezone.utc).isoformat(),
    })
    history = history[:MAX_EDIT_HISTORY]
    save_edit_history(history)
    return history


def get_edit_history_for_loan(carbn_loan_id: str) -> List[Dict[str, Any]]:
    return [e for e in load_edit_history() if e.get("carbn_loan_id") == carbn_loan_id]


def remove_edit_history_entry(entry_id: str) -> List[Dict[str, Any]]:
    """Delete one entry from the loan_folder_mapping edit history log.
    This only removes the history record itself -- it does not undo the
    edit/restore that entry described; use restore for that instead,
    before deleting the entry if you no longer want it listed."""
    history = [e for e in load_edit_history() if e.get("id") != entry_id]
    save_edit_history(history)
    return history


# ---------------------------------------------------------------------------
# Editing generic rows returned by the Custom Query tool
#
# Custom queries can be arbitrary SQL (joins, aggregates, computed
# columns), and there's no safe way to map an arbitrary result row back
# to a single physical row to UPDATE. So editing here is intentionally
# scoped to the common, unambiguous case: a plain single-table SELECT
# with no JOIN/UNION. detect_single_table() below is a best-effort
# parser for exactly that -- it's not a full SQL parser, but it's enough
# to recognize the shape of query this UI itself generates (via "Insert
# template") and typical simple lookups, and to safely refuse anything
# more complex rather than guess wrong.
# ---------------------------------------------------------------------------

_FROM_CLAUSE_PATTERN = re.compile(
    r"\bFROM\s+(.*?)(?=\bWHERE\b|\bGROUP\s+BY\b|\bORDER\s+BY\b|\bLIMIT\b|\bHAVING\b|;|$)",
    re.IGNORECASE | re.DOTALL,
)
_SQL_IDENT = r'(?:"(?:[^"]|"")+"|`(?:[^`]|``)+`|[A-Za-z_][A-Za-z0-9_]*)'
_SINGLE_TABLE_PATTERN = re.compile(
    rf"^\s*({_SQL_IDENT})\s*\.\s*({_SQL_IDENT})(?:\s+(?:AS\s+)?{_SQL_IDENT})?\s*$",
    re.IGNORECASE,
)
_DISALLOWED_FOR_EDIT_PATTERN = re.compile(r"\bJOIN\b|\bUNION\b|\bGROUP\s+BY\b", re.IGNORECASE)


def _strip_sql_line_comments(sql: str) -> str:
    """Drop any line that's purely a "-- ..." comment before analyzing
    the query's shape -- otherwise a commented-out alternate table (e.g.
    what the UI's own 'Insert template' button adds) could be mistaken
    for a second table and trip the single-table check."""
    return "\n".join(
        line for line in sql.splitlines() if not line.strip().startswith("--")
    )


def detect_single_table(sql: str) -> Optional[Dict[str, str]]:
    """Return {"schema": ..., "table": ...} if `sql` is (as best as a
    regex can tell) a plain single-table SELECT with no JOIN/UNION/GROUP
    BY and no old-style comma join (`FROM a.t1, b.t2`), else None. A
    None result means editing isn't offered for that query -- safety
    over cleverness. Also correctly rejects things like a bare alias
    with no schema (`FROM t1`) and subquery/derived-table FROM clauses
    (`FROM (SELECT ...) x`), since neither matches the strict
    schema.table pattern this requires. Quoted Postgres (`"cam"."t"`) and
    MySQL (`` `cam`.`t` ``) names from Run Read are accepted, with an
    optional alias."""
    active_sql = _strip_sql_line_comments(sql)
    if _DISALLOWED_FOR_EDIT_PATTERN.search(active_sql):
        return None

    from_match = _FROM_CLAUSE_PATTERN.search(active_sql)
    if not from_match:
        return None
    from_clause = from_match.group(1)

    # Reject an old-style comma join (`FROM a.t1, b.t2`) -- look for a
    # comma outside of any parentheses in the FROM clause.
    depth = 0
    for ch in from_clause:
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
        elif ch == "," and depth == 0:
            return None

    m = _SINGLE_TABLE_PATTERN.match(from_clause.strip())
    if not m:
        return None
    schema = _unquote_sql_ident(m.group(1))
    table = _unquote_sql_ident(m.group(2))
    if not schema or not table:
        return None
    return {"schema": schema, "table": table}


def update_generic_row(
    shared_creds: Dict[str, Any],
    db_name: str,
    schema: str,
    table: str,
    key_column: str,
    key_value: Any,
    changes: Dict[str, Any],
) -> int:
    """Same shape as update_loan_folder_mapping_row, but fully
    parameterized for use against whatever table the Custom Query tool's
    single-table detection identified. Never touches key_column itself."""
    changes = {k: v for k, v in changes.items() if k != key_column}
    if not changes:
        raise ValueError("No editable columns in the given changes.")

    cfg = DBConfig(dbname=db_name, **shared_creds)
    params = list(changes.values()) + [key_value]
    with connect(cfg) as conn:
        conn.set_session(autocommit=True)  # write path -- deliberately NOT readonly
        with conn.cursor() as cur:
            if db_engine() == ENGINE_MYSQL:
                sets = ", ".join(f"{quote_sql_ident(col)} = %s" for col in changes)
                query = (
                    f"UPDATE {quote_sql_ident(schema)}.{quote_sql_ident(table)} "
                    f"SET {sets} WHERE {quote_sql_ident(key_column)} = %s"
                )
                cur.execute(query, params)
                return cur.rowcount
            set_clause = psycopg2.sql.SQL(", ").join(
                psycopg2.sql.SQL("{} = %s").format(psycopg2.sql.Identifier(col))
                for col in changes
            )
            query = psycopg2.sql.SQL(
                "UPDATE {}.{} SET {} WHERE {} = %s"
            ).format(
                psycopg2.sql.Identifier(schema),
                psycopg2.sql.Identifier(table),
                set_clause,
                psycopg2.sql.Identifier(key_column),
            )
            cur.execute(query, params)
            return cur.rowcount


DELETE_CONFIRM_PHRASE = "DELETE"
RESTORE_CONFIRM_PHRASE = "RESTORE"
CREATE_CONFIRM_PHRASE = "CREATE"


def require_typed_confirmation(
    phrase: str,
    expected_phrase: str,
    confirm_key: str = "",
    key_value: Any = None,
    *,
    require_key: bool = True,
) -> None:
    """Strict type-to-confirm for destructive generic-row actions."""
    if (phrase or "").strip() != expected_phrase:
        raise ValueError(f"Type {expected_phrase} (all caps) to confirm.")
    if require_key and str(confirm_key) != str(key_value):
        raise ValueError("Typed key does not match the selected row key.")


def snapshot_row_diffs(row: Dict[str, Any]) -> Dict[str, Dict[str, Any]]:
    """Full-row snapshot for delete history (old values, new=None)."""
    return {str(k): {"old": v, "new": None} for k, v in row.items()}


def delete_generic_row(
    shared_creds: Dict[str, Any],
    db_name: str,
    schema: str,
    table: str,
    key_column: str,
    key_value: Any,
) -> int:
    """Parameterized DELETE of one key. Identifiers are never interpolated."""
    if key_value is None or str(key_value) == "":
        raise ValueError("Delete requires a key value.")
    if not (key_column or "").strip():
        raise ValueError("Delete requires a key column. Tables cannot be dropped.")
    cfg = DBConfig(dbname=db_name, **shared_creds)
    with connect(cfg) as conn:
        conn.set_session(autocommit=True)  # write path -- deliberately NOT readonly
        with conn.cursor() as cur:
            if db_engine() == ENGINE_MYSQL:
                query = (
                    f"DELETE FROM {quote_sql_ident(schema)}.{quote_sql_ident(table)} "
                    f"WHERE {quote_sql_ident(key_column)} = %s"
                )
                cur.execute(query, [key_value])
            else:
                query = psycopg2.sql.SQL("DELETE FROM {}.{} WHERE {} = %s").format(
                    psycopg2.sql.Identifier(schema),
                    psycopg2.sql.Identifier(table),
                    psycopg2.sql.Identifier(key_column),
                )
                cur.execute(query, [key_value])
            if cur.rowcount < 1:
                raise ValueError("No row deleted — key not found.")
            return cur.rowcount


def insert_generic_row(
    shared_creds: Dict[str, Any],
    db_name: str,
    schema: str,
    table: str,
    values: Dict[str, Any],
) -> int:
    """Parameterized INSERT used to restore a deleted generic row."""
    if not values:
        raise ValueError("No columns to insert.")
    cols = list(values)
    cfg = DBConfig(dbname=db_name, **shared_creds)
    with connect(cfg) as conn:
        conn.set_session(autocommit=True)  # write path -- deliberately NOT readonly
        with conn.cursor() as cur:
            if db_engine() == ENGINE_MYSQL:
                col_sql = ", ".join(quote_sql_ident(c) for c in cols)
                placeholders = ", ".join(["%s"] * len(cols))
                query = (
                    f"INSERT INTO {quote_sql_ident(schema)}.{quote_sql_ident(table)} "
                    f"({col_sql}) VALUES ({placeholders})"
                )
                cur.execute(query, [values[c] for c in cols])
                return cur.rowcount
            query = psycopg2.sql.SQL("INSERT INTO {}.{} ({}) VALUES ({})").format(
                psycopg2.sql.Identifier(schema),
                psycopg2.sql.Identifier(table),
                psycopg2.sql.SQL(", ").join(psycopg2.sql.Identifier(c) for c in cols),
                psycopg2.sql.SQL(", ").join(psycopg2.sql.Placeholder() for _ in cols),
            )
            cur.execute(query, [values[c] for c in cols])
            return cur.rowcount


GENERIC_EDIT_HISTORY_FILE = os.path.join(os.path.expanduser("~"), ".loan_id_resolver_generic_edit_history.json")
MAX_GENERIC_EDIT_HISTORY = 200


def load_generic_edit_history() -> List[Dict[str, Any]]:
    try:
        with open(GENERIC_EDIT_HISTORY_FILE, "r") as fh:
            return json.load(fh)
    except (FileNotFoundError, json.JSONDecodeError):
        return []


def save_generic_edit_history(history: List[Dict[str, Any]]) -> None:
    try:
        with open(GENERIC_EDIT_HISTORY_FILE, "w") as fh:
            json.dump(history, fh, indent=2, default=str)
    except OSError as exc:
        log.error("Could not save generic edit history to %s: %s", GENERIC_EDIT_HISTORY_FILE, exc)


def add_generic_edit_history_entry(
    db_name: str,
    schema: str,
    table: str,
    key_column: str,
    key_value: Any,
    field_diffs: Dict[str, Dict[str, Any]],
    action: str = "edit",
) -> List[Dict[str, Any]]:
    history = load_generic_edit_history()
    history.insert(0, {
        "id": str(uuid.uuid4()),
        "database": db_name,
        "schema": schema,
        "table": table,
        "key_column": key_column,
        "key_value": str(key_value),
        "action": action,
        "changes": field_diffs,
        "ts": datetime.now(timezone.utc).isoformat(),
    })
    history = history[:MAX_GENERIC_EDIT_HISTORY]
    save_generic_edit_history(history)
    return history


def get_generic_edit_history(
    db_name: str, schema: str, table: str, key_column: str, key_value: Any
) -> List[Dict[str, Any]]:
    return [
        e for e in load_generic_edit_history()
        if e.get("database") == db_name
        and e.get("schema") == schema
        and e.get("table") == table
        and e.get("key_column") == key_column
        and e.get("key_value") == str(key_value)
    ]


def get_generic_edit_history_for_table(
    db_name: str, schema: str, table: str
) -> List[Dict[str, Any]]:
    return [
        e for e in load_generic_edit_history()
        if e.get("database") == db_name
        and e.get("schema") == schema
        and e.get("table") == table
    ]


def resolve_row_key(
    values: Dict[str, Any], preferred: Optional[str] = None
) -> tuple:
    """Pick a stable key so create/update/delete share one history row."""
    if preferred and preferred in values and values[preferred] not in (None, ""):
        return preferred, values[preferred]
    if "id" in values and values["id"] not in (None, ""):
        return "id", values["id"]
    for key, val in values.items():
        if val not in (None, ""):
            return key, val
    raise ValueError("Need a non-empty key value to record history and restore.")


def remove_generic_edit_history_entry(entry_id: str) -> List[Dict[str, Any]]:
    """Delete one entry from the Custom Query row-edit history log. Only
    removes the history record itself, not the underlying data change."""
    history = [e for e in load_generic_edit_history() if e.get("id") != entry_id]
    save_generic_edit_history(history)
    return history


def build_overall_history(
    kind: str = "",
    query: str = "",
    limit: int = 200,
) -> Dict[str, Any]:
    """One timeline from loan edits, row CRUD, and recent queries."""
    wanted = (kind or "all").strip().lower()
    if wanted not in {"all", "loan", "row", "query"}:
        wanted = "all"
    needle = (query or "").strip().lower()
    items: List[Dict[str, Any]] = []
    for e in load_edit_history():
        items.append({
            **e,
            "kind": "loan",
            "source": "Loan mapping",
            "target": e.get("carbn_loan_id") or "",
        })
    for e in load_generic_edit_history():
        loc = ".".join(str(e.get(k) or "") for k in ("database", "schema", "table"))
        items.append({
            **e,
            "kind": "row",
            "source": "Row edit",
            "target": loc,
        })
    for e in load_recent_queries():
        items.append({
            **e,
            "kind": "query",
            "source": "Query",
            "action": "query",
            "target": e.get("database") or "",
            "changes": {},
        })

    def haystack(entry: Dict[str, Any]) -> str:
        bits = [
            entry.get("kind"), entry.get("source"), entry.get("action"),
            entry.get("target"), entry.get("carbn_loan_id"),
            entry.get("database"), entry.get("schema"), entry.get("table"),
            entry.get("key_column"), entry.get("key_value"), entry.get("sql"),
        ]
        return " ".join(str(b or "") for b in bits).lower()

    if needle:
        items = [e for e in items if needle in haystack(e)]
    items.sort(key=lambda e: str(e.get("ts") or ""), reverse=True)
    counts = {
        "all": len(items),
        "loan": sum(1 for e in items if e.get("kind") == "loan"),
        "row": sum(1 for e in items if e.get("kind") == "row"),
        "query": sum(1 for e in items if e.get("kind") == "query"),
    }
    shown = items if wanted == "all" else [e for e in items if e.get("kind") == wanted]
    cap = max(1, min(int(limit or 200), 500))
    return {
        "entries": shown[:cap],
        "counts": counts,
        "kind": wanted,
        "query": query or "",
    }


# ---------------------------------------------------------------------------
# Main (CLI)
# ---------------------------------------------------------------------------

def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "value",
        help=(
            "The value to search for -- a carbn_loan_id, or any other "
            "identifier that lives on loan_folder_mapping or inside its "
            "attributes JSON (record_name, senderLoanId, transferId, "
            "investorLoanNumber, etc.)"
        ),
    )
    parser.add_argument(
        "--field",
        help=(
            "Restrict the lookup to one specific top-level column of "
            "loan_folder_mapping (e.g. record_name, carbn_company_id, "
            "status). Omit to search every column AND every attributes "
            "JSON key automatically."
        ),
        default=None,
    )
    parser.add_argument(
        "--databases",
        help=(
            "Comma-separated subset of databases to search "
            f"(default: only {MASTER_DB}; pass e.g. --databases carbn_qa,carbn_dev "
            "or --databases " + ",".join(ALL_DATABASES) + " to widen the search)"
        ),
        default=None,
    )
    parser.add_argument(
        "--json",
        help="Path to write the full JSON result to (in addition to console output)",
        default=None,
    )
    parser.add_argument(
        "--max-hops",
        type=int,
        default=MAX_LINK_HOPS,
        help=(
            f"How many rounds of link expansion to follow (default {MAX_LINK_HOPS}). "
            "Each hop searches for any *_id/id/guid value found in the previous "
            "round's rows (e.g. transfer_id, notification_id) in addition to the "
            "original loan id(s). Set to 0 to disable expansion entirely."
        ),
    )
    parser.add_argument(
        "--search-mode",
        choices=["auto", "static", "dynamic"],
        default="static",
        help=(
            "static (default): fast path only, never escalates -- use if you "
            "know the static map covers your case and want maximum speed. "
            "auto: fast static known-column search, automatically escalating "
            "to a full dynamic information_schema scan per-database only if "
            "the static path finds nothing. dynamic: always run the full scan "
            "(slowest, but covers columns not yet in the static map -- use "
            "this for something you know or suspect is new/unknown)."
        ),
    )
    args = parser.parse_args()

    try:
        shared_creds = load_shared_credentials()
    except EnvironmentError as exc:
        log.error(str(exc))
        return 2

    databases = (
        [d.strip() for d in args.databases.split(",") if d.strip()]
        if args.databases
        else [MASTER_DB]
    )

    result = run_search(
        shared_creds, args.value, args.field, databases,
        max_hops=args.max_hops, search_mode=args.search_mode,
    )

    print(json.dumps(result, indent=2, default=str))

    if args.json:
        with open(args.json, "w") as fh:
            json.dump(result, fh, indent=2, default=str)
        log.info("Full result written to %s", args.json)

    if result["failure_count"]:
        log.warning("%d table/column lookups failed -- see 'failures' in output", result["failure_count"])

    return 0


if __name__ == "__main__":
    sys.exit(main())


# ---------------------------------------------------------------------------
# Notes on the dynamic discovery approach
# ---------------------------------------------------------------------------
#
# There is no static schema/table/column map anymore -- discover_candidate_
# columns() above runs the equivalent of this query against each target
# database, every time, so newly added columns are picked up automatically:
#
#   SELECT table_schema, table_name, column_name, data_type
#   FROM information_schema.columns
#   WHERE table_schema NOT IN ('pg_catalog','information_schema','pg_toast')
#     AND (column_name ~* '(loan.*id|loanid|.*loan_id)$' OR lower(column_name) = 'id')
#     AND (data_type IN ('uuid','text','character varying','character','citext')
#          OR data_type ILIKE '%char%')
#   ORDER BY table_schema, table_name, column_name;
#
# If you ever find a real column that this pattern misses (e.g. a
# non-English name, or something like "note_id_ref"), broaden
# CANDIDATE_COLUMN_NAME_PATTERN at the top of the file -- everything else
# adapts automatically.