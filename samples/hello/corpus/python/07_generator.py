# Yield squares lazily.


def squares(n: int):
    for i in range(n):
        yield i * i
