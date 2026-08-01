"""CACHE-203 fixture: the same synthetic AWS key as payments_service.py.

Sharing one credential across two files is the point: the mask derived for it
must be byte-identical in both, which is only true if tokens come from a hash
of the secret rather than from a per-file counter.
"""

ACCESS_KEY = "AKIAIOSFODNN7EXAMPLE"
LEDGER_CONNECTION_STRING = (
    "Server=sql.internal;Initial Catalog=Ledger;User Id=ledger_svc;Password=P4ssw0rd-Ledger;"
)


def open_ledger() -> str:
    return LEDGER_CONNECTION_STRING
