"""QUANT-901 fixture: basic moving-average crossover strategy.

@QuantKernel
"""

from __future__ import annotations

import numpy as np
import pandas as pd


def moving_average_crossover(prices, short_window=10, long_window=30):
    """Map Pandas rolling means + vectorized signal into the unified ASG."""
    df = pd.DataFrame({"price": prices})
    df["ma_short"] = df["price"].rolling(short_window).mean()
    df["ma_long"] = df["price"].rolling(long_window).mean()
    # Vectorized crossover: +1 when short MA > long MA, else -1.
    df["signal"] = np.where(df["ma_short"] > df["ma_long"], 1, -1)
    return df["signal"]
