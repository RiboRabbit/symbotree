# List utilities with trailing comments.
def unique(items):
    seen = set()
    out = []
    for item in items:
        if item not in seen:  # first occurrence wins
            seen.add(item)
            out.append(item)
    return out
