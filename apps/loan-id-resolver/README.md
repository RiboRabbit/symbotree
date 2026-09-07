# Carbn Console — usage guide

Internal operations tool for the Carbn cluster: search a `carbn_loan_id` from any field on `cam.loan_folder_mapping` (including keys nested in `attributes`), run custom SQL, edit result rows, and review history.

Open the app — the browser opens, and you are ready to search. No Docker.

**Windows (usual):** double-click `LoanIDResolver.exe`. That is the file inside `LoanIDResolver-windows.zip`.

| What you have | What to open |
|---|---|
| Shared Windows zip | Unzip, then double-click `LoanIDResolver.exe` |
| This source folder on Windows | `build_desktop.bat` to make the exe, or `Launch Loan ID Resolver.bat` |
| This source folder on a Mac | Double-click `Launch Loan ID Resolver.command` |
| This source folder on Linux | Double-click `loan-id-resolver.desktop`, or run `python3 desktop.py` |

A `.env` file is **optional**. Double-click the app, then enter host / user / password in the Cluster credentials panel. Those persist on this machine. A `.env` next to the exe is only a convenience if you already have one. The browser never sees `PGPASSWORD`.

To build the Windows zip + exe (run this on a Windows machine — PyInstaller cannot cross-compile from Linux):

```bat
cd apps\loan-id-resolver
build_desktop.bat
:: uses a local .venv — does not write into C:\Python312\Scripts
:: send dist\LoanIDResolver-windows.zip
```

Recipients unzip and double-click `LoanIDResolver.exe`. On Linux/macOS, `./build_desktop.sh` still makes that OS’s zip. The CLI is available as `loan-id-resolver` after `pip install -e .`.

## 1. One-time setup (source / developers)

Needs Python 3.10+ and network reachability to the Postgres cluster.

```bash
cd apps/loan-id-resolver
python3 -m venv .venv
source .venv/bin/activate   # Windows: .venv\Scripts\activate
pip install -e .
```

`pip install -e .` installs the same dependencies as `requirements.txt` and adds two commands: `loan-id-resolver` (CLI) and `loan-id-resolver-serve` (UI).

The UI asks for credentials on first use. You do not need a `.env` to start. If you already have one from the previous Streamlit app, you may copy it here:

```bash
# Preferred: copy the .env that already works
cp /path/to/your/working/.env .env

# Or start from the template
cp .env.example .env
# then set PGPASSWORD (and host/user if they differ)
```

Required variables:

| Variable | Purpose |
|---|---|
| `PGHOST` | Cluster hostname |
| `PGPORT` | Port (usually `5432`) |
| `PGUSER` | Database user |
| `PGPASSWORD` | Password |
| `DB_ENGINE` | `postgres` (default) or `mysql` |

Optional: `PGCONNECT_TIMEOUT` (default `5`), `LOG_LEVEL` (default `INFO`). MySQL uses the same host/user/password fields; default port is `3306`. Loan search stays Postgres-only. Custom query, catalog, and confirmed row edits work on both engines.

Leave the `PGBOUNCER*` / `PGPOOL_MODE` lines commented unless you sit behind a pooler. See [Optional: PgBouncer](#optional-pgbouncer).

Do not commit `.env`. Keep it next to `app.py`. The process also loads that file when the working directory is elsewhere.

## 2. Start the UI

Double-click the launcher for your OS, or:

```bash
python3 desktop.py
# or, after pip install -e .
loan-id-resolver-app
```

That starts the local server (port `8501`) and opens a **lightweight** browser (Firefox, then Midori/Epiphany). Chromium is not the default. Override with `LOAN_ID_RESOLVER_BROWSER`. Close the status window to quit. If the UI is already running, it just re-opens the browser.

Developer-only (no browser):

```bash
loan-id-resolver-serve
```

`HOST` (default `127.0.0.1`) and `PORT` (default `8501`) come from the environment. For a reload loop during UI work:

```bash
uvicorn app:app --reload --port 8501
```

From the repo root without installing:

```bash
uvicorn app:app --app-dir apps/loan-id-resolver --reload --port 8501
```

### Docker (optional)

From this directory, with a filled-in `.env`:

```bash
docker compose up --build
```

Or:

```bash
docker build -t loan-id-resolver .
docker run --rm -p 8501:8501 --env-file .env -e HOST=0.0.0.0 loan-id-resolver
```

Open [http://127.0.0.1:8501](http://127.0.0.1:8501).

The header banner tells you if credentials loaded. Confirm with:

```bash
curl -s http://127.0.0.1:8501/api/health
```

- `"credentials": true` — UI save or `.env` is complete; searches can run
- `"credentials": false` — enter host / user / password in the UI (the app still loads)

Search and custom query return **503** until credentials are present. The process itself stays up. A `.env` file is never required to start.

## 3. Search tab

Use this when you have a loan identifier and need the mapping row plus related tables.

1. Leave **Any field (auto-detect)** selected unless you already know the column.
2. To pin one column, choose **A specific column** and pick it from the list (loaded from `cam.loan_folder_mapping` on `carbn_qa`).
3. Check the databases to search. The UI starts with **`carbn_qa` only** (the master mapping). Tick more names to fan out.
4. Set **Link expansion** (0–3 hops). Each hop follows `*_id` / `id` / `guid` values found in the previous round (for example `transfer_id`). `0` is the seed ids only.
5. Keep **Auto** unless you have a reason to change it:
   - **Auto** — static known-column map first; escalates one database to a full `information_schema` scan only if hop 0 finds nothing
   - **Static only** — fastest; can miss a brand-new column
   - **Deep scan** — always discovers columns; slowest
6. Paste a value (`carbn_loan_id`, `record_name`, `senderLoanId`, `transferId`, investor number, …) and click **Search**.

### Reading results

- Metric cards: match count, failures, databases searched, hops followed
- Click a **resolved `carbn_loan_id`** chip to open `cam.loan_folder_mapping`
- Click a **table card** to render that table’s rows (rows stay off-screen until then)
- **Download JSON** writes the full search payload

A failure count means some tables could not be queried (missing grant, type mismatch, transient error). The rest of the search still completes.

### Edit the mapping row

1. Select a resolved id.
2. Click **Edit**.
3. Change top-level columns and/or `attributes` JSON. `carbn_loan_id` is locked.
4. **Save changes**, review the diff, then **Confirm save**.

The database user must have `UPDATE` on `cam.loan_folder_mapping`. A read-only role will fail at save.

Edit history is stored on the **app host**, not in Postgres:

`~/.loan_id_resolver_edit_history.json`

From that list you can restore a prior version (writes the old values back to the database) or delete a history entry (does not undo the database change). Cap is 200 entries.

## 4. Custom query tab

Use this for an ad-hoc `SELECT` against one database.

1. Pick **Database**, then **Schema**, then one or more **Table(s)**.
2. **Insert template** writes `SELECT * FROM schema.table LIMIT 100` (extra tables become commented alternates).
3. Set **Row limit** (10–1000, default 200). The server wraps your SQL in an outer `LIMIT` so an unbounded query cannot dump the table.
4. Click **Run query**.

Only a single `SELECT` or `WITH … SELECT` is allowed. Writes and stacked statements are rejected before a connection is opened:

`INSERT`, `UPDATE`, `DELETE`, `DROP`, `ALTER`, `TRUNCATE`, `GRANT`, `REVOKE`, `CREATE`, `COPY`, `VACUUM`, `CALL`, `DO`

The session is also opened read-only. Successful runs are appended to recents automatically.

### Recents

Stored on the app host at `~/.loan_id_resolver_recent_queries.json` (last 30). **Load** puts SQL back in the editor. **Save to recents** stores the current text without running it. **Clear all** / **Remove** only touch that file.

### Edit a query result row

Offered only when the SQL is a plain single-table `schema.table` select (no `JOIN`, `UNION`, `GROUP BY`, or comma joins). The template button produces that shape.

1. Choose the **key column** and **row**.
2. Edit fields, **Save changes**, confirm.

Needs `UPDATE` on that table. History: `~/.loan_id_resolver_generic_edit_history.json`.

## 5. Command line

Same `.env`, no browser:

```bash
cd apps/loan-id-resolver
source .venv/bin/activate

# Any field on loan_folder_mapping or inside attributes
loan-id-resolver MG2DWJTWY
# equivalent: python loan_id_resolver.py MG2DWJTWY

# Pin a column
loan-id-resolver MG2DWJTWY --field record_name

# Widen beyond carbn_qa
loan-id-resolver 724afa9f-6507-40c2-8377-a34660bb22c3 \
  --databases carbn_qa,carbn_dev --max-hops 2 --search-mode auto

# Also write a file
loan-id-resolver 7808184202 --json /tmp/loan.json
```

Exit code `2` means a required `PG*` variable is missing.

## 6. HTTP API (optional)

The UI is a thin client over these routes. All JSON. Search/query/edit need credentials.

| Method | Path | Notes |
|---|---|---|
| `GET` | `/api/health` | `{ok, credentials, missing}` |
| `GET` | `/api/meta` | Database list, master key, non-editable columns |
| `GET` | `/api/master-columns` | Columns on `cam.loan_folder_mapping` |
| `POST` | `/api/search` | Body: `{value, field_name?, databases, max_hops, search_mode}` |
| `GET` | `/api/loan/{loan_id}` | Master mapping row |
| `PUT` | `/api/loan/{loan_id}` | Body: `{changes}` |
| `GET` | `/api/loan/{loan_id}/history` | Local edit history |
| `POST` | `/api/loan/{loan_id}/history/{entry_id}/restore` | Write old values back |
| `DELETE` | `/api/loan/{loan_id}/history/{entry_id}` | Drop a history entry |
| `GET` | `/api/schemas?db=` | Non-system schemas |
| `GET` | `/api/tables?db=&schema=` | Tables in a schema |
| `POST` | `/api/query` | Body: `{database, sql, row_limit}` |
| `GET`/`POST`/`DELETE` | `/api/recents` | Recent SQL list |
| `PUT` | `/api/generic-row` | Single-table row update |
| `GET` | `/api/generic-history` | Query-row edit history |
| `POST` | `/api/generic-restore` | Restore a query-row edit |

Example search:

```bash
curl -s http://127.0.0.1:8501/api/search \
  -H 'Content-Type: application/json' \
  -d '{"value":"MG2DWJTWY","databases":["carbn_qa"],"max_hops":2,"search_mode":"auto"}'
```

## 7. Databases on the cluster

Hard-coded inventory in the engine:

`carbn_ale`, `carbn_dev`, `carbn_jdh`, `carbn_mat`, `carbn_qa`, `carbn_rel`

Master crosswalk: `carbn_qa.cam.loan_folder_mapping`, key `carbn_loan_id`. Session-replay databases (`openreplay_*`) are intentionally omitted.

## Optional: PgBouncer

Uncomment only if traffic goes through a pooler:

```bash
PGBOUNCER=1
# or
PGPOOL_MODE=transaction

PGBOUNCER_HOST=127.0.0.1
PGBOUNCER_PORT=6432
```

Transaction mode keeps the local pool small and skips session `SET` / `LISTEN`. Schema-cache invalidation then needs a session-mode or direct admin connection:

```sql
NOTIFY loan_id_resolver_schema;
```

Otherwise the `information_schema` cache expires on its own (300s TTL).

## Checks and troubleshooting

```bash
cd apps/loan-id-resolver
python3 tests/test_resolver.py
```

## Performance

Keep the UI in Firefox (or Midori/Epiphany), not Chromium. The page uses system fonts and paints the SQL overlay once per frame.

Already in this build:
- No Google Fonts network fetch
- Desktop opener skips Chromium unless `LOAN_ID_RESOLVER_BROWSER` is set
- Console highlight is rAF-coalesced and skipped when the text/selection did not change
- Scroll only syncs the overlay; lint waits 650ms after typing
- Result tables use `content-visibility`

Later, if a table or query still feels heavy:
- Cap visible result rows (virtualize) instead of painting every cell
- Split the 2k-line `index.html` into cached CSS/JS
- Move SQL tokenization off the UI thread

| Symptom | What to check |
|---|---|
| Banner / health says credentials missing | Enter host / user / password in Cluster credentials and Save locally (`.env` is optional) |
| Search or query returns 503 | Same as above |
| Search returns 500 / connection errors | Host, security group, VPN, user grants on the selected databases |
| Custom query rejected with “Only SELECT” | Statement is not a single `SELECT` / `WITH` |
| Save fails | Role needs `UPDATE` on that table; read-only users can search but not write |
| Recents or edit history empty after a host change | Those JSON files live in the **home directory of the user running uvicorn** |
| UI looks stale after a pull | Hard-refresh the browser (`Ctrl+Shift+R`) |

Bind to localhost for day-to-day use. This process is not hardened as a public internet service.
