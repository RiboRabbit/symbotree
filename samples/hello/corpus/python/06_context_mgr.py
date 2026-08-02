from contextlib import contextmanager


@contextmanager
def opened(path: str):
    handle = open(path, "r", encoding="utf-8")
    try:
        yield handle
    finally:
        handle.close()  # always close
