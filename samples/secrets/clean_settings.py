"""CACHE-203 fixture: nothing here is a credential.

Every value below is a placeholder, an environment reference or a plain
identifier. A masking pass over this file must produce zero redactions --
false positives cost the neuro-symbolic engine real context.
"""

API_KEY = "${SERVICE_API_KEY}"
DB_PASSWORD = "changeme"
AUTH_TOKEN = "<your-token-here>"
SECRET_PLACEHOLDER = "xxxxxxxxxxxx"
DOCS_URL = "https://github.com/RiboRabbit/symbotree"
RETRY_TOKENS = 5


def token_bucket(tokens: int = RETRY_TOKENS) -> range:
    return range(tokens)
