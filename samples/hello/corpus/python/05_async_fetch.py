import asyncio


async def fetch(url: str) -> str:
    # Simulated I/O boundary.
    await asyncio.sleep(0)
    return url.upper()
