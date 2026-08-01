"""CACHE-203 fixture: synthetic credentials, none of them real.

The AWS values are the pair published in AWS's own documentation examples,
and the hosts/passwords are invented. This file exists so the masking tests
have something with a plausible shape to scrub; do not "fix" it by moving the
values into environment variables.
"""

AWS_ACCESS_KEY_ID = "AKIAIOSFODNN7EXAMPLE"
AWS_SECRET_ACCESS_KEY = "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY"
DATABASE_URL = "postgresql://ledger_svc:hunter2@db.internal:5432/payments"
BILLING_API_KEY = "sk-live-9f8b7c6d5e4f3a2b1c0d9e8f7a6b5c4d"

# Placeholders must survive untouched: masking them costs context and buys
# no privacy.
REGION = "eu-west-1"
SESSION_TOKEN = "${AWS_SESSION_TOKEN}"


def build_client(region: str = REGION) -> dict:
    return {
        "region": region,
        "access_key_id": AWS_ACCESS_KEY_ID,
        "secret_access_key": AWS_SECRET_ACCESS_KEY,
    }


def dsn() -> str:
    return DATABASE_URL
