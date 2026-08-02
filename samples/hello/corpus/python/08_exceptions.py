class NotFound(Exception):
    """Raised when a key is missing."""


def lookup(table: dict, key: str):
    if key not in table:
        raise NotFound(key)
    return table[key]
