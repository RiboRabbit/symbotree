# Dict and list comprehensions.


def index_by_len(words):
    return {w: len(w) for w in words if w}
